//! What a Git URL's Definition reaches of the host: each path it mounts and each variable it
//! reads, which a start allows only by name (SEC-host-access-asked-for-urls).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use brood_devcontainer::Definition;

use crate::claude::resolved;

/// What a start allows by name, for this start alone (§4, §7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    pub paths: Vec<PathBuf>,
    pub env: Vec<String>,
}

/// What a Definition asks of the host that its start does not allow (§5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostAccess {
    /// The Definition, as a file for messages.
    pub file: PathBuf,
    /// Each path, resolved, and whether a mount of it is writable.
    pub paths: BTreeMap<PathBuf, bool>,
    /// The names of the variables; none carries its value.
    pub env: Vec<String>,
}

/// What `definition`, of a Git URL whose clone lies at `clone` on this host, or in the volume
/// without one, asks of the host beyond `allowed`. Each mount of a host path gets the resolved path
/// that was compared as its source (§4), and what lies in the clone asks for nothing. To be asked once Brood left out the mounts it replaces.
pub fn beyond(
    definition: &mut Definition,
    clone: Option<&Path>,
    allowed: &Allowed,
) -> Option<HostAccess> {
    let allowed_paths: Vec<PathBuf> = allowed.paths.iter().map(|p| resolved(p)).collect();
    let mut paths = BTreeMap::new();
    let own = std::iter::once(&mut definition.workspace_mount).chain(&mut definition.mounts);
    for mount in own {
        let Some(path) = crate::host_path(mount).map(resolved) else {
            continue;
        };
        mount.source = Some(path.display().to_string());
        if !clone.is_some_and(|c| path.starts_with(c)) && !allowed_paths.contains(&path) {
            *paths.entry(path).or_default() |= !mount.read_only;
        }
    }
    let mut env = definition.host_variables.clone();
    env.retain(|name| !allowed.env.contains(name));
    let file = definition.file.clone();
    (!paths.is_empty() || !env.is_empty()).then_some(HostAccess { file, paths, env })
}

/// `text` as one word of a POSIX shell: a repository wrote it, and a user copies it.
fn word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+:@%".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        text.to_string()
    } else {
        // A control character reaches no terminal.
        let shown: String = text
            .chars()
            .flat_map(|c| {
                if c.is_control() {
                    c.escape_default().collect()
                } else {
                    vec![c]
                }
            })
            .collect();
        format!("'{}'", shown.replace('\'', r"'\''"))
    }
}

