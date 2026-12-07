//! What a `.dockerignore` at the context's root leaves out of the build's archive, by Docker's
//! rules of that file (ARC-images-built-from-dockerfile §3).
//!
//! Each line is a pattern, a comment after `#`, or empty. A pattern matches a path, or any folder
//! it lies in. `*` stands for any run of characters but `/`, `?` for one of them, and `[...]` for
//! one of a class, `[^...]` for one outside it, as Go's `filepath.Match` reads them. `**` stands
//! for any number of folders. A pattern after `!` brings back what an earlier one left out; the
//! last pattern that matches decides. The Dockerfile and the `.dockerignore` itself always go to
//! the engine, as Docker sends them.

use super::{Entry, Kind};

/// The name of the file at the context's root.
pub(crate) const FILE: &str = ".dockerignore";

#[derive(Clone, Debug)]
struct Pattern {
    glob: Vec<char>,
    exception: bool,
}

/// The patterns of a `.dockerignore`, and the paths kept whatever they say.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ignore {
    patterns: Vec<Pattern>,
    always: Vec<String>,
}

impl Ignore {
    pub(crate) fn parse(text: &str) -> Self {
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
        Self {
            patterns,
            always: vec![FILE.to_string()],
        }
    }

    /// These patterns, with the Dockerfile at `dockerfile` kept whatever they say.
    pub(crate) fn keeping(mut self, dockerfile: Option<String>) -> Self {
        self.always.extend(dockerfile);
        self
    }

    /// Whether the archive keeps `path`.
    pub(crate) fn keeps(&self, path: &str) -> bool {
        self.always.iter().any(|a| a == path) || !self.excluded(path)
    }

    /// Whether anything under the folder `path` may be kept: it is not left out, a pattern may
    /// bring something under it back, or a path kept always lies under it.
    pub(crate) fn may_keep_under(&self, path: &str) -> bool {
        !self.excluded(path)
            || self.patterns.iter().any(|p| p.exception)
            || self
                .always
                .iter()
                .any(|a| a.starts_with(&format!("{path}/")))
    }

    /// Whether the last pattern that matches `path`, or a folder it lies in, leaves it out.
    fn excluded(&self, path: &str) -> bool {
        let chars: Vec<char> = path.chars().collect();
        let mut out = false;
        for pattern in &self.patterns {
            let mut parents = chars
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == '/')
                .map(|(at, _)| &chars[..at]);
            if glob(&pattern.glob, &chars) || parents.any(|p| glob(&pattern.glob, p)) {
                out = !pattern.exception;
            }
        }
        out
    }
}

/// Adds `/<name>` to the `.dockerignore` among `entries`, or makes one that names it: the engine
/// reads that file as the Dockerfile and copies it nowhere.
pub(crate) fn leave_out(entries: &mut Vec<Entry>, name: &str) {
    let line = format!("\n/{name}\n");
    match entries.iter_mut().find(|e| e.path == FILE) {
        Some(Entry {
            kind: Kind::File(bytes),
            ..
        }) => bytes.extend_from_slice(line.as_bytes()),
        _ => entries.push(Entry {
            path: FILE.into(),
            mode: 0o644,
            kind: Kind::File(line.trim_start().as_bytes().to_vec()),
        }),
    }
}

/// Whether the glob `p` matches all of `s`.
fn glob(p: &[char], s: &[char]) -> bool {
    match p.first() {
        None => s.is_empty(),
        Some('*') if p.get(1) == Some(&'*') => {
            let rest = &p[2..];
            let rest = rest.strip_prefix(&['/']).unwrap_or(rest);
            if rest.is_empty() {
                return true;
            }
            // No folder, or any number of whole ones.
            glob(rest, s)
                || s.iter()
                    .enumerate()
                    .any(|(at, c)| *c == '/' && glob(rest, &s[at + 1..]))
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
/// not close. Only `^` negates it, as in Go.
fn class(p: &[char]) -> Option<(impl Fn(char) -> bool, usize)> {
    let mut at = 1;
    let negated = p.get(at) == Some(&'^');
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
        let ignore = Ignore::parse(ignore).keeping(Some("Dockerfile".into()));
        paths
            .iter()
            .filter(|p| ignore.keeps(p))
            .map(|p| p.to_string())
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
        let ignore = Ignore::parse("target\n");
        assert!(!ignore.may_keep_under("target"));
        assert!(Ignore::parse("target\n!target/keep").may_keep_under("target"));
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
            "x!",
            "x/1",
            "data/2024/x.csv",
            ".log",
        ];
        assert_eq!(
            kept("**/*.log", &paths),
            ["x1", "xy", "x!", "x/1", "data/2024/x.csv"]
        );
        // `**` without a `/` after it stands for whole folders only.
        assert_eq!(kept("**.log", &paths), paths[..7]);
        assert_eq!(
            kept("x?", &paths),
            ["a/b/c.log", "c.log", "x/1", "data/2024/x.csv", ".log"]
        );
        assert_eq!(kept("x[0-9]", &paths)[2..4], ["xy", "x!"]);
        assert_eq!(kept("x[^0-9]", &paths)[2..4], ["x1", "x/1"]);
        // `!` in a class is a character, as in Go.
        assert_eq!(kept("x[!0-9]", &paths)[2..4], ["xy", "x/1"]);
        assert_eq!(kept("/data/**", &paths).len(), 7);
    }

    #[test]
    fn the_dockerfile_and_the_ignore_file_are_always_kept() {
        assert_eq!(
            kept("*\n", &["Dockerfile", "other", FILE]),
            ["Dockerfile", FILE]
        );
        let ignore = Ignore::parse("build\n").keeping(Some("build/Dockerfile".into()));
        assert!(ignore.may_keep_under("build"));
        assert!(ignore.keeps("build/Dockerfile") && !ignore.keeps("build/out"));
    }

    #[test]
    fn a_name_left_out_joins_the_ignore_file_or_makes_one() {
        let mut entries = Vec::new();
        leave_out(&mut entries, ".brood.Dockerfile");
        assert_eq!(
            entries[0].kind,
            Kind::File(b"/.brood.Dockerfile\n".to_vec())
        );
        leave_out(&mut entries, "other");
        assert_eq!(
            entries[0].kind,
            Kind::File(b"/.brood.Dockerfile\n\n/other\n".to_vec())
        );
    }
}
