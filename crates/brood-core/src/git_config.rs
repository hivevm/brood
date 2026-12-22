//! The git configuration a Workspace gets: the host's, as a copy Brood writes and binds read-only at
//! git's system level, or none; and `gh` as git's credential helper for GitHub where the Workspace
//! gets `gh`'s login (SEC-git-config-given-read-only).

use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use brood_devcontainer::{Definition, Mount, MountKind};

use crate::CoreError;

/// The label with the choice of git a container was created with (§11).
pub const GIT_LABEL: &str = "brood.git";

/// Where the copy of the host's configuration lies in a container (§8).
pub const HOST_TARGET: &str = "/brood/git/host";

/// The folder in a container that holds what Brood binds of git (§9).
const GIT_TARGET: &str = "/brood/git";

/// The copies of the host's files, each with where git reads it on the host (§1). `credentials`
/// and `~/.git-credentials` are never among them.
const COPIES: [&str; 4] = ["config", "gitconfig", "ignore", "attributes"];

/// The variables by which Brood sets `gh` as git's helper for GitHub (§10).
const HELPER_URLS: [&str; 2] = ["https://github.com", "https://gist.github.com"];

/// A choice of git: the host's configuration, or none (§2). Git profiles follow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Git {
    #[default]
    Host,
    None,
}

impl Git {
    /// The choice `text` names: `host` or `none`. Any other word is refused by its name (§2).
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        match text {
            "host" => Ok(Self::Host),
            "none" => Ok(Self::None),
            _ => Err(CoreError::Workspace(format!(
                "'{text}' is no choice of git: it takes host or none"
            ))),
        }
    }
}

impl fmt::Display for Git {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Host => "host",
            Self::None => "none",
        })
    }
}

/// The choice of git that the label of a container names; `None` where Brood made it before the
/// label. A label that is no choice is refused by its text, with `brood rm <name>`, unless a
/// rebuild names a choice (`chosen`) and so makes the container anew (§11).
pub(crate) fn git_of_label(
    labels: &HashMap<String, String>,
    workspace: &str,
    chosen: bool,
) -> Result<Option<Git>, CoreError> {
    let Some(text) = labels.get(GIT_LABEL) else {
        return Ok(None);
    };
    match Git::parse(text) {
        Ok(git) => Ok(Some(git)),
        Err(_) if chosen => Ok(None),
        Err(error) => Err(CoreError::Workspace(format!(
            "the label {GIT_LABEL} '{text}' of the container of '{workspace}' cannot be read \
             ({error}), so brood cannot tell which git configuration it has; `brood rebuild \
             {workspace} --git <choice>` makes it anew with a choice, and `brood rm {workspace}` \
             removes that container"
        ))),
    }
}

/// The folder `brood/git` under the host user's configuration.
fn folder(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    crate::settings::folder(env).map(|brood| brood.join("git"))
}

/// The copy of the host's configuration, `brood/git/host` (§5).
pub(crate) fn host_copy(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    folder(env).map(|git| git.join("host"))
}

/// Each file of the host that git reads as global, by the name of its copy (§1).
fn host_files(env: &dyn Fn(&str) -> Option<String>) -> Vec<(&'static str, PathBuf)> {
    let absolute = |name: &str| env(name).filter(|v| v.starts_with('/')).map(PathBuf::from);
    let home = absolute("HOME");
    let git = absolute("XDG_CONFIG_HOME")
        .or_else(|| home.as_ref().map(|h| h.join(".config")))
        .map(|config| config.join("git"));
    let mut files = Vec::new();
    for name in COPIES {
        let file = match name {
            "gitconfig" => home.as_ref().map(|h| h.join(".gitconfig")),
            _ => git.as_ref().map(|g| g.join(name)),
        };
        files.extend(file.map(|f| (name, f)));
    }
    files
}

/// The text of `system`, which git reads at the system level: the image's own file, the copies of
/// `ignore` and `attributes` where the host has them, then the copies of `config` and `gitconfig`,
/// so that the later wins (§5).
fn system_text(copied: &[&str]) -> String {
    let mut text = String::from("[include]\n\tpath = /etc/gitconfig\n");
    let has = |name: &str| copied.contains(&name);
    if has("ignore") || has("attributes") {
        text.push_str("[core]\n");
    }
    if has("ignore") {
        text.push_str(&format!("\texcludesFile = {HOST_TARGET}/ignore\n"));
    }
    if has("attributes") {
        text.push_str(&format!("\tattributesFile = {HOST_TARGET}/attributes\n"));
    }
    for name in ["config", "gitconfig"] {
        text.push_str(&format!("[include]\n\tpath = {HOST_TARGET}/{name}\n"));
    }
    text
}

