//! What a `.dockerignore` at the context's root leaves out of the build's archive, by Docker's
//! rules of that file (ARC-images-built-from-dockerfile §3).
//!
//! Each line is a pattern, a comment after `#`, or empty. A pattern matches a path, or any folder
//! it lies in. `*` stands for any run of characters but `/`, `?` for one of them, `[...]` for one
//! of a class, and `**` for any number of folders. A pattern after `!` brings back what an
//! earlier one left out; the last pattern that matches decides. The Dockerfile and the
//! `.dockerignore` itself always go to the engine, as Docker sends them.

use super::{Entry, Kind};

/// The name of the file at the context's root.
pub(crate) const FILE: &str = ".dockerignore";

#[derive(Debug)]
struct Pattern {
    glob: Vec<char>,
    exception: bool,
}

/// `entries` without what the `.dockerignore` among them leaves out, the Dockerfile at
/// `dockerfile` kept.
pub(crate) fn apply(entries: Vec<Entry>, dockerfile: &str) -> Vec<Entry> {
    let Some(text) = entries.iter().find_map(|e| match &e.kind {
        Kind::File(bytes) if e.path == FILE => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    }) else {
        return entries;
    };
    let patterns = parse(&text);
    entries
        .into_iter()
        .filter(|e| e.path == dockerfile || e.path == FILE || !excluded(&patterns, &e.path))
        .collect()
}

fn parse(text: &str) -> Vec<Pattern> {
    let mut patterns = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (exception, line) = match line.strip_prefix('!') {
            Some(rest) => (true, rest.trim()),
            None => (false, line),
        };
        let clean = brood_devcontainer::normal(std::path::Path::new(line));
        let clean = clean.to_string_lossy();
        let clean = clean.trim_start_matches('/');
        if clean.is_empty() {
            continue;
        }
        patterns.push(Pattern {
            glob: clean.chars().collect(),
            exception,
        });
    }
    patterns
}

/// Whether the last pattern that matches `path`, or a folder it lies in, leaves it out.
fn excluded(patterns: &[Pattern], path: &str) -> bool {
    let chars: Vec<char> = path.chars().collect();
    let mut out = false;
    for pattern in patterns {
        let parents = chars
            .iter()
            .enumerate()
            .filter(|(_, c)| **c == '/')
            .map(|(at, _)| &chars[..at]);
        if glob(&pattern.glob, &chars) || parents.into_iter().any(|p| glob(&pattern.glob, p)) {
            out = !pattern.exception;
        }
    }
    out
}

/// Whether the glob `p` matches all of `s`.
fn glob(p: &[char], s: &[char]) -> bool {
    match p.first() {
        None => s.is_empty(),
        Some('*') if p.get(1) == Some(&'*') => {
            let rest = &p[2..];
            match rest.split_first() {
                // `**/`: no folder, or any number of them.
                Some(('/', rest)) => {
                    glob(rest, s)
                        || s.iter()
                            .enumerate()
                            .any(|(at, c)| *c == '/' && glob(rest, &s[at + 1..]))
                }
                _ => (0..=s.len()).any(|at| glob(rest, &s[at..])),
            }
        }
        Some('*') => {
            for at in 0..=s.len() {
                if glob(&p[1..], &s[at..]) {
                    return true;
                }
                if s.get(at) == Some(&'/') {
                    break;
                }
            }
            false
        }
        Some('?') => s.first().is_some_and(|c| *c != '/') && glob(&p[1..], &s[1..]),
        Some('[') => match class(p) {
            Some((matches, len)) => {
                s.first().is_some_and(|c| *c != '/' && matches(*c)) && glob(&p[len..], &s[1..])
            }
            None => s.first() == Some(&'[') && glob(&p[1..], &s[1..]),
        },
        Some('\\') if p.len() > 1 => s.first() == Some(&p[1]) && glob(&p[2..], &s[1..]),
        Some(c) => s.first() == Some(c) && glob(&p[1..], &s[1..]),
    }
}

/// The class `[...]` at the start of `p`: what it matches, and its length; `None` where it does
/// not close.
fn class(p: &[char]) -> Option<(impl Fn(char) -> bool, usize)> {
    let mut at = 1;
    let negated = matches!(p.get(at), Some('^' | '!'));
    if negated {
        at += 1;
    }
    let mut ranges = Vec::new();
    let start = at;
    while at < p.len() && (p[at] != ']' || at == start) {
        let mut low = p[at];
        if low == '\\' && at + 1 < p.len() {
            at += 1;
            low = p[at];
        }
        let mut high = low;
        if p.get(at + 1) == Some(&'-') && p.get(at + 2).is_some_and(|c| *c != ']') {
            high = p[at + 2];
            at += 2;
        }
        ranges.push((low, high));
        at += 1;
    }
    if at >= p.len() {
        return None;
    }
    let matches = move |c: char| ranges.iter().any(|(l, h)| *l <= c && c <= *h) != negated;
    Some((matches, at + 1))
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-images-built-from-dockerfile
    use super::*;

    fn kept(ignore: &str, paths: &[&str]) -> Vec<String> {
        let mut entries: Vec<Entry> = paths
            .iter()
            .map(|p| Entry {
                path: p.to_string(),
                mode: 0o644,
                kind: Kind::File(Vec::new()),
            })
            .collect();
        entries.push(Entry {
            path: FILE.into(),
            mode: 0o644,
            kind: Kind::File(ignore.as_bytes().to_vec()),
        });
        apply(entries, "Dockerfile")
            .into_iter()
            .map(|e| e.path)
            .filter(|p| p != FILE)
            .collect()
    }

    #[test]
    fn a_pattern_leaves_out_a_file_and_all_under_a_folder() {
        let paths = [
            "Dockerfile",
            "target",
            "target/debug/x",
            "src/main.rs",
            "notes.md",
        ];
        assert_eq!(
            kept("# build output\ntarget\n*.md\n", &paths),
            ["Dockerfile", "src/main.rs"]
        );
    }

    #[test]
    fn an_exception_brings_back_what_an_earlier_line_left_out() {
        let paths = [
            "secrets/a.key",
            "secrets/keep.txt",
            "docs/x.md",
            "README.md",
        ];
        assert_eq!(
            kept("secrets\n!secrets/keep.txt\n**/*.md\n!README.md\n", &paths),
            ["secrets/keep.txt", "README.md"]
        );
    }

    #[test]
    fn the_globs_match_as_docker_reads_them() {
        let paths = [
            "a/b/c.log",
            "c.log",
            "x1",
            "xy",
            "x/1",
            "/odd",
            "data/2024/x.csv",
        ];
        assert_eq!(
            kept("**/*.log", &paths),
            ["x1", "xy", "x/1", "/odd", "data/2024/x.csv"]
        );
        assert_eq!(kept("x?", &paths)[..3], ["a/b/c.log", "c.log", "x/1"]);
        assert_eq!(kept("x[0-9]", &paths)[2..4], ["xy", "x/1"]);
        assert_eq!(kept("/data/**", &paths).last().unwrap(), "/odd");
        assert_eq!(kept("x[!0-9]", &paths)[2..4], ["x1", "x/1"]);
    }

    #[test]
    fn the_dockerfile_and_the_ignore_file_are_always_sent() {
        assert_eq!(kept("*\n", &["Dockerfile", "other"]), ["Dockerfile"]);
        // Without a `.dockerignore` every entry stays.
        let entries = vec![Entry {
            path: "a".into(),
            mode: 0o644,
            kind: Kind::Folder,
        }];
        assert_eq!(apply(entries.clone(), "Dockerfile"), entries);
    }
}