impl fmt::Display for HostAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = |p: &Path| word(&p.display().to_string());
        let mounts = self.paths.iter().map(|(p, writable)| {
            let how = if *writable { "writable" } else { "read-only" };
            format!("the host's {} ({how})", path(p))
        });
        let reads = self.env.iter().map(|n| format!("the variable {}", word(n)));
        let asked: Vec<String> = mounts.chain(reads).collect();
        let options = self
            .paths
            .keys()
            .map(|p| format!("--allow-host-path {}", path(p)));
        let names = self
            .env
            .iter()
            .map(|n| format!("--allow-host-env {}", word(n)));
        let options: Vec<String> = options.chain(names).collect();
        write!(
            f,
            "{}: the definition of a Git URL reaches {}, which a start allows only by name. Read \
             the definition first; what you allow holds for this start alone: {}",
            self.file.display(),
            asked.join(", "),
            options.join(" ")
        )
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-host-access-asked-for-urls
    use super::*;

    const CLONE: &str = "/brood-none/clone";

    fn definition(properties: &str) -> Definition {
        let text = format!(r#"{{ "image": "debian", {properties} }}"#);
        let env = |name: &str| Some(format!("/value-of-{name}"));
        let file = Path::new(CLONE).join(".devcontainer.json");
        brood_devcontainer::resolve(Path::new(CLONE), &file, &text, &env).unwrap()
    }

    fn asked(properties: &str, allowed: &Allowed) -> Option<HostAccess> {
        beyond(&mut definition(properties), Some(Path::new(CLONE)), allowed)
    }

    fn allowed(paths: &[&str], env: &[&str]) -> Allowed {
        Allowed {
            paths: paths.iter().map(PathBuf::from).collect(),
            env: env.iter().map(|n| n.to_string()).collect(),
        }
    }

    #[test]
    fn every_path_and_variable_is_named_at_once_and_no_value() {
        let properties = r#"
            "mounts": [
                "type=bind,source=/brood-none/a b,target=/a",
                { "source": "/brood-none/b", "target": "/b" },
                "type=bind,source=/brood-none/c,target=/c,readonly",
                "source=cache,target=/cache",
                "type=tmpfs,target=/t"
            ],
            "containerEnv": { "X": "${localEnv:TOKEN}" },
            "remoteEnv": { "Y": "${localEnv:OTHER:else}" }"#;
        let said = asked(properties, &Allowed::default()).unwrap().to_string();
        for part in [
            "'/brood-none/a b' (writable)",
            "/brood-none/b (writable)",
            "/brood-none/c (read-only)",
            "the variable OTHER, the variable TOKEN",
            "--allow-host-path '/brood-none/a b' --allow-host-path /brood-none/b",
            "--allow-host-env OTHER --allow-host-env TOKEN",
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        assert!(!said.contains("value-of"), "{said}");
        let all = allowed(
            &["/brood-none/a b", "/brood-none/b", "/brood-none/x/../c"],
            &["TOKEN", "OTHER"],
        );
        assert_eq!(asked(properties, &all), None);
        // The clone's own mount, and what stays in the engine, ask for nothing.
        assert_eq!(
            asked(r#""mounts": ["source=v,target=/v"]"#, &Allowed::default()),
            None
        );
    }

    #[test]
    fn a_variable_in_each_property_that_takes_one_is_asked_for_but_in_a_binds_source() {
        for property in [
            r#""name": "${localEnv:V}""#,
            r#""containerUser": "${localEnv:V}""#,
            r#""remoteUser": "${localEnv:V}""#,
            r#""workspaceFolder": "${localEnv:V}""#,
            r#""runArgs": ["--hostname", "${localEnv:V}"]"#,
            r#""postStartCommand": "echo ${localEnv:V}""#,
            r#""onCreateCommand": ["echo", "${localEnv:V}"]"#,
            r#""postCreateCommand": { "a": "echo ${localEnv:V}" }"#,
            r#""mounts": ["type=bind,source=/brood-none/a,target=${localEnv:V}"]"#,
            r#""mounts": ["type=volume,source=v${localEnv:V},target=/a"]"#,
            r#""mounts": [{ "source": "v${localEnv:V}", "target": "/a" }]"#,
        ] {
            let of = asked(property, &allowed(&["/brood-none/a"], &[]));
            let of = of.unwrap_or_else(|| panic!("{property} asks for nothing"));
            assert_eq!(of.env, ["V"], "{property}");
        }
        for mount in [
            r#""mounts": ["type=bind,source=${localEnv:V}/a,target=/a"]"#,
            r#""mounts": ["target=/a,type=bind, src=${localEnv:V}/a"]"#,
            r#""mounts": [{ "type": "bind", "source": "${localEnv:V}/a", "target": "/a" }]"#,
        ] {
            let of = asked(mount, &Allowed::default()).unwrap();
            assert!(of.env.is_empty(), "{mount}: {:?}", of.env);
            assert!(of.paths.contains_key(Path::new("/value-of-V/a")));
        }
    }

    #[test]
    fn what_lies_in_the_clone_asks_for_nothing_and_the_folder_around_it_does() {
        let mount = |path: &str| {
            format!(r#""mounts": ["type=bind,source=${{localWorkspaceFolder}}/{path},target=/m"]"#)
        };
        assert_eq!(asked(&mount("data"), &Allowed::default()), None);
        assert!(asked(&mount(".."), &Allowed::default()).is_some());
        assert!(asked(&mount("../clone-2"), &Allowed::default()).is_some());
    }

    #[test]
    fn a_permission_covers_its_path_alone_and_the_one_a_link_leads_to() {
        let root = std::env::temp_dir().join(format!("brood-access-{}", std::process::id()));
        std::fs::create_dir_all(root.join("real/below")).unwrap();
        let link = root.join("link");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(root.join("real"), &link).unwrap();
        let root = std::fs::canonicalize(&root).unwrap();
        let mount = |path: &str| {
            let source = root.join(path);
            format!(
                r#""mounts": ["type=bind,source={},target=/m"]"#,
                source.display()
            )
        };
        let of = |path: &str| Allowed {
            paths: vec![root.join(path)],
            env: Vec::new(),
        };
        assert!(asked(&mount("real"), &of("real/below")).is_some());
        assert!(asked(&mount("real/below"), &of("real")).is_some());
        // The mount gets the path that was compared, and the message names it.
        let mut linked = definition(&mount("link"));
        let asks = beyond(&mut linked, Some(Path::new(CLONE)), &Allowed::default()).unwrap();
        assert!(asks.paths.contains_key(&root.join("real")));
        let source = linked.mounts[0].source.clone().unwrap();
        assert_eq!(Path::new(&source), root.join("real"));
        assert_eq!(asked(&mount("link"), &of("real")), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_a_repository_names_is_one_word_for_the_shell() {
        assert_eq!(word("/a/$(x); y"), "'/a/$(x); y'");
        assert_eq!(word("it's"), r"'it'\''s'");
        assert_eq!(word("a\u{1b}[2J"), r"'a\u{1b}[2J'");
    }
}