/// Writes the copy of the host's configuration anew: a copy of each file of clause 1 the host has,
/// and none of one it no longer has, and the file `system`. Each folder has the mode `0700` and
/// each file `0600`, each written by a rename, so that a reader sees the old file or the new one
/// whole. No copy's content reaches an error (§5, §7).
#[cfg(test)]
pub(crate) fn write_host_copy(env: &dyn Fn(&str) -> Option<String>) -> Result<PathBuf, CoreError> {
    HostCopy::of(env).write()
}

/// Where the copy of the host's configuration lies, and the host's files it copies, as the host's
/// environment names them when a start is planned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostCopy {
    git: Option<PathBuf>,
    files: Vec<(&'static str, PathBuf)>,
}

impl HostCopy {
    pub(crate) fn of(env: &dyn Fn(&str) -> Option<String>) -> Self {
        Self {
            git: folder(env),
            files: host_files(env),
        }
    }

    /// Writes the copy anew, by clauses 5 and 7.
    pub(crate) fn write(&self) -> Result<PathBuf, CoreError> {
        write_copy(self.git.as_deref(), &self.files)
    }
}

fn write_copy(git: Option<&Path>, files: &[(&'static str, PathBuf)]) -> Result<PathBuf, CoreError> {
    let refused = |what: &str, e: std::io::Error| {
        CoreError::Workspace(format!(
            "cannot write the copy of git's configuration {what}: {e}"
        ))
    };
    let git = git.ok_or_else(|| {
        CoreError::Workspace("cannot write the copy of git's configuration: no HOME".into())
    })?;
    let host = git.join("host");
    for dir in [git, host.as_path()] {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| refused(&format!("in {}", dir.display()), e))?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| refused(&format!("in {}", dir.display()), e))?;
    }
    let mut copied = Vec::new();
    for (name, file) in files.iter().cloned() {
        let copy = host.join(name);
        match std::fs::metadata(&file) {
            Ok(meta) if meta.is_file() => {
                let content = std::fs::read(&file)
                    .map_err(|e| refused(&format!("from {}", file.display()), e))?;
                write_by_rename(&copy, &content)
                    .map_err(|e| refused(&format!("to {}", copy.display()), e))?;
                copied.push(name);
            }
            _ => match std::fs::remove_file(&copy) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(refused(&format!("of {}", copy.display()), e));
                }
                _ => {}
            },
        }
    }
    let system = host.join("system");
    write_by_rename(&system, system_text(&copied).as_bytes())
        .map_err(|e| refused(&format!("to {}", system.display()), e))?;
    Ok(host)
}

