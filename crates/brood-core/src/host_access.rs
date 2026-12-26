//! What a Git URL's Definition reaches of the host: each path it mounts and each variable it
//! reads, which a start allows only by name (SEC-host-access-asked-each-start).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use brood_devcontainer::Definition;

use crate::CoreError;
use crate::paths::{as_the_kernel, unfollowed};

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
    /// The clone on this host whose container asks, which the user can make a local folder's (§11).
    pub clone: Option<PathBuf>,
}

/// What `definition`, of a Git URL whose clone lies at `clone` on this host, or in the volume
/// without one, asks of the host beyond `allowed`. Each mount of a host path gets the path the
/// kernel resolves as its source, which is the path compared (§4;
/// SEC-host-paths-as-kernel-resolves §2), and what lies in the clone asks for nothing. To be asked
/// once Brood left out the mounts it replaces, and `refuse_unfollowed` let the others pass.
pub(crate) fn beyond(
    definition: &mut Definition,
    clone: Option<&Path>,
    allowed: &Allowed,
) -> Option<HostAccess> {
    let allowed_paths: Vec<PathBuf> = allowed.paths.iter().map(|p| as_the_kernel(p)).collect();
    let mut paths = BTreeMap::new();
    let own = std::iter::once(&mut definition.workspace_mount).chain(&mut definition.mounts);
    for mount in own {
        let Some(path) = crate::host_path(mount).map(as_the_kernel) else {
            continue;
        };
        mount.source = Some(path.display().to_string());
        if !clone.is_some_and(|c| path.starts_with(c)) && !allowed_paths.contains(&path) {
            *paths.entry(path).or_default() |= !mount.read_only;
        }
    }
    let env = beyond_env([&definition.host_variables], allowed);
    let file = definition.file.clone();
    (!paths.is_empty() || !env.is_empty()).then_some(HostAccess {
        file,
        paths,
        env,
        clone: None,
    })
}

/// The variables of `lists` that `allowed` does not name, each once and in order.
fn beyond_env<'a>(
    lists: impl IntoIterator<Item = &'a Vec<String>>,
    allowed: &Allowed,
) -> Vec<String> {
    let mut env: Vec<String> = lists.into_iter().flatten().cloned().collect();
    env.retain(|name| !allowed.env.contains(name));
    env.sort();
    env.dedup();
    env
}

/// Refuses the variables of `lists`, which a start would fill into what it runs in a container
/// that exists already, where `allowed` does not name them. `clone` is its source on this host.
pub(crate) fn refuse_variables<'a>(
    definition: &Definition,
    lists: impl IntoIterator<Item = &'a Vec<String>>,
    allowed: &Allowed,
    clone: Option<&Path>,
) -> Result<(), CoreError> {
    let env = beyond_env(lists, allowed);
    if env.is_empty() {
        return Ok(());
    }
    Err(CoreError::HostAccess(Box::new(HostAccess {
        file: definition.file.clone(),
        paths: BTreeMap::new(),
        env,
        clone: clone.map(Path::to_path_buf),
    })))
}

/// How the user makes `clone` a local folder's, and what that means (§11).
pub(crate) fn made_local(clone: &Path) -> String {
    format!(
        "Once `brood rm` removed its container, `brood up {}` starts the clone as your own local \
         folder, whose definition reaches this host and runs commands on it unasked",
        word(&clone.display().to_string())
    )
}

/// The mounts of `definition` from the host, each with its source.
fn from_host(definition: &Definition) -> impl Iterator<Item = (&brood_devcontainer::Mount, &Path)> {
    std::iter::once(&definition.workspace_mount)
        .chain(&definition.mounts)
        .filter_map(|mount| Some((mount, crate::host_path(mount)?)))
}

fn refusal(definition: &Definition, mount: &brood_devcontainer::Mount, why: String) -> CoreError {
    CoreError::Workspace(format!(
        "{}: the mount {} → {} {why}",
        definition.file.display(),
        mount.source.as_deref().unwrap_or_default(),
        mount.target
    ))
}

