//! The sources of Brood, for the tests that decide a rule by reading them as text: it lists the
//! `.rs` files under a folder, cuts a file before its tests, tells a comment line, and names the
//! function a line stands in. `brood-core` holds it as a module of its tests; the tests of
//! `brood-cli` and `brood-api` include this file by `#[path]`.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// Each `.rs` file under `dir`, its subfolders included, in the order of their paths.
pub fn sources(dir: &Path) -> Vec<PathBuf> {
    sources_but(dir, &[])
}

/// Each `.rs` file under `dir` as `sources` lists them, but those under a folder of `skipped`.
pub fn sources_but(dir: &Path, skipped: &[&Path]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        if skipped.contains(&folder.as_path()) {
            continue;
        }
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Each `.rs` file under the folder `src` of each crate under `crates`.
pub fn crate_sources(crates: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(crates)
        .unwrap()
        .map(|entry| entry.unwrap().path().join("src"))
        .filter(|src| src.is_dir())
        .flat_map(|src| sources(&src))
        .collect();
    found.sort();
    found
}

/// Whether `line` is a comment, which reads and declares nothing.
pub fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

/// The text of a source file before its module of tests: the first `mod` whose line follows a
/// `#[cfg(...)]` that names `test`.
pub fn before_tests(text: &str) -> &str {
    let lines: Vec<(usize, &str)> = text
        .lines()
        .scan(0, |offset, line| {
            let start = *offset;
            *offset += line.len() + 1;
            Some((start, line))
        })
        .collect();
    let at = lines
        .windows(2)
        .find(|pair| {
            let (cfg, item) = (pair[0].1, pair[1].1);
            cfg.starts_with("#[cfg(")
                && cfg.contains("test")
                && item.contains("mod ")
                && item.trim_end().ends_with('{')
        })
        .map_or(text.len(), |pair| pair[0].0);
    &text[..at]
}

/// The name of the function the line at `at` of `lines` lies in, where one is declared before:
/// the nearest `fn ` above it. A comment does not declare one, nor a `fn ` inside a string on its
/// line.
pub fn function_of<'a>(lines: &[&'a str], at: usize) -> Option<&'a str> {
    lines[..=at].iter().rev().find_map(|line| {
        if is_comment(line) {
            return None;
        }
        let (at, _) = line
            .match_indices("fn ")
            .find(|(at, _)| line[..*at].matches('"').count() % 2 == 0)?;
        let rest = &line[at + "fn ".len()..];
        let name: &str = rest
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()?;
        (!name.is_empty()).then_some(name)
    })
}

#[cfg(test)]
mod self_test {
    use super::*;

    #[test]
    fn a_nested_source_is_found_and_a_skipped_folder_and_other_files_are_not() {
        let root = std::env::temp_dir().join(format!("brood-sources-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (file, text) in [
            ("a.rs", ""),
            ("deep/er/b.rs", ""),
            ("skip/c.rs", ""),
            ("notes.md", ""),
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        assert_eq!(
            sources(&root),
            [
                root.join("a.rs"),
                root.join("deep/er/b.rs"),
                root.join("skip/c.rs")
            ]
        );
        assert_eq!(
            sources_but(&root, &[&root.join("skip")]),
            [root.join("a.rs"), root.join("deep/er/b.rs")]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_function_of_a_line_is_the_nearest_declared_above_it_in_code() {
        let text = "fn outer() {\n\
                    \x20   if true {\n\
                    \x20       let inner = || {\n\
                    \x20           mark();\n\
                    \x20       };\n\
                    \x20   }\n\
                    }\n\
                    fn other() {\n\
                    \x20   // fn in_a_comment\n\
                    \x20   let s = \"fn in_a_string\";\n\
                    \x20   mark();\n\
                    }\n";
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(function_of(&lines, 3), Some("outer"));
        assert_eq!(function_of(&lines, 10), Some("other"));
        assert_eq!(function_of(&["let a = 1;"], 0), None);
    }

    #[test]
    fn a_comment_line_is_one_and_code_after_it_is_not() {
        assert!(is_comment("    // fn x"));
        assert!(is_comment("//! doc"));
        assert!(!is_comment("let a = 1; // note"));
    }

    #[test]
    fn the_text_before_tests_ends_at_the_module_of_tests() {
        let text = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn b() {}\n}\n";
        assert_eq!(before_tests(text), "fn a() {}\n");
        assert_eq!(before_tests("fn a() {}\n"), "fn a() {}\n");
    }
}
