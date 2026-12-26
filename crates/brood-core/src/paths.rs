//! One rule for a host path (SEC-host-paths-as-kernel-resolves §2). A host path has two readings:
//!
//! - the kernel's, [`as_the_kernel`]: each symbolic link followed where it stands, so a `..` after
//!   a link leaves the link's target;
//! - the text's, [`by_its_text`]: each `..` taken away with the name before it, then the links of
//!   what exists resolved.
//!
//! A source an engine binds is judged by both, since an engine may bind either; a path Brood opens
//! or names itself reads as the kernel resolves it. No other module of `brood-core` resolves a host
//! path; the read of a build context stays apart. Each read here reads the host, so a caller reads
//! within the bound of a folder that does not answer (API-host-folder-reads-bounded).

use std::path::{Component, Path, PathBuf};

use crate::CoreError;

/// Where the kernel resolves `path`: made absolute from the working folder, and resolved from its
/// first component on. Each component that exists is resolved physically, and a `..` after it
/// leads where the system follows it, so that `~/x/../new` with `~/x` linked to `/data/x` names
/// `/data/new`. The rest, which does not exist yet and which an engine or Brood may make, is kept
/// as written, a `..` in it taken away with the name before it. Below a name that does not exist,
/// nothing is read.
pub fn as_the_kernel(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    // The part that exists, resolved, and the names after it that do not exist yet.
    let mut real = PathBuf::new();
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => real.push(component),
            Component::CurDir => {}
            Component::ParentDir => {
                if rest.pop().is_none() {
                    real.pop();
                }
            }
            Component::Normal(name) => {
                let found = if rest.is_empty() {
                    std::fs::canonicalize(real.join(name)).ok()
                } else {
                    None
                };
                match found {
                    Some(found) => real = found,
                    None => rest.push(name),
                }
            }
        }
    }
    rest.iter().fold(real, |path, name| path.join(name))
}

/// Where the text of `path` leads: `path` without `.` and `..`, its deepest existing ancestor with
/// its symbolic links resolved, and the rest as written, so a folder that does not exist yet still
/// compares by where it would lie. A `..` with no name before it is dropped, as `/..` is `/`.
pub(crate) fn by_its_text(path: &Path) -> PathBuf {
    let lexical = without_dots(path);
    let mut existing = lexical.as_path();
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = std::fs::canonicalize(existing) {
            return rest.iter().rev().fold(real, |path, part| path.join(part));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                existing = parent;
            }
            _ => return lexical,
        }
    }
}

/// The kernel's reading of `path`, which must exist: the error says why it does not, or why it
/// cannot be followed.
pub(crate) fn existing(path: &Path) -> std::io::Result<PathBuf> {
    std::fs::canonicalize(path)
}

/// Where the text's reading cannot say where `path` ends on the host, and why: at a link that leads
/// nowhere, or below a folder this user may not read. A part that does not exist yet is none.
pub(crate) fn unfollowed(path: &Path) -> Option<(PathBuf, std::io::Error)> {
    for existing in without_dots(path).ancestors() {
        match std::fs::canonicalize(existing) {
            Ok(_) => return None,
            Err(e) if e.kind() != std::io::ErrorKind::NotFound || existing.is_symlink() => {
                return Some((existing.to_path_buf(), e));
            }
            Err(_) => {}
        }
    }
    None
}

/// `path` without `.` and `..` by its text alone, its links left as they are: each `..` takes the
/// name before it away, and one with none before it is dropped.
pub(crate) fn without_dots(path: &Path) -> PathBuf {
    let mut lexical = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                lexical.pop();
            }
            other => lexical.push(other),
        }
    }
    lexical
}

/// A mount's target, a path in the container, without `.`, a doubled slash, and a trailing slash:
/// two targets are one where these are equal. A `..` stays as written. The one rule for the place
/// of a login (SEC-logins-host-or-none §3) and for a Feature's mount against the Definition's
/// (API-definition-subset-grown-by-adrs §11).
pub(crate) fn without_single_dots(target: &str) -> PathBuf {
    Path::new(target)
        .components()
        .filter(|c| *c != Component::CurDir)
        .collect()
}

