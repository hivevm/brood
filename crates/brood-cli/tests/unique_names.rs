//! No two engine tests share a name: each names what it makes through `unique::name`, from its own
//! name and the process id. A name of a prefix and the process id alone met another test's in CI,
//! and the two tests removed each other's container.

mod unique;

use std::path::{Path, PathBuf};

/// The name `unique::name` gives `case` on a thread named `test`, as the harness names the thread
/// of a test.
fn named_in(test: &str, case: &str) -> String {
    let case = case.to_string();
    std::thread::Builder::new()
        .name(test.into())
        .spawn(move || unique::name(&case))
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn two_tests_get_two_names_for_one_case_and_each_the_same_in_every_call() {
    let first = named_in("claude_runs_with_the_hosts_logins", "brood-cl-first");
    let other = named_in("every_workspace_gets_claude_code", "brood-cl-first");
    assert_ne!(first, other);
    assert_eq!(
        first,
        named_in("claude_runs_with_the_hosts_logins", "brood-cl-first")
    );
    let pid = std::process::id();
    assert!(first.starts_with("brood-cl-first-"), "{first}");
    assert!(first.ends_with(&format!("-{pid}")), "{first}");
    // A thread the test spawns has no name of a test, and the helper refuses it.
    let spawned = std::thread::spawn(|| unique::name("brood-cl-spawned")).join();
    assert!(spawned.is_err());
}

/// The tests of `source` that build a name from the process id, each with its line, numbered from
/// 1. A comment does not count.
fn by_process_id(source: &str) -> Vec<(String, usize)> {
    let mut test = String::new();
    let mut found = Vec::new();
    for (at, line) in source.lines().enumerate() {
        let code = line.trim_start();
        if code.starts_with("//") {
            continue;
        }
        if let Some((_, rest)) = code.split_once("fn ") {
            let name = rest
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next();
            test = name.unwrap_or_default().to_string();
        }
        if code.contains("process::id()") {
            found.push((test.clone(), at + 1));
        }
    }
    found
}

/// The cases of the check: a source, and the tests and lines it finds.
const CASES: [(&str, &[(&str, usize)]); 5] = [
    (
        "fn a_test() {\n    let name = format!(\"brood-cl-first-{}\", std::process::id());\n}",
        &[("a_test", 2)],
    ),
    (
        "async fn other() {\n    let pid = std::process::id();\n}",
        &[("other", 2)],
    ),
    (
        "fn a_test() {\n    let name = unique::name(\"brood-cl-first\");\n}",
        &[],
    ),
    (
        "// The process id alone, as std::process::id() gives it, is shared.",
        &[],
    ),
    (
        "fn one() {\n    unique::name(\"a\");\n}\nfn two() {\n    process::id()\n}",
        &[("two", 5)],
    ),
];

#[test]
fn each_case_of_the_check_of_names_finds_its_tests() {
    for (source, found) in CASES {
        let expected: Vec<(String, usize)> =
            found.iter().map(|(t, l)| (t.to_string(), *l)).collect();
        assert_eq!(by_process_id(source), expected, "{source}");
    }
}

/// The engine tests under `folder` and its folders: each source with a test that needs an engine.
fn engine_tests(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            engine_tests(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs")
            && std::fs::read_to_string(&path)
                .unwrap()
                .contains("#[ignore = \"needs a container engine\"]")
        {
            found.push(path);
        }
    }
}

#[test]
fn no_engine_test_names_what_it_makes_by_the_process_id_alone() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut paths = Vec::new();
    for owner in ["brood-cli", "brood-api"] {
        engine_tests(&crates.join(owner).join("tests"), &mut paths);
    }
    assert!(
        paths.len() >= 5,
        "the engine tests were not found: {paths:?}"
    );
    let mut found = Vec::new();
    for path in paths {
        let source = std::fs::read_to_string(&path).unwrap();
        found.extend(
            by_process_id(&source)
                .into_iter()
                .map(|(test, line)| format!("{test} at {}:{line}", path.display())),
        );
    }
    assert!(
        found.is_empty(),
        "name what an engine test makes by unique::name, from the test's name and the process \
         id: {found:?}"
    );
}
