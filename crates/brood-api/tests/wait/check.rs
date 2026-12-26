//! A test of the API waits by a sleep only inside the wait helper, and else for a time it names
//! (`docs/CONVENTIONS.md`, *A test waits for the state it reads next*). A fixed sleep before a read
//! stands in for "the poll found it", and fails under load (#135 to #137).
//!
//! The check finds, in every source under `tests/` but this folder:
//! - a call of `tokio::time::sleep` or `std::thread::sleep`;
//! - a `sleep <seconds>` in the command of a Session that more of the command follows, as in
//!   `sleep 3; echo …`.
//!
//! It passes such a sleep where the line before it is a comment `// Outlasts: <what>`, the time
//! the sleep keeps. It passes a fake's named delay, inside a function `DELAYS` names. It passes a
//! `sleep` that keeps a process running, as `exec sleep 60` or one at the end of the command, and
//! one that paces a loop, as `until [ -e … ]; do sleep 0.05; done`.

use std::path::Path;

/// The calls of a sleep in Rust.
const CALLS: [&str; 3] = [
    "tokio::time::sleep(",
    "std::thread::sleep(",
    "thread::sleep(",
];

/// The functions of the fakes whose sleep is a delay the test names, such as how long a count of
/// a container's use takes.
const DELAYS: [&str; 2] = ["usage", "page_after"];

/// What the line before an allowed sleep that keeps a time begins with.
const OUTLASTS: &str = "// Outlasts:";

/// The name of the function that the line at `at` of `lines` lies in, where one is declared before.
fn function_of<'a>(lines: &[&'a str], at: usize) -> Option<&'a str> {
    lines[..=at].iter().rev().find_map(|line| {
        let (_, rest) = line.split_once("fn ")?;
        let name: &str = rest
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()?;
        (!name.is_empty()).then_some(name)
    })
}

/// Whether `line` holds a `sleep <seconds>` of a command that more of the command follows; `next`
/// is the line after it, which goes on a command that ends at the end of `line`.
fn sleeps_before_more(line: &str, next: &str) -> bool {
    line.match_indices("sleep ").any(|(at, _)| {
        let before = line[..at].trim_end();
        let word = before
            .rsplit(|c: char| c.is_whitespace() || c == ';')
            .next();
        if matches!(word, Some("exec" | "do")) {
            return false;
        }
        let rest = &line[at + "sleep ".len()..];
        let seconds = rest.trim_start();
        let digits = seconds.len()
            - seconds
                .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
                .len();
        if digits == 0 {
            return false;
        }
        let after = seconds[digits..].trim_start();
        let follows = if after.is_empty() {
            next.trim_start()
        } else if let Some(more) = after
            .strip_prefix(';')
            .or_else(|| after.strip_prefix("&&"))
            .or_else(|| after.strip_prefix("\\n"))
        {
            more.trim_start()
        } else {
            return false;
        };
        follows.starts_with(|c: char| c.is_alphabetic() || c == '{') && !follows.starts_with("done")
    })
}

/// The lines of `source` that wait by a sleep the check refuses, numbered from 1.
fn bare_sleeps(source: &str) -> Vec<usize> {
    let lines: Vec<&str> = source.lines().collect();
    (0..lines.len())
        .filter(|&at| {
            let line = lines[at];
            if line.trim_start().starts_with("//") {
                return false;
            }
            let next = lines.get(at + 1).copied().unwrap_or_default();
            let call = CALLS.iter().any(|c| line.contains(c));
            if !call && !sleeps_before_more(line, next) {
                return false;
            }
            let named = at > 0 && lines[at - 1].trim_start().starts_with(OUTLASTS);
            let delay = call && function_of(&lines, at).is_some_and(|f| DELAYS.contains(&f));
            !named && !delay
        })
        .map(|at| at + 1)
        .collect()
}

/// The cases of the check: a source, and the lines it finds.
const CASES: [(&str, &[usize]); 14] = [
    (
        "tokio::time::sleep(Duration::from_millis(300)).await;",
        &[1],
    ),
    (
        "let a = 1;\nstd::thread::sleep(Duration::from_millis(20));",
        &[2],
    ),
    (
        "let argv = [\"sh\", \"-c\", \"sleep 3; echo watched; sleep 2\"];",
        &[1],
    ),
    ("let script = \"read -r l\\nsleep 1\\necho late\\n\";", &[1]),
    ("let script = r#\"\nsleep 2\necho late\n\"#;", &[2]),
    ("\"command\": \"echo $$ > slow.pid; exec sleep 60\" },", &[]),
    (
        "\"until [ -e '{}' ]; do sleep 0.05; done; echo left; exit 5\",",
        &[],
    ),
    (
        "\"trap 'exit 7' TERM; while :; do sleep 0.1; done\".to_string(),",
        &[],
    ),
    (
        "\"command\": \"echo 'Local: http://localhost:4173/'; sleep 3\",",
        &[],
    ),
    (
        "cmd: Some(vec![\"sleep\".into(), \"infinity\".into()]),",
        &[],
    ),
    (
        "// Outlasts: a look every 2 seconds.\ntokio::time::sleep(Duration::from_secs(3)).await;",
        &[],
    ),
    (
        "// Outlasts: the begin pattern.\n\"command\": \"echo a; sleep 0.3; echo b\",",
        &[],
    ),
    (
        "async fn usage(&self) {\n    tokio::time::sleep(takes).await;\n}",
        &[],
    ),
    (
        "async fn other(&self) {\n    tokio::time::sleep(takes).await;\n}",
        &[2],
    ),
];

#[test]
fn each_case_of_the_check_of_sleeps_finds_its_lines() {
    for (source, lines) in CASES {
        assert_eq!(bare_sleeps(source), lines, "{source}");
    }
}

/// The Rust sources under `folder` and its folders, but `skipped`.
fn sources(folder: &Path, skipped: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path == skipped {
            continue;
        }
        if path.is_dir() {
            sources(&path, skipped, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_test_of_the_api_waits_by_a_bare_sleep() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut paths = Vec::new();
    sources(&tests, &tests.join("wait"), &mut paths);
    let mut found = Vec::new();
    for path in paths {
        let source = std::fs::read_to_string(&path).unwrap();
        found.extend(
            bare_sleeps(&source)
                .into_iter()
                .map(|line| format!("{}:{line}", path.display())),
        );
    }
    assert!(
        found.is_empty(),
        "wait by wait::until or wait::found for the state read next, or name what a sleep \
         outlasts on the line before it as `// Outlasts: <what>`: {found:?}"
    );
}