/// Creates each missing folder with the mode `0700`, since the engine binds no missing source
/// (SEC-logins-host-or-none §3). A folder that exists keeps its mode; missing parents get the usual
/// one.
pub(crate) fn create_missing(folders: &[PathBuf]) -> Result<(), CoreError> {
    use std::os::unix::fs::DirBuilderExt;
    for folder in folders.iter().filter(|f| !f.exists()) {
        if let Some(parent) = folder.parent() {
            std::fs::create_dir_all(parent).map_err(CoreError::Io)?;
        }
        match std::fs::DirBuilder::new().mode(0o700).create(folder) {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                return Err(CoreError::Io(e));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Creates each of `files` that is missing, empty, with the mode `0600`; its folder is made first
/// by [`create_missing`]. One that exists keeps what it holds and its mode
/// (SEC-logins-host-or-none §3).
pub(crate) fn create_missing_files(files: &[PathBuf]) -> Result<(), CoreError> {
    use std::os::unix::fs::OpenOptionsExt;
    for file in files {
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(file);
        match made {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                return Err(CoreError::Io(e));
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod source_files {
    //! The source files of `brood-core`, for the tests that read them for what they call.
    use std::path::{Path, PathBuf};

    /// The text of a source file before its module of tests: the first `mod` whose line follows a
    /// `#[cfg(...)]` that names `test`.
    pub(crate) fn before_tests(text: &str) -> &str {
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

    /// Each `.rs` file under `dir`, its subfolders included.
    pub(crate) fn sources(dir: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(sources(&path));
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-host-paths-as-kernel-resolves
    use super::source_files::{before_tests, sources};
    use super::*;

    /// A scratch folder of `case`, its links resolved, removed with its guard.
    struct Root(PathBuf);

    impl Root {
        fn new(case: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("brood-paths-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Self(std::fs::canonicalize(&root).unwrap())
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_two_readings_part_at_dots_after_a_link() {
        let root = Root::new("readings");
        let r = &root.0;
        std::fs::create_dir_all(r.join("folder")).unwrap();
        std::fs::create_dir_all(r.join("home/secret/inner")).unwrap();
        std::os::unix::fs::symlink(r.join("home/secret/inner"), r.join("folder/l")).unwrap();
        // (path, the kernel's reading, the text's reading)
        let cases: Vec<(PathBuf, PathBuf, PathBuf)> = vec![
            // The link's side, and the folder that holds the link.
            (
                r.join("folder/l/.."),
                r.join("home/secret"),
                r.join("folder"),
            ),
            (
                r.join("folder/l"),
                r.join("home/secret/inner"),
                r.join("home/secret/inner"),
            ),
            // A part that does not exist is a folder that may be made, and a `..` leaves it.
            (
                r.join("folder/new/../l/.."),
                r.join("home/secret"),
                r.join("folder"),
            ),
            (
                r.join("folder/new/a/../b"),
                r.join("folder/new/b"),
                r.join("folder/new/b"),
            ),
            // `/..` is `/`.
            (
                PathBuf::from("/../.."),
                PathBuf::from("/"),
                PathBuf::from("/"),
            ),
        ];
        for (path, kernel, text) in cases {
            assert_eq!(as_the_kernel(&path), kernel, "{}", path.display());
            assert_eq!(by_its_text(&path), text, "{}", path.display());
        }
        // A relative path: the kernel reads it from the working folder, the text keeps it so.
        let here = std::env::current_dir().unwrap();
        assert_eq!(
            as_the_kernel(Path::new("a/../b")),
            as_the_kernel(&here).join("b")
        );
        assert_eq!(by_its_text(Path::new("a/../b")), PathBuf::from("b"));
    }

    #[test]
    fn dots_after_a_link_are_judged_where_the_kernel_resolves_them_by_every_caller() {
        // The home's rule, a clone target, and the start preview each judge `<folder>/l/..`.
        let root = Root::new("callers");
        let r = &root.0;
        let (home, folder) = (r.join("home/me"), r.join("src/alpha"));
        std::fs::create_dir_all(home.join("secret/inner")).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::os::unix::fs::symlink(home.join("secret/inner"), folder.join("l")).unwrap();
        let dots = folder.join("l/..");
        let kernel = home.join("secret");
        // The home's rule refuses it as a mount's source.
        let text = r#"{ "image": "debian" }"#;
        let file = folder.join(".devcontainer.json");
        let mut definition = brood_devcontainer::resolve(&folder, &file, text, &|_| None).unwrap();
        definition.mounts = vec![brood_devcontainer::Mount {
            kind: brood_devcontainer::MountKind::Bind,
            source: Some(dots.display().to_string()),
            target: "/probe".into(),
            read_only: false,
            subpath: None,
            tmpfs: Default::default(),
        }];
        let home_text = home.display().to_string();
        let env = move |name: &str| (name == "HOME").then(|| home_text.clone());
        let error = crate::home::refuse(&definition, &env, Some(&folder), None)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!("lies in the home ({})", home.display())),
            "{error}"
        );
        // A clone into it lies where the kernel resolves it.
        assert_eq!(crate::git::host_parent(&dots), kernel);
        // The start preview names the folder of a clone into it, and of a start of it, so too.
        let url = "https://git.example/team/hello";
        let named = crate::start_steps::named(crate::start_steps::Source::Url {
            url,
            into: Some(&dots),
        });
        assert_eq!(named.into, Some(kernel.clone()));
        assert_eq!(named.folder.unwrap(), Some(kernel.join("hello")));
        let named = crate::start_steps::named(crate::start_steps::Source::Folder(&dots));
        assert_eq!(named.folder.unwrap(), Some(kernel));
    }

    #[test]
    fn a_missing_folder_is_made_for_the_user_alone_and_an_existing_one_keeps_its_mode() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("brood-login-mode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let missing = root.join("home/.config/gh");
        let parent = root.join("home/.config");
        let existing = root.join("home/.claude");
        std::fs::create_dir_all(&existing).unwrap();
        std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o755)).unwrap();
        create_missing(&[missing.clone(), existing.clone()]).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&missing), 0o700);
        assert_ne!(mode(&parent), 0o700);
        assert_eq!(mode(&existing), 0o755);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn no_other_module_resolves_a_host_path() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        // The read of a build context stays apart (SEC-host-paths-as-kernel-resolves, Out of
        // scope).
        let apart = [src.join("paths.rs"), src.join("build.rs")];
        let mut found = Vec::new();
        for file in sources(&src) {
            if apart.contains(&file) || file.starts_with(src.join("build")) {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            for word in ["canonicalize(", "fn resolved(", "fn without_dots("] {
                if before_tests(&text).contains(word) {
                    found.push(format!("{} names {word}", file.display()));
                }
            }
        }
        assert!(found.is_empty(), "{found:#?}");
    }

    /// The tests that `xdg` alone makes of a variable's value
    /// (SEC-host-paths-as-kernel-resolves §2).
    const TESTS_OF_A_VALUE: [&str; 6] = [
        "is_absolute(",
        "is_relative(",
        "has_root(",
        "is_empty(",
        "starts_with('/')",
        "starts_with(\"/\")",
    ];

    /// The tests of `TESTS_OF_A_VALUE` that `code` makes of `HOME` or an `XDG_` variable it reads:
    /// in the statement that reads it, or in the function of the same file it is passed to.
    fn tests_of_a_variable(code: &str) -> Vec<String> {
        let tests = |text: &str| TESTS_OF_A_VALUE.iter().any(|t| text.contains(t));
        let mut found = Vec::new();
        for (at, _) in code.match_indices("(\"") {
            let name: String = code[at + 2..]
                .chars()
                .take_while(|c| c.is_ascii_uppercase() || *c == '_')
                .collect();
            let read = name == "HOME" || name.starts_with("XDG_");
            if !read || !code[at + 2 + name.len()..].starts_with("\")") {
                continue;
            }
            // `xdg::missing` names a variable for a refusal and reads none.
            if code[..at].ends_with("missing") {
                continue;
            }
            let rest = &code[at..];
            if tests(&rest[..rest.find(';').unwrap_or(rest.len())]) {
                found.push(format!("{name} in the statement that reads it"));
            }
            if let Some(called) = callee(&code[..at])
                && let Some(body) = body_of(code, called)
                && tests(body)
            {
                found.push(format!("{name} in fn {called}, which it is passed to"));
            }
        }
        found
    }

    /// The name of the function whose call `before` leaves open, where a read such as
    /// `env("HOME")` is passed on.
    fn callee(before: &str) -> Option<&str> {
        let mut depth = 0;
        let open = before.char_indices().rev().find_map(|(at, c)| {
            match c {
                ')' => depth += 1,
                '(' if depth == 0 => return Some(at),
                '(' => depth -= 1,
                _ => {}
            }
            None
        })?;
        let start = before[..open]
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
            .map_or(0, |at| at + 1);
        Some(&before[start..open])
    }

    /// The body of the function `name` that `code` defines, up to its closing brace.
    fn body_of<'a>(code: &'a str, name: &str) -> Option<&'a str> {
        let start = code.find(&format!("fn {name}("))?;
        let open = start + code[start..].find('{')?;
        let mut depth = 0;
        for (at, c) in code[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(&code[open..open + at]);
                    }
                }
                _ => {}
            }
        }
        None
    }

    #[test]
    fn a_test_of_a_variable_is_found_where_it_is_read_and_where_it_is_passed() {
        let read_and_tested = "let home = (shared.env)(\"HOME\").filter(|h| !h.is_empty());\n";
        assert_eq!(
            tests_of_a_variable(read_and_tested),
            ["HOME in the statement that reads it"]
        );
        let passed_and_tested = "fn dir_of(runtime: Option<&OsStr>) -> PathBuf {\n\
             runtime.filter(|r| Path::new(r).is_absolute()).map(PathBuf::from).unwrap()\n\
             }\n\
             fn dir() -> PathBuf {\n\
             dir_of(std::env::var_os(\"XDG_RUNTIME_DIR\").as_deref())\n\
             }\n";
        assert_eq!(
            tests_of_a_variable(passed_and_tested),
            ["XDG_RUNTIME_DIR in fn dir_of, which it is passed to"]
        );
        let through_xdg = "let home = xdg::home(env).filter(|h| !h.is_empty());\n\
             let refused = xdg::missing(\"HOME\").is_empty();\n";
        assert!(tests_of_a_variable(through_xdg).is_empty());
    }

    #[test]
    fn no_other_source_tests_a_variable_for_a_folder() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut found = Vec::new();
        for krate in ["brood-core", "brood-api", "brood-cli"] {
            let src = crates.join(krate).join("src");
            for file in sources(&src) {
                if file == src.join("xdg.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&file).unwrap();
                let code: String = before_tests(&text)
                    .lines()
                    .filter(|line| !line.trim_start().starts_with("//"))
                    .map(|line| format!("{line}\n"))
                    .collect();
                for test in tests_of_a_variable(&code) {
                    found.push(format!("{} tests {test}", file.display()));
                }
            }
        }
        assert!(found.is_empty(), "{found:#?}");
    }
}