/// Writes `content` to `file` by a rename of a file of the mode `0600` beside it.
fn write_by_rename(file: &Path, content: &[u8]) -> std::io::Result<()> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    // A name of its own for each write, so that two starts at once each rename a whole file. It
    // lies in `brood/git`, beside the folder a container binds, so that a start that is killed
    // leaves no part of a copy where a Workspace sees it; a rename stays on one file system.
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = file.parent().unwrap_or(Path::new("/"));
    let outside = folder.parent().unwrap_or(folder);
    let bound = folder.file_name().unwrap_or_default().to_string_lossy();
    let temporary = outside.join(format!(".{bound}-{name}.{}.{n}.new", std::process::id()));
    let written = (|| {
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)?;
        out.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        out.write_all(content)?;
        out.sync_all()?;
        std::fs::rename(&temporary, file)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Whether a variable named `name` is one of git's that Brood sets for GitHub's helper (§10).
fn is_helper_variable(name: &str) -> bool {
    name == "GIT_CONFIG_COUNT"
        || ["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// The mounts and the variables of git that a new container gets (§8, §10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Given {
    pub mounts: Vec<Mount>,
    pub env: Vec<(String, String)>,
}

/// What a Workspace of `definition` gets of git by `git`, and with `gh` where it gets `gh`'s login:
/// the mounts and the variables. Refuses, before the engine, a Definition that sets what Brood
/// sets, or mounts at, in, or around `/brood/git` (§8, §9, §10).
pub(crate) fn apply(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
    git: &Git,
    gh: bool,
) -> Result<Given, CoreError> {
    let file = definition.file.display();
    let set = |name: &str| {
        definition.container_env.contains_key(name) || definition.remote_env.contains_key(name)
    };
    let names = || {
        definition
            .container_env
            .keys()
            .chain(definition.remote_env.keys())
    };
    let mut mounts = Vec::new();
    let mut variables = Vec::new();
    if *git == Git::Host {
        if let Some(name) = ["GIT_CONFIG_SYSTEM", "GIT_CONFIG_NOSYSTEM"]
            .into_iter()
            .find(|n| set(n))
        {
            return Err(CoreError::Workspace(format!(
                "{file}: the definition sets {name}, and brood gives git the host's configuration \
                 at the system level; --git none (git in the API) starts it without"
            )));
        }
        let around = |target: &str| crate::home::overlap(Path::new(target), Path::new(GIT_TARGET));
        let own = std::iter::once(&definition.workspace_mount).chain(&definition.mounts);
        if let Some(mount) = own.into_iter().find(|m| around(&m.target)) {
            return Err(CoreError::Workspace(format!(
                "{file}: a mount at {} lies at, in, or around {GIT_TARGET}, where brood binds the \
                 host's git configuration; --git none (git in the API) starts it without",
                mount.target
            )));
        }
        let host = host_copy(env).ok_or_else(|| {
            CoreError::Workspace(
                "the host names no HOME for git's configuration; --git none (git in the API) \
                 starts it without"
                    .into(),
            )
        })?;
        mounts.push(Mount {
            kind: MountKind::Bind,
            source: Some(host.display().to_string()),
            target: HOST_TARGET.into(),
            read_only: true,
            subpath: None,
            tmpfs: Default::default(),
        });
        variables.push((
            "GIT_CONFIG_SYSTEM".to_string(),
            format!("{HOST_TARGET}/system"),
        ));
    }
    if gh {
        if let Some(name) = names().find(|n| is_helper_variable(n)) {
            return Err(CoreError::Workspace(format!(
                "{file}: the definition sets {name}, and brood sets gh as git's credential helper \
                 for GitHub by GIT_CONFIG_COUNT and its pairs, where the Workspace gets gh's login"
            )));
        }
        variables.extend(helper_variables());
    }
    Ok(Given {
        mounts,
        env: variables,
    })
}

/// The variables that set `gh` as git's only credential helper for GitHub: for each URL, an empty
/// helper that drops those before it, then `gh`'s (§10).
fn helper_variables() -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for url in HELPER_URLS {
        let key = format!("credential.{url}.helper");
        pairs.push((key.clone(), String::new()));
        pairs.push((key, "!gh auth git-credential".to_string()));
    }
    let mut variables = vec![("GIT_CONFIG_COUNT".to_string(), pairs.len().to_string())];
    for (n, (key, value)) in pairs.into_iter().enumerate() {
        variables.push((format!("GIT_CONFIG_KEY_{n}"), key));
        variables.push((format!("GIT_CONFIG_VALUE_{n}"), value));
    }
    variables
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-git-config-given-read-only
    use super::*;

    struct Home(PathBuf);

    impl Home {
        fn new(case: &str) -> Self {
            let home =
                std::env::temp_dir().join(format!("brood-git-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(home.join(".config/git")).unwrap();
            Self(home)
        }

        fn env(&self) -> impl Fn(&str) -> Option<String> + use<> {
            let home = self.0.display().to_string();
            move |name| (name == "HOME").then(|| home.clone())
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_choice_is_host_or_none_and_another_word_is_refused_by_name() {
        assert_eq!(Git::parse("host").unwrap(), Git::Host);
        assert_eq!(Git::parse("none").unwrap(), Git::None);
        let error = Git::parse("work").unwrap_err().to_string();
        assert!(error.contains("'work'"), "{error}");
        assert_eq!(Git::default().to_string(), "host");
    }

    #[test]
    fn an_unreadable_label_is_refused_with_brood_rm_unless_a_rebuild_chooses() {
        let labels = HashMap::from([(GIT_LABEL.to_string(), "work".to_string())]);
        let error = git_of_label(&labels, "alpha", false)
            .unwrap_err()
            .to_string();
        for said in [GIT_LABEL, "'work'", "brood rm alpha", "--git <choice>"] {
            assert!(error.contains(said), "{said}: {error}");
        }
        assert_eq!(git_of_label(&labels, "alpha", true).unwrap(), None);
        assert_eq!(git_of_label(&HashMap::new(), "alpha", false).unwrap(), None);
        let host = HashMap::from([(GIT_LABEL.to_string(), "none".to_string())]);
        assert_eq!(
            git_of_label(&host, "alpha", false).unwrap(),
            Some(Git::None)
        );
    }

    #[test]
    fn the_copy_holds_the_four_files_never_credentials_and_drops_one_the_host_removed() {
        let home = Home::new("copy");
        let env = home.env();
        let git = home.0.join(".config/git");
        std::fs::write(git.join("config"), "[user]\n\tname = Host\n").unwrap();
        std::fs::write(home.0.join(".gitconfig"), "[core]\n\teditor = vi\n").unwrap();
        std::fs::write(git.join("ignore"), "*.log\n").unwrap();
        std::fs::write(git.join("attributes"), "*.png binary\n").unwrap();
        std::fs::write(git.join("credentials"), "https://u:secret@github.com\n").unwrap();
        std::fs::write(home.0.join(".git-credentials"), "https://u:secret@x\n").unwrap();
        let copy = write_host_copy(&env).unwrap();
        assert_eq!(copy, home.0.join(".config/brood/git/host"));
        let mut names: Vec<String> = std::fs::read_dir(&copy)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["attributes", "config", "gitconfig", "ignore", "system"]
        );
        assert_eq!(
            std::fs::read_to_string(copy.join("config")).unwrap(),
            "[user]\n\tname = Host\n"
        );
        for file in std::fs::read_dir(&copy).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(!text.contains("secret"), "{text}");
        }
        // The modes: 0700 for each folder, 0600 for each file.
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&copy), 0o700);
        assert_eq!(mode(copy.parent().unwrap()), 0o700);
        for name in ["config", "system"] {
            assert_eq!(mode(&copy.join(name)), 0o600, "{name}");
        }
        // A file the host removed is gone from the copy, and `system` no longer names it.
        std::fs::remove_file(git.join("ignore")).unwrap();
        std::fs::remove_file(home.0.join(".gitconfig")).unwrap();
        write_host_copy(&env).unwrap();
        assert!(!copy.join("ignore").exists() && !copy.join("gitconfig").exists());
        let system = std::fs::read_to_string(copy.join("system")).unwrap();
        assert!(!system.contains("excludesFile"), "{system}");
        // The host's own files are as they were.
        assert_eq!(
            std::fs::read_to_string(git.join("config")).unwrap(),
            "[user]\n\tname = Host\n"
        );
    }

    #[test]
    fn a_fault_of_the_copy_names_no_content_and_leaves_no_part_in_the_bound_folder() {
        let home = Home::new("fault");
        let env = home.env();
        let marker = "MARKER-OF-THE-HOST";
        std::fs::write(
            home.0.join(".gitconfig"),
            format!("[user]\n\tname = {marker}\n"),
        )
        .unwrap();
        let copy = write_host_copy(&env).unwrap();
        // `system` cannot be replaced by a file now.
        std::fs::remove_file(copy.join("system")).unwrap();
        std::fs::create_dir(copy.join("system")).unwrap();
        let error = write_host_copy(&env).unwrap_err().to_string();
        assert!(
            error.contains("system") && !error.contains(marker),
            "{error}"
        );
        let parts = |dir: &Path| {
            std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".new"))
                .collect::<Vec<_>>()
        };
        assert_eq!(parts(&copy), Vec::<String>::new());
        assert_eq!(parts(copy.parent().unwrap()), Vec::<String>::new());
    }

    #[test]
    fn system_includes_the_images_file_names_the_copies_then_config_then_gitconfig() {
        let text = system_text(&["config", "gitconfig", "ignore", "attributes"]);
        let at = |what: &str| text.find(what).unwrap_or_else(|| panic!("{what}: {text}"));
        assert!(at("path = /etc/gitconfig") < at("excludesFile = /brood/git/host/ignore"));
        assert!(at("excludesFile") < at("attributesFile = /brood/git/host/attributes"));
        assert!(at("attributesFile") < at("path = /brood/git/host/config"));
        assert!(at("/brood/git/host/config") < at("path = /brood/git/host/gitconfig"));
        let bare = system_text(&[]);
        assert!(!bare.contains("[core]"), "{bare}");
    }

    fn definition(env: &[(&str, &str)], mounts: &[&str]) -> Definition {
        let volume = |target: &&str| Mount {
            kind: MountKind::Volume,
            source: Some("v".into()),
            target: target.to_string(),
            read_only: false,
            subpath: None,
            tmpfs: Default::default(),
        };
        crate::claude::tests::definition(mounts.iter().map(volume).collect(), env)
    }

    #[test]
    fn host_binds_the_copy_read_only_and_names_its_system_file_and_none_adds_nothing() {
        let home = Home::new("mounts");
        let env = home.env();
        let Given {
            mounts,
            env: variables,
        } = apply(&definition(&[], &[]), &env, &Git::Host, false).unwrap();
        assert_eq!(mounts.len(), 1);
        let mount = &mounts[0];
        assert_eq!(mount.target, HOST_TARGET);
        assert!(mount.read_only && mount.kind == MountKind::Bind);
        let copy = home.0.join(".config/brood/git/host").display().to_string();
        assert_eq!(mount.source.as_deref(), Some(copy.as_str()));
        assert_eq!(
            variables,
            [(
                "GIT_CONFIG_SYSTEM".to_string(),
                "/brood/git/host/system".to_string()
            )]
        );
        assert!(variables.iter().all(|(n, _)| n != "GIT_CONFIG_GLOBAL"));
        let Given {
            mounts,
            env: variables,
        } = apply(&definition(&[], &[]), &env, &Git::None, false).unwrap();
        assert!(mounts.is_empty() && variables.is_empty());
    }

    #[test]
    fn a_definition_that_sets_what_brood_sets_or_mounts_at_brood_git_is_refused_for_host() {
        let home = Home::new("conflicts");
        let env = home.env();
        for (d, says) in [
            (
                definition(&[("GIT_CONFIG_SYSTEM", "/x")], &[]),
                "GIT_CONFIG_SYSTEM",
            ),
            (
                definition(&[("GIT_CONFIG_NOSYSTEM", "1")], &[]),
                "GIT_CONFIG_NOSYSTEM",
            ),
            (definition(&[], &["/brood/git"]), "/brood/git"),
            (definition(&[], &["/brood/git/host/x"]), "/brood/git/host/x"),
            (definition(&[], &["/brood"]), "at /brood "),
            (definition(&[], &["/"]), "at / "),
        ] {
            let error = apply(&d, &env, &Git::Host, false).unwrap_err().to_string();
            assert!(
                error.contains(says) && error.contains("--git none"),
                "{error}"
            );
            assert!(apply(&d, &env, &Git::None, false).is_ok(), "{says}");
        }
        // A remoteEnv counts as well, and a mount beside it passes.
        let mut d = definition(&[], &["/brood/gitx", "/data"]);
        assert!(apply(&d, &env, &Git::Host, false).is_ok());
        d.remote_env
            .insert("GIT_CONFIG_SYSTEM".into(), Some("/x".into()));
        assert!(apply(&d, &env, &Git::Host, false).is_err());
    }

    #[test]
    fn ghs_login_sets_gh_as_gits_only_helper_for_github_for_each_choice() {
        let home = Home::new("helper");
        let env = home.env();
        let expected = [
            ("GIT_CONFIG_COUNT", "4"),
            ("GIT_CONFIG_KEY_0", "credential.https://github.com.helper"),
            ("GIT_CONFIG_VALUE_0", ""),
            ("GIT_CONFIG_KEY_1", "credential.https://github.com.helper"),
            ("GIT_CONFIG_VALUE_1", "!gh auth git-credential"),
            (
                "GIT_CONFIG_KEY_2",
                "credential.https://gist.github.com.helper",
            ),
            ("GIT_CONFIG_VALUE_2", ""),
            (
                "GIT_CONFIG_KEY_3",
                "credential.https://gist.github.com.helper",
            ),
            ("GIT_CONFIG_VALUE_3", "!gh auth git-credential"),
        ]
        .map(|(n, v)| (n.to_string(), v.to_string()));
        for git in [Git::Host, Git::None] {
            let Given { env: variables, .. } =
                apply(&definition(&[], &[]), &env, &git, true).unwrap();
            let helper: Vec<_> = variables
                .into_iter()
                .filter(|(n, _)| is_helper_variable(n))
                .collect();
            assert_eq!(helper, expected, "{git}");
            let Given { env: without, .. } =
                apply(&definition(&[], &[]), &env, &git, false).unwrap();
            assert!(without.iter().all(|(n, _)| !is_helper_variable(n)), "{git}");
        }
        // A Definition that sets one of them is refused where Brood sets them, and starts without.
        for name in ["GIT_CONFIG_COUNT", "GIT_CONFIG_KEY_0", "GIT_CONFIG_VALUE_7"] {
            let d = definition(&[(name, "x")], &[]);
            let error = apply(&d, &env, &Git::None, true).unwrap_err().to_string();
            assert!(error.contains(name), "{error}");
            assert!(apply(&d, &env, &Git::None, false).is_ok());
        }
    }
}
