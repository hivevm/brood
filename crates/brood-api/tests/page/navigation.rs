//! A page test navigates by the browser, never from a script it evaluates: a navigation inside
//! the script that `Runtime.evaluate` runs leaves its answer to a page that goes away, and the
//! test fails now and then. `Page::open` and `Page::reload` navigate by the browser and wait for
//! the load.

use std::path::Path;

/// What a navigation from a script reads as, its spaces taken out.
const NAVIGATIONS: [&str; 5] = [
    "location.reload(",
    "location.href=",
    "location.assign(",
    "location.replace(",
    "location=",
];

/// The lines of `source` that navigate from a script, numbered from 1.
fn navigations(source: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let line: String = line.split_whitespace().collect();
            NAVIGATIONS.iter().any(|n| {
                line.match_indices(n).any(|(at, _)| {
                    // `location` is a word of its own, and `==` compares.
                    let before = line[..at].chars().next_back();
                    !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                        && !line[at + n.len()..].starts_with('=')
                })
            })
        })
        .map(|(at, _)| at + 1)
        .collect()
}

/// The cases of the check: a source, and the lines it finds.
const CASES: [(&str, &[usize]); 10] = [
    ("page.ask(\"location.reload()\").await;", &[1]),
    ("let a = 1;\npage.ask(\"location.href = '/'\").await;", &[2]),
    ("page.ask(\"window.location.assign('/')\").await;", &[1]),
    ("page.ask(\"location.replace('/')\").await;", &[1]),
    ("page.ask(\"window.location = '/'\").await;", &[1]),
    ("page.ask(\"location.href == '/'\").await;", &[]),
    ("page.ask(\"location.hash\").await;", &[]),
    ("page.reload().await;", &[]),
    ("let location = page.url();", &[]),
    ("let allocation = 1;", &[]),
];

#[test]
fn each_case_of_the_check_finds_its_lines() {
    for (source, lines) in CASES {
        assert_eq!(navigations(source), lines, "{source}");
    }
}

#[test]
fn no_page_test_navigates_from_a_script_it_evaluates() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&here).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") || path.ends_with("navigation.rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        found.extend(
            navigations(&source)
                .into_iter()
                .map(|line| format!("{}:{line}", path.display())),
        );
    }
    assert!(
        found.is_empty(),
        "navigate by Page::open or Page::reload, not from an evaluated script: {found:?}"
    );
}