/// Refuses a mount of `definition` whose path Brood cannot follow to its end: it could neither be
/// compared nor named (§4).
pub(crate) fn refuse_unfollowed(definition: &Definition) -> Result<(), CoreError> {
    for (mount, source) in from_host(definition) {
        if let Some((at, e)) = unfollowed(source) {
            let why = format!(
                "passes {}, which brood cannot follow ({e}), so it cannot tell what of the host \
                 the mount reaches",
                at.display()
            );
            return Err(refusal(definition, mount, why));
        }
    }
    Ok(())
}

/// Refuses a mount of `definition`, which `beyond` read, whose path leads elsewhere by now: the old
/// container of a rebuild still runs while the image is built, and it can write to the clone.
pub(crate) fn refuse_moved(definition: &Definition) -> Result<(), CoreError> {
    refuse_unfollowed(definition)?;
    for (mount, source) in from_host(definition) {
        let now = as_the_kernel(source);
        if now != source {
            let why = format!(
                "leads to {} since brood checked it; something changed a link meanwhile",
                now.display()
            );
            return Err(refusal(definition, mount, why));
        }
    }
    Ok(())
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
        )?;
        let Some(clone) = &self.clone else {
            return Ok(());
        };
        write!(f, ". {}", made_local(clone))
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-host-access-asked-each-start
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
    fn a_link_that_leads_nowhere_is_refused_and_a_missing_folder_is_not() {
        let root = std::env::temp_dir().join(format!("brood-nowhere-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("file"), "").unwrap();
        let link = |to: &str, at: &str| std::os::unix::fs::symlink(to, root.join(at)).unwrap();
        link("/brood-none/later", "dangling");
        link("round", "round");
        let refused = |path: &str| {
            let source = root.join(path);
            let source = source.display();
            let mount = format!(r#""mounts": ["type=bind,source={source},target=/m"]"#);
            refuse_unfollowed(&definition(&mount)).is_err()
        };
        for path in ["dangling", "dangling/below", "round", "file/below"] {
            assert!(refused(path), "{path}");
        }
        for path in ["missing", "missing/below", "file", "dangling/../missing"] {
            assert!(!refused(path), "{path}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_path_is_asked_for_and_mounted_where_the_kernel_resolves_it() {
        //! Verifies: SEC-host-paths-as-kernel-resolves
        // `<clone>/l/..`, with `l` a link out of the clone: its text names the clone, which asks
        // for nothing; the kernel names the folder that holds the link's target, which is asked
        // for, and mounted as the path compared.
        let root = std::env::temp_dir().join(format!("brood-access-dots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("clone")).unwrap();
        std::fs::create_dir_all(root.join("data/inner")).unwrap();
        let root = std::fs::canonicalize(&root).unwrap();
        std::os::unix::fs::symlink(root.join("data/inner"), root.join("clone/l")).unwrap();
        let clone = root.join("clone");
        let text = format!(
            r#"{{ "image": "debian", "mounts": ["type=bind,source={}/l/..,target=/d"] }}"#,
            clone.display()
        );
        let file = clone.join(".devcontainer.json");
        let mut definition = brood_devcontainer::resolve(&clone, &file, &text, &|_| None).unwrap();
        let asked = beyond(&mut definition, Some(&clone), &Allowed::default()).unwrap();
        let data = root.join("data");
        assert_eq!(asked.paths.keys().collect::<Vec<_>>(), [&data]);
        assert_eq!(definition.mounts[0].source.as_deref(), data.to_str());
        let allowed = Allowed {
            paths: vec![clone.join("l/..")],
            env: Vec::new(),
        };
        let mut definition = brood_devcontainer::resolve(&clone, &file, &text, &|_| None).unwrap();
        assert!(beyond(&mut definition, Some(&clone), &allowed).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_a_repository_names_is_one_word_for_the_shell() {
        assert_eq!(word("/a/$(x); y"), "'/a/$(x); y'");
        assert_eq!(word("it's"), r"'it'\''s'");
        assert_eq!(word("a\u{1b}[2J"), r"'a\u{1b}[2J'");
    }
}
