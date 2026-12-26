//! `brood claude` and the logins a local folder's Workspace shares, against a real engine, with a
//! stub of the `claude` command in the Workspace and a host home of the test's own, so that the
//! user's own `~/.claude` and `gh` login are never touched. Run by scripts/check-integration.sh,
//! which builds the server binaries and sets BROOD_SERVER_DIR.
//! Verifies: G-8 SEC-logins-host-or-none OPS-programs-installed-from-host-copies

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use bollard::Docker;
use bollard::query_parameters::{
    ListContainersOptionsBuilder, ListVolumesOptions, RemoveContainerOptionsBuilder,
    RemoveVolumeOptions,
};

/// The stub: it names its arguments, its folder, and whether it sees the host's file of the
/// configuration, then ends with 7.
const STUB: &str = "#!/bin/sh\n\
                    printf 'stub[%s] in %s sees [%s]\\n' \"$*\" \"$(pwd)\" \
                    \"$(ls -A \"${CLAUDE_CONFIG_DIR:-$HOME/.claude}\" 2>/dev/null | grep -x host-secret)\"\n\
                    exit 7\n";

/// A folder of its own for one test, removed at the end with every Workspace started from it.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(case: &str) -> Self {
        let root = std::env::temp_dir().join(format!("brood-cl-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("state")).unwrap();
        // The host's logins, each with a file the Workspaces must see.
        std::fs::create_dir_all(root.join("home/.claude")).unwrap();
        std::fs::write(root.join("home/.claude/host-secret"), "secret\n").unwrap();
        std::fs::create_dir_all(root.join("home/.config/gh")).unwrap();
        std::fs::write(root.join("home/.config/gh/hosts.yml"), "github.com: {}\n").unwrap();
        let stub = root.join("stub");
        std::fs::create_dir_all(&stub).unwrap();
        std::fs::write(stub.join("claude"), STUB).unwrap();
        std::fs::set_permissions(stub.join("claude"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        Self { root }
    }

    /// A folder `<root>/src/<name>` whose Dev Container mounts the stub into the login PATH,
    /// and the host's `~/.claude` itself, as a NUC project does, where `own_mount` asks for it.
    /// Its remote user is not root, which a rootful engine would withhold Claude Code's login
    /// from (OPS-claude-data-kept-per-workspace §4).
    fn definition(&self, name: &str, own_mount: bool) -> PathBuf {
        let folder = self.root.join("src").join(name);
        std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
        let (env, shared) = if own_mount {
            (
                r#""containerEnv": { "CLAUDE_CONFIG_DIR": "/home/vscode/.claude" },"#,
                r#""source=${localEnv:HOME}/.claude,target=/home/vscode/.claude,type=bind","#,
            )
        } else {
            ("", "")
        };
        let text = format!(
            r#"{{
                "image": "mcr.microsoft.com/devcontainers/base:debian",
                "remoteUser": "vscode",
                {env}
                "mounts": [
                    {shared}
                    "source={},target=/usr/local/bin,type=bind,readonly"
                ]
            }}"#,
            self.root.join("stub").display()
        );
        std::fs::write(folder.join(".devcontainer/devcontainer.json"), text).unwrap();
        // A GitHub remote gives it `gh`'s login, as `logins.gh` `auto` says.
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        let config = "[remote \"origin\"]\n\turl = https://github.com/me/app.git\n";
        std::fs::write(folder.join(".git/config"), config).unwrap();
        folder
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_brood"));
        command
            .args(args)
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env("HOME", self.root.join("home"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("GH_CONFIG_DIR")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_CACHE_HOME")
            .env_remove("XDG_DATA_HOME")
            .stdin(Stdio::null());
        command
    }

    /// Runs `brood <args>` and returns its status, standard output, and standard error.
    fn brood(&self, args: &[&str]) -> (Option<i32>, String, String) {
        self.brood_with_path(args, &std::env::var("PATH").unwrap())
    }

    /// Runs `brood <args>` with the host's programs at `path`.
    fn brood_with_path(&self, args: &[&str], path: &str) -> (Option<i32>, String, String) {
        let output = self
            .command(args)
            .env("PATH", path)
            .output()
            .expect("run brood");
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    fn home(&self) -> String {
        self.root.join("home").display().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let root = self.root.display().to_string();
        let _ = std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            runtime.block_on(async {
                let Ok(docker) = Docker::connect_with_defaults() else {
                    return;
                };
                for (id, source) in workspaces(&docker).await {
                    if source.starts_with(&root) {
                        let options = RemoveContainerOptionsBuilder::new().force(true).build();
                        let _ = docker.remove_container(&id, Some(options)).await;
                    }
                }
                // And the volumes Brood made for them, which name their source.
                let volumes = docker.list_volumes(None::<ListVolumesOptions>).await;
                let volumes = volumes.ok().and_then(|v| v.volumes).unwrap_or_default();
                for volume in volumes {
                    let ours = volume
                        .labels
                        .get("brood.source")
                        .is_some_and(|s| s.starts_with(&root));
                    if ours {
                        let _ = docker
                            .remove_volume(&volume.name, None::<RemoveVolumeOptions>)
                            .await;
                    }
                }
            });
            let _ = std::fs::remove_dir_all(&root);
        })
        .join();
    }
}

/// The Workspaces' containers: their ids and sources.
async fn workspaces(docker: &Docker) -> Vec<(String, String)> {
    let filters = std::collections::HashMap::from([("label", vec!["brood.workspace"])]);
    let options = ListContainersOptionsBuilder::new()
        .all(true)
        .filters(&filters)
        .build();
    docker
        .list_containers(Some(options))
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| {
            let source = c.labels.as_ref()?.get("brood.source")?.clone();
            Some((c.id?, source))
        })
        .collect()
}

/// Whether the engine has the volume `name`.
fn has_volume(name: &str) -> bool {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let docker = Docker::connect_with_defaults().expect("engine");
            docker.inspect_volume(name).await.is_ok()
        })
}

/// The labels of the volume `name`, where the engine has it.
fn volume_labels(name: &str) -> Option<std::collections::HashMap<String, String>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let docker = Docker::connect_with_defaults().expect("engine");
            docker.inspect_volume(name).await.ok().map(|v| v.labels)
        })
}

/// The mounts of the Workspace from `folder` at `/brood/git` or in it: each kind, volume name, and
/// whether it is writable.
fn git_mounts_of(folder: &Path) -> Vec<(String, String, bool)> {
    let folder = std::fs::canonicalize(folder).unwrap().display().to_string();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let docker = Docker::connect_with_defaults().expect("engine");
            let (id, _) = workspaces(&docker)
                .await
                .into_iter()
                .find(|(_, source)| *source == folder)
                .expect("the Workspace's container");
            docker
                .inspect_container(&id, None)
                .await
                .expect("inspect")
                .mounts
                .unwrap_or_default()
                .into_iter()
                .filter(|m| {
                    m.destination
                        .as_deref()
                        .is_some_and(|d| d.starts_with("/brood/git"))
                })
                .map(|m| {
                    (
                        m.typ.unwrap_or_default(),
                        m.name.unwrap_or_default(),
                        m.rw.unwrap_or(true),
                    )
                })
                .collect()
        })
}

/// The bind mounts of the Workspace from `folder`: each source and target.
fn mounts_of(folder: &Path) -> Vec<(String, String)> {
    let folder = std::fs::canonicalize(folder).unwrap().display().to_string();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let docker = Docker::connect_with_defaults().expect("engine");
            let (id, _) = workspaces(&docker)
                .await
                .into_iter()
                .find(|(_, source)| *source == folder)
                .expect("the Workspace's container");
            docker
                .inspect_container(&id, None)
                .await
                .expect("inspect")
                .mounts
                .unwrap_or_default()
                .into_iter()
                .map(|m| {
                    (
                        m.source.unwrap_or_default(),
                        m.destination.unwrap_or_default(),
                    )
                })
                .collect()
        })
}

#[test]
#[ignore = "needs a container engine"]
fn claude_runs_with_the_hosts_logins_in_every_workspace() {
    let scratch = Scratch::new("claude");
    let pid = std::process::id();
    let plain_name = format!("brood-cl-plain-{pid}");
    let nuc_name = format!("brood-cl-nuc-{pid}");
    let home = scratch.home();

    // A definition without the mounts: brood adds both logins at its own places.
    let plain = scratch.definition(&plain_name, false);
    let (status, stdout, stderr) = scratch.brood(&["up", plain.to_str().unwrap()]);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    // The stub on the PATH counts as Claude Code: nothing is installed.
    assert!(stdout.contains("claude:    present"), "{stdout}");
    let mounts = mounts_of(&plain);
    for wanted in [
        (format!("{home}/.claude"), "/brood/claude".to_string()),
        (
            format!("{home}/.config/gh/hosts.yml"),
            "/brood/gh/hosts.yml".to_string(),
        ),
    ] {
        assert!(mounts.contains(&wanted), "{wanted:?} missing: {mounts:?}");
    }

    // The commands given no container act on the current Workspace.
    let (status, _, stderr) = scratch.brood(&["use", &plain_name]);
    assert_eq!(status, Some(0), "brood use failed: {stderr}");

    // Headless: the result printed, Claude Code's status returned, in the Workspace's folder,
    // with the host's login in sight.
    let (status, stdout, stderr) = scratch.brood(&["claude", "-p", "say hi"]);
    assert_eq!(status, Some(7), "{stdout}\n{stderr}");
    assert!(
        stdout.contains(&format!(
            "stub[-p say hi] in /workspaces/{plain_name} sees [host-secret]"
        )),
        "{stdout}\n{stderr}"
    );
    // A prompt may start with a dash.
    let (status, stdout, _) = scratch.brood(&["claude", "-p", "-v?"]);
    assert_eq!(status, Some(7));
    assert!(stdout.contains("stub[-p -v?]"), "{stdout}");

    // Interactive: the same command in a terminal of the Brood Server.
    let (status, stdout, stderr) = scratch.brood(&["claude", "--", "--resume"]);
    assert_eq!(status, Some(7), "{stdout}\n{stderr}");
    assert!(stdout.contains("stub[--resume]"), "{stdout}\n{stderr}");

    // gh finds the host's login where GH_CONFIG_DIR points.
    let (status, stdout, stderr) =
        scratch.brood(&["exec", "--", "sh", "-c", "cat \"$GH_CONFIG_DIR/hosts.yml\""]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(stdout.contains("github.com"), "{stdout}");

    // A definition that mounts ~/.claude itself gets it at that place from brood.
    let nuc = scratch.definition(&nuc_name, true);
    let (status, _, stderr) = scratch.brood(&["up", nuc.to_str().unwrap()]);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    let mounts = mounts_of(&nuc);
    assert!(
        mounts.contains(&(format!("{home}/.claude"), "/home/vscode/.claude".into())),
        "{mounts:?}"
    );
    assert!(
        mounts.iter().all(|(_, target)| target != "/brood/claude"),
        "{mounts:?}"
    );
    assert!(
        mounts.contains(&(
            format!("{home}/.config/gh/hosts.yml"),
            "/brood/gh/hosts.yml".into()
        )),
        "{mounts:?}"
    );
    let (status, _, stderr) = scratch.brood(&["use", &nuc_name]);
    assert_eq!(status, Some(0), "brood use failed: {stderr}");
    let (status, stdout, stderr) = scratch.brood(&["claude", "-p", "x"]);
    assert_eq!(status, Some(7), "{stdout}\n{stderr}");
    assert!(stdout.contains("sees [host-secret]"), "{stdout}\n{stderr}");
}

/// A `curl` that answers as Anthropic's release folder does, with a Claude Code whose own install
/// fails, as it does without network.
const CURL: &str = r#"#!/bin/sh
out=/dev/stdout
while [ $# -gt 1 ]; do [ "$1" = --output ] && out=$2; shift; done
binary() {
  printf '#!/bin/sh\n[ "$1" != --version ] || { echo "9.9.9 (Claude Code)"; exit 0; }\n'
  printf '[ "$1" != install ] || exit 1\necho "copy[$*]"\n'
}
case "$1" in
  */stable) echo 9.9.9 ;;
  */9.9.9/manifest.json)
    sum=$(binary | sha256sum | cut -d' ' -f1)
    echo "{\"platforms\":{\"linux-x64\":{\"checksum\":\"$sum\"}}}" ;;
  */9.9.9/linux-x64/claude) binary > "$out" ;;
  *) echo "unexpected $1" >&2; exit 22 ;;
esac
"#;

#[test]
#[ignore = "needs a container engine"]
fn every_workspace_gets_claude_code_from_the_hosts_one_copy_which_none_can_reach() {
    let scratch = Scratch::new("copy");
    let bin = scratch.root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("curl"), CURL).unwrap();
    std::fs::set_permissions(bin.join("curl"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    for (case, loads) in [("first", true), ("second", false)] {
        let name = format!("brood-cl-{case}-{}", std::process::id());
        let folder = scratch.root.join("src").join(&name);
        std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
        // The image has neither curl nor wget.
        std::fs::write(
            folder.join(".devcontainer/devcontainer.json"),
            r#"{ "image": "debian:bookworm-slim" }"#,
        )
        .unwrap();
        let (status, stdout, stderr) =
            scratch.brood_with_path(&["up", folder.to_str().unwrap()], &path);
        assert_eq!(status, Some(0), "brood up failed: {stderr}");
        assert!(
            stdout.contains("claude:    installed"),
            "{stdout}\n{stderr}"
        );
        assert_eq!(stderr.contains("brood: loading-claude"), loads, "{stderr}");
        let (status, _, stderr) = scratch.brood(&["use", &name]);
        assert_eq!(status, Some(0), "{stderr}");
        let (status, stdout, stderr) = scratch.brood(&["claude", "-p", "hi"]);
        assert_eq!(status, Some(0), "{stdout}\n{stderr}");
        assert!(stdout.contains("copy[-p hi]"), "{stdout}\n{stderr}");
        let cache = format!("{}/.cache", scratch.home());
        let mounts = mounts_of(&folder);
        assert!(
            mounts.iter().all(|(source, _)| !source.starts_with(&cache)),
            "{mounts:?}"
        );
    }
}

// Verifies: OPS-programs-current-from-host-copies
#[test]
#[ignore = "needs a container engine"]
fn an_older_claude_code_is_brought_up_to_the_hosts_copy_and_a_newer_one_stays() {
    let scratch = Scratch::new("bring-up");
    let bin = scratch.root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("curl"), CURL).unwrap();
    std::fs::set_permissions(bin.join("curl"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    // Each Workspace has a Claude Code of its own, of the version given, in the folder given: the
    // copy's own place, or one first on PATH, where the copy does not go.
    let own = "/root/.local/bin";
    let first = "/usr/local/bin";
    for (case, version, at, said) in [
        (
            "older",
            "1.0.0",
            own,
            Some("brood: claude-brought-up Claude Code 1.0.0 → 9.9.9"),
        ),
        (
            "first",
            "1.0.0",
            first,
            Some("another Claude Code stands first on PATH and answers 1.0.0"),
        ),
        ("newer", "10.0.0", first, None),
        (
            "unread",
            "stub",
            own,
            Some(
                "claude-kept the Workspace's Claude Code stays: `claude --version` printed \
                 'stub (Claude Code)', which names no version",
            ),
        ),
    ] {
        let name = format!("brood-cl-up-{case}-{}", std::process::id());
        let (status, stdout, stderr) = up_with_claude(&scratch, &name, version, at, &path);
        assert_eq!(status, Some(0), "brood up failed: {stderr}");
        assert!(
            said.is_none_or(|said| stderr.contains(said)),
            "{said:?}\n{stderr}"
        );
        let brought_up = case == "older";
        assert_eq!(stderr.contains("→"), brought_up, "{stderr}");
        assert_eq!(
            stderr.contains("claude-kept"),
            matches!(case, "first" | "unread"),
            "{stderr}"
        );
        let state = if brought_up { "installed" } else { "present" };
        assert!(
            stdout.contains(&format!("claude:    {state}")),
            "{stdout}\n{stderr}"
        );
    }
    // Without a copy to compare, the Claude Code stays, and the start says why.
    let scratch = Scratch::new("bring-up-none");
    let bin = scratch.root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("curl"), NO_NETWORK).unwrap();
    std::fs::set_permissions(bin.join("curl"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let name = format!("brood-cl-up-uncompared-{}", std::process::id());
    let (status, stdout, stderr) = up_with_claude(&scratch, &name, "1.0.0", own, &path);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    assert!(
        stderr
            .contains("claude-kept Claude Code 1.0.0 stays, since no copy of the host's compares"),
        "{stderr}"
    );
    assert!(stdout.contains("claude:    present"), "{stdout}\n{stderr}");
}

/// Starts the Workspace `name`, whose Claude Code of `version` stands in the folder `at`, with the
/// host's `PATH` `path`: status, output, and error output of `brood up`.
fn up_with_claude(
    scratch: &Scratch,
    name: &str,
    version: &str,
    at: &str,
    path: &str,
) -> (Option<i32>, String, String) {
    let has = scratch.root.join(format!("has-{name}"));
    std::fs::create_dir_all(&has).unwrap();
    let claude = format!(
        "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo '{version} (Claude Code)'; exit 0; }}\n\
         echo \"had[$*]\"\n"
    );
    std::fs::write(has.join("claude"), claude).unwrap();
    std::fs::set_permissions(has.join("claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let folder = scratch.root.join("src").join(name);
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    let definition = format!(
        r#"{{ "image": "debian:bookworm-slim",
             "mounts": ["source={},target={at},type=bind"] }}"#,
        has.display()
    );
    std::fs::write(folder.join(".devcontainer/devcontainer.json"), definition).unwrap();
    scratch.brood_with_path(&["up", folder.to_str().unwrap()], path)
}

/// The host's `curl` without its network: each load fails.
const NO_NETWORK: &str = "#!/bin/sh\necho 'curl: (6) no host' >&2; exit 6\n";

// Verifies: SEC-logins-host-or-none
#[test]
#[ignore = "needs a container engine"]
fn ghs_login_is_its_hosts_file_alone_writable_shared_and_its_folder_the_users() {
    use std::os::unix::fs::MetadataExt;
    let scratch = Scratch::new("gh-file");
    let hosts = scratch.root.join("home/.config/gh/hosts.yml");
    let before = std::fs::metadata(&hosts).unwrap();
    let name = format!("brood-cl-ghfile-{}", std::process::id());
    let folder = scratch.root.join("src").join(&name);
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    std::fs::write(
        folder.join(".devcontainer/devcontainer.json"),
        r#"{ "image": "debian:bookworm-slim", "remoteUser": "nobody" }"#,
    )
    .unwrap();
    let source = folder.to_str().unwrap();
    let up = [
        "up",
        source,
        "--no-claude",
        "--no-gh",
        "--logins",
        "host:gh",
    ];
    let (status, _, stderr) = scratch.brood(&up);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    let (status, _, stderr) = scratch.brood(&["use", &name]);
    assert_eq!(status, Some(0), "{stderr}");
    let shell = |line: &str| {
        let (status, stdout, stderr) = scratch.brood(&["exec", "--", "sh", "-c", line]);
        assert_eq!(status, Some(0), "{line}: {stderr}");
        stdout
    };
    // The file alone, writable; the folders the engine made are the user's. The file keeps the
    // host's owner, checked on the host below: where the remote user takes the host user's IDs, the
    // container names that owner as the remote user too.
    let seen = shell(
        "stat -c %U /brood /brood/gh; ls -A /brood/gh; \
         echo own > /brood/gh/config.yml && echo wrote; cat /brood/gh/hosts.yml",
    );
    let lines: Vec<&str> = seen.lines().collect();
    assert_eq!(lines[..3], ["nobody", "nobody", "hosts.yml"], "{seen}");
    assert!(
        seen.contains("wrote") && seen.contains("github.com: {}"),
        "{seen}"
    );
    // Neither the owner nor the inode of the host's file changed, and `config.yml` stayed inside.
    let after = std::fs::metadata(&hosts).unwrap();
    assert_eq!((after.uid(), after.ino()), (before.uid(), before.ino()));
    assert!(!hosts.with_file_name("config.yml").exists());
    // A write in place on the host reaches the running Workspace.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&hosts)
        .unwrap();
    std::io::Write::write_all(&mut file, b"github.com:\n    user: carol\n").unwrap();
    drop(file);
    assert!(shell("cat /brood/gh/hosts.yml").contains("user: carol"));
}

#[test]
#[ignore = "needs a container engine"]
fn gh_comes_from_the_hosts_copy_without_its_login_and_its_login_without_gh() {
    let scratch = Scratch::new("gh");
    let bin = scratch.root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("curl"), NO_NETWORK).unwrap();
    std::fs::set_permissions(bin.join("curl"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    // The cache as a load leaves it: a release's archive, and its SHA-256 beside it.
    let release = scratch.root.join("gh_2/bin");
    std::fs::create_dir_all(&release).unwrap();
    std::fs::write(
        release.join("gh"),
        "#!/bin/sh\necho \"gh version 2.108.0 $*\"\n",
    )
    .unwrap();
    std::fs::set_permissions(release.join("gh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    for platform in ["linux_amd64", "linux_arm64"] {
        let kept = scratch.root.join("home/.cache/brood/gh").join(platform);
        std::fs::create_dir_all(&kept).unwrap();
        let script = r#"tar -czf "$1/2.108.0" -C "$2" gh_2/bin/gh
            sha256sum < "$1/2.108.0" | cut -d' ' -f1 > "$1/2.108.0.sha256""#;
        let packed = Command::new("sh")
            .args(["-ec", script, "-"])
            .args([&kept, &scratch.root])
            .status()
            .unwrap();
        assert!(packed.success());
    }
    let name = format!("brood-cl-gh-{}", std::process::id());
    let folder = scratch.root.join("src").join(&name);
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    // The Feature would need the network; a create command finds gh already.
    std::fs::write(
        folder.join(".devcontainer/devcontainer.json"),
        r#"{ "image": "debian:bookworm-slim", "postCreateCommand": "gh first",
             "features": { "ghcr.io/devcontainers/features/github-cli:1": {} } }"#,
    )
    .unwrap();
    let source = folder.to_str().unwrap();
    let up = ["up", source, "--no-claude", "--logins", "none"];
    let (status, _, stderr) = scratch.brood_with_path(&up, &path);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    for said in [
        "features-replaced",
        "installing-gh 2.108.0",
        "gh version 2.108.0 first",
    ] {
        assert!(stderr.contains(said), "{said}: {stderr}");
    }
    let (status, _, stderr) = scratch.brood(&["use", &name]);
    assert_eq!(status, Some(0), "{stderr}");
    let (status, stdout, stderr) = scratch.brood(&["exec", "--", "gh", "--version"]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(stdout.contains("gh version 2.108.0"), "{stdout}");
    let (status, stdout, stderr) =
        scratch.brood(&["exec", "--", "sh", "-c", "echo \"[$GH_CONFIG_DIR]\""]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(stdout.contains("[]"), "no login: {stdout}");
    // The login without the program: the one does not bring the other.
    let definition = r#"{ "image": "debian:bookworm-slim" }"#;
    std::fs::write(folder.join(".devcontainer/devcontainer.json"), definition).unwrap();
    let again = [
        "rebuild",
        &name,
        "--force",
        "--no-claude",
        "--no-gh",
        "--logins",
        "host:gh",
    ];
    let (status, _, stderr) = scratch.brood_with_path(&again, &path);
    assert_eq!(status, Some(0), "brood rebuild failed: {stderr}");
    assert!(!stderr.contains("gh-missing"), "{stderr}");
    let look = "echo \"[$GH_CONFIG_DIR]\"; command -v gh || echo no gh";
    let (status, stdout, stderr) = scratch.brood(&["exec", "--", "sh", "-c", look]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(
        stdout.contains("[/brood/gh]") && stdout.contains("no gh"),
        "{stdout}"
    );
}

#[test]
#[ignore = "needs a container engine"]
fn up_names_why_claude_code_cannot_be_installed_and_starts_all_the_same() {
    let scratch = Scratch::new("noclaude");
    let name = format!("brood-cl-bare-{}", std::process::id());
    let folder = scratch.root.join("src").join(&name);
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    // The image has bash, but neither curl nor wget, and the host has no curl either.
    std::fs::write(
        folder.join(".devcontainer/devcontainer.json"),
        r#"{ "image": "debian:bookworm-slim" }"#,
    )
    .unwrap();
    let (status, stdout, stderr) =
        scratch.brood_with_path(&["up", folder.to_str().unwrap()], "/nonexistent");
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    assert!(
        stderr.contains(
            "brood: installing-claude with Anthropic's installer in the Workspace: \
             the host has no curl"
        ),
        "{stderr}"
    );
    assert!(
        stdout.contains("claude:    unavailable (the image has neither curl nor wget"),
        "{stdout}"
    );
    // Without Claude Code, `brood claude` ends with 127 and says how it gets there.
    let (status, _, stderr) = scratch.brood(&["use", &name]);
    assert_eq!(status, Some(0), "{stderr}");
    let (status, _, stderr) = scratch.brood(&["claude", "-p", "x"]);
    assert_eq!(status, Some(127), "{stderr}");
    assert!(
        stderr.contains("installs it where the image has bash"),
        "{stderr}"
    );
}

#[test]
fn up_refuses_a_login_inside_the_other_before_the_engine() {
    let scratch = Scratch::new("taken");
    let folder = scratch.root.join("src").join("alpha");
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    std::fs::write(
        folder.join(".devcontainer/devcontainer.json"),
        r#"{ "image": "debian", "containerEnv": { "CLAUDE_CONFIG_DIR": "/l", "GH_CONFIG_DIR": "/l/gh" } }"#,
    )
    .unwrap();
    let output = scratch
        .command(&["up", folder.to_str().unwrap(), "--logins", "host"])
        .env("DOCKER_HOST", "unix:///nonexistent/brood.sock")
        .output()
        .expect("run brood");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "brood up accepted the places");
    assert!(stderr.contains("which overlap"), "{stderr}");
    assert!(!stderr.contains("container engine"), "{stderr}");
}

// Verifies: SEC-git-config-in-a-volume
#[test]
fn up_refuses_a_choice_of_git_or_a_definition_that_sets_its_system_level_before_the_engine() {
    let scratch = Scratch::new("git-refused");
    let folder = scratch.root.join("src").join("alpha");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(".devcontainer.json"),
        r#"{ "image": "debian", "containerEnv": { "GIT_CONFIG_SYSTEM": "/x" } }"#,
    )
    .unwrap();
    let up = |extra: &[&str]| {
        let mut args = vec!["up", folder.to_str().unwrap()];
        args.extend_from_slice(extra);
        let output = scratch
            .command(&args)
            .env("DOCKER_HOST", "unix:///nonexistent/brood.sock")
            .output()
            .expect("run brood");
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let said = up(&["--git", "Work"]);
    assert!(said.contains("'Work' is no choice of git"), "{said}");
    let said = up(&["--git", "work"]);
    assert!(said.contains("no git profile is named 'work'"), "{said}");
    let said = up(&[]);
    assert!(
        said.contains("GIT_CONFIG_SYSTEM") && said.contains("--git none"),
        "{said}"
    );
    assert!(!said.contains("container engine"), "{said}");
    // With none, it gets as far as the engine.
    let said = up(&["--git", "none"]);
    assert!(said.contains("container engine"), "{said}");
}

// Verifies: SEC-git-config-in-a-volume G-40
#[test]
#[ignore = "needs a container engine"]
fn git_reads_the_hosts_configuration_read_only_at_the_system_level_and_asks_gh_alone() {
    let scratch = Scratch::new("git-levels");
    let home = scratch.root.join("home");
    // The host's own files, with a helper of its own that must never run for GitHub.
    let gitconfig = "[user]\n\tname = Host Name\n\
                     [credential]\n\thelper = \"!f() { echo host >> /tmp/host-helper; }; f\"\n";
    std::fs::write(home.join(".gitconfig"), gitconfig).unwrap();
    std::fs::create_dir_all(home.join(".config/git")).unwrap();
    std::fs::write(home.join(".config/git/ignore"), "*.log\n").unwrap();
    // A stub of gh in the PATH answers git's question.
    let stub = scratch.root.join("stub");
    std::fs::write(
        stub.join("gh"),
        "#!/bin/sh\necho \"gh $*\" >> /tmp/gh-called\n\
         [ \"$1 $2 $3\" = \"auth git-credential get\" ] && printf 'username=x\\npassword=from-gh\\n'\n\
         exit 0\n",
    )
    .unwrap();
    std::fs::set_permissions(stub.join("gh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let name = format!("brood-cl-git-{}", std::process::id());
    let folder = scratch.root.join("src").join(&name);
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    std::fs::write(
        folder.join(".devcontainer/devcontainer.json"),
        format!(
            r#"{{ "image": "mcr.microsoft.com/devcontainers/base:debian", "remoteUser": "vscode",
                 "mounts": [ "source={},target=/opt/stub,type=bind,readonly" ],
                 "remoteEnv": {{ "PATH": "/opt/stub:${{containerEnv:PATH}}" }} }}"#,
            stub.display()
        ),
    )
    .unwrap();
    let up = [
        "up",
        folder.to_str().unwrap(),
        "--no-claude",
        "--no-gh",
        "--logins",
        "host:gh",
    ];
    let (status, _, stderr) = scratch.brood(&up);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    assert_eq!(scratch.brood(&["use", &name]).0, Some(0));
    let shell = |line: &str| scratch.brood(&["exec", "--", "sh", "-c", line]);
    // The host's name, read at the system level.
    let (_, stdout, stderr) = shell("git config --show-scope --get user.name");
    assert!(
        stdout.contains("system") && stdout.contains("Host Name"),
        "{stdout}{stderr}"
    );
    let (_, stdout, _) = shell("git config --get core.excludesFile");
    assert_eq!(stdout.trim(), "/brood/git/host/ignore");
    // The Workspace's own global file is writable, and wins.
    let (status, _, stderr) = shell("git config --global user.name Mine");
    assert_eq!(status, Some(0), "{stderr}");
    let (_, stdout, _) = shell("git config --get user.name");
    assert_eq!(stdout.trim(), "Mine");
    // Nothing of /brood/git can be written.
    let (status, _, _) = shell("echo x > /brood/git/host/gitconfig");
    assert_ne!(status, Some(0));
    // GitHub's credentials come from gh alone.
    let (_, stdout, stderr) = shell(
        "printf 'protocol=https\\nhost=github.com\\n\\n' | GIT_TERMINAL_PROMPT=0 git credential fill; \
         cat /tmp/gh-called; ls /tmp/host-helper 2>&1",
    );
    assert!(stdout.contains("password=from-gh"), "{stdout}{stderr}");
    assert!(stdout.contains("gh auth git-credential get"), "{stdout}");
    assert!(
        stdout.contains("No such file"),
        "the host's helper ran: {stdout}"
    );
    // The host's own file is as it was.
    assert_eq!(
        std::fs::read_to_string(home.join(".gitconfig")).unwrap(),
        gitconfig
    );
}

// Verifies: SEC-git-config-in-a-volume G-40
#[test]
#[ignore = "needs a container engine"]
fn a_git_profile_gives_its_identity_over_the_hosts_and_a_change_reaches_the_next_start() {
    let scratch = Scratch::new("git-profile");
    let home = scratch.root.join("home");
    std::fs::write(
        home.join(".gitconfig"),
        "[core]\n\teditor = host-editor\n[user]\n\tname = Host Name\n",
    )
    .unwrap();
    let profiles =
        |name: &str| format!(r#"{{"work": {{"name": "{name}", "email": "me@work.example"}}}}"#);
    let (status, _, stderr) = scratch.brood(&["settings", "git.profiles", &profiles("Work Name")]);
    assert_eq!(status, Some(0), "{stderr}");
    let name = format!("brood-cl-git-profile-{}", std::process::id());
    let folder = scratch.root.join("src").join(&name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(".devcontainer.json"),
        r#"{ "image": "mcr.microsoft.com/devcontainers/base:debian", "remoteUser": "vscode" }"#,
    )
    .unwrap();
    let up = [
        "up",
        folder.to_str().unwrap(),
        "--no-claude",
        "--no-gh",
        "--git",
        "work",
    ];
    let (status, _, stderr) = scratch.brood(&up);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    assert_eq!(scratch.brood(&["use", &name]).0, Some(0));
    let shell = |line: &str| scratch.brood(&["exec", "--", "sh", "-c", line]);
    // The git profile's identity, over the host's configuration that it includes.
    let (_, stdout, stderr) = shell("git config --get user.name; git config --get core.editor");
    assert_eq!(stdout, "Work Name\nhost-editor\n", "{stderr}");
    let (_, stdout, _) = shell("git config --get user.email; git config --get commit.gpgSign");
    assert_eq!(stdout, "me@work.example\n");
    // The volume is mounted read-only.
    let (status, _, _) = shell("echo x > /brood/git/profile/config");
    assert_ne!(status, Some(0));
    // A change of the settings reaches the running Workspace only at its next start (§12).
    let (status, _, stderr) = scratch.brood(&["settings", "git.profiles", &profiles("New Name")]);
    assert_eq!(status, Some(0), "{stderr}");
    let (_, stdout, _) = shell("git config --get user.name");
    assert_eq!(stdout.trim(), "Work Name");
    let (status, _, stderr) = scratch.brood(&["stop", &name]);
    assert_eq!(status, Some(0), "brood stop failed: {stderr}");
    let (status, _, stderr) = scratch.brood(&up);
    assert_eq!(status, Some(0), "brood up again failed: {stderr}");
    let (_, stdout, _) = shell("git config --get user.name");
    assert_eq!(stdout.trim(), "New Name");
    // A git profile the container names stays.
    let (status, _, stderr) = scratch.brood(&["settings", "git.profiles", "{}"]);
    assert_ne!(status, Some(0));
    assert!(
        stderr.contains(&format!("the container of '{name}'")),
        "{stderr}"
    );
}

// Verifies: SEC-git-config-in-a-volume
#[test]
#[ignore = "needs a container engine"]
fn a_user_of_another_uid_reads_gits_volume_which_none_writes_and_brood_rm_removes() {
    let scratch = Scratch::new("git-uid");
    let home = scratch.root.join("home");
    let gitconfig = "[user]\n\tname = Host Name\n";
    std::fs::write(home.join(".gitconfig"), gitconfig).unwrap();
    let profiles = r#"{"work": {"name": "Work Name", "email": "me@work.example"}}"#;
    let (status, _, stderr) = scratch.brood(&["settings", "git.profiles", profiles]);
    assert_eq!(status, Some(0), "{stderr}");
    let pid = std::process::id();
    // Root as the remote user, so that a command takes the UID 65534, which no host user of a
    // test has, as `setpriv` gives it, and keeps the container's environment. It runs in /, which
    // that user may read, outside any repository.
    let as_other = "cd / && setpriv --reuid=65534 --regid=65534 --clear-groups env HOME=/tmp";
    for (git, expected) in [("host", "Host Name"), ("work", "Work Name")] {
        let name = format!("brood-cl-git-uid-{git}-{pid}");
        let folder = scratch.root.join("src").join(&name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join(".devcontainer.json"),
            r#"{ "image": "mcr.microsoft.com/devcontainers/base:debian", "remoteUser": "root" }"#,
        )
        .unwrap();
        let up = [
            "up",
            folder.to_str().unwrap(),
            "--no-claude",
            "--no-gh",
            "--logins",
            "none",
            "--git",
            git,
        ];
        let (status, _, stderr) = scratch.brood(&up);
        assert_eq!(status, Some(0), "{git}: brood up failed: {stderr}");
        // The Workspace's own volume, read-only at /brood/git, labelled with its source, and no
        // bind under brood/git (§5, §9).
        let volume = format!("brood-git-{name}");
        assert_eq!(
            git_mounts_of(&folder),
            [("volume".to_string(), volume.clone(), false)],
            "{git}"
        );
        let labels = volume_labels(&volume).unwrap_or_default();
        assert!(labels.contains_key("brood.source"), "{git}: {labels:?}");
        assert!(!home.join(".config/brood/git").exists(), "{git}");
        let shell = |line: &str| scratch.brood(&["exec", &name, "--", "sh", "-c", line]);
        // Each folder 0755 and each file 0644, owned by root (§8).
        let (_, stdout, stderr) = shell(
            "stat -c '%a %u %n' /brood/git /brood/git/host /brood/git/host/system \
             /brood/git/profile/config",
        );
        assert_eq!(
            stdout,
            "755 0 /brood/git\n755 0 /brood/git/host\n644 0 /brood/git/host/system\n\
             644 0 /brood/git/profile/config\n",
            "{git}: {stderr}"
        );
        // git as a user of another UID reads the name of the choice: the host's, or the git
        // profile's over the host's (§7, §8).
        let (status, stdout, stderr) = shell(&format!("{as_other} git config --get user.name"));
        assert_eq!(status, Some(0), "{git}: {stdout}{stderr}");
        assert_eq!(stdout.trim(), expected, "{git}");
        // Neither that user nor root writes into /brood/git (§16).
        for user in [as_other, "cd / &&"] {
            let (status, _, _) = shell(&format!("{user} touch /brood/git/host/x"));
            assert_ne!(status, Some(0), "{git}: written by '{user}'");
        }
        assert_eq!(
            std::fs::read_to_string(home.join(".gitconfig")).unwrap(),
            gitconfig
        );
        // `brood rm` removes the volume after the container, without a question (§14).
        let (status, stdout, stderr) = scratch.brood(&["rm", &name, "--force"]);
        assert_eq!(status, Some(0), "{git}: brood rm failed: {stderr}");
        assert!(
            stdout.contains(&format!(
                "removed its volume of git's configuration {volume}"
            )),
            "{stdout}"
        );
        assert!(!has_volume(&volume), "{git}: {volume}");
    }
}

// Verifies: OPS-claude-data-kept-per-workspace
#[test]
#[ignore = "needs a container engine"]
fn a_write_by_rename_in_projects_lies_in_the_workspaces_folder_and_the_settings_stay_read_only() {
    let scratch = Scratch::new("claude-data");
    let name = format!("brood-cl-data-{}", std::process::id());
    let home = scratch.home();
    let folder = scratch.definition(&name, false);
    let (status, _, stderr) = scratch.brood(&["up", folder.to_str().unwrap()]);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    let (status, _, stderr) = scratch.brood(&["use", &name]);
    assert_eq!(status, Some(0), "brood use failed: {stderr}");
    // Claude Code writes a transcript by a temp file and a rename.
    let write = "mkdir -p \"$CLAUDE_CONFIG_DIR/projects/p\" && \
                 echo x > \"$CLAUDE_CONFIG_DIR/projects/p/t.tmp\" && \
                 mv \"$CLAUDE_CONFIG_DIR/projects/p/t.tmp\" \"$CLAUDE_CONFIG_DIR/projects/p/t.jsonl\"";
    let (status, _, stderr) = scratch.brood(&["exec", "--", "sh", "-c", write]);
    assert_eq!(status, Some(0), "{stderr}");
    let own = Path::new(&home).join(format!(
        ".local/share/brood/claude/{name}/projects/p/t.jsonl"
    ));
    assert!(own.exists(), "{own:?}");
    assert!(!Path::new(&home).join(".claude/projects/p").exists());
    // The user's settings and an entry brood does not know are read-only; the login's folder is
    // not.
    for entry in ["settings.json", "host-secret"] {
        let write = format!("echo x > \"$CLAUDE_CONFIG_DIR/{entry}\"");
        let (status, _, _) = scratch.brood(&["exec", "--", "sh", "-c", &write]);
        assert_ne!(status, Some(0), "{entry} was written");
    }
    let rename = "echo x > \"$CLAUDE_CONFIG_DIR/.c.tmp\" && \
                  mv \"$CLAUDE_CONFIG_DIR/.c.tmp\" \"$CLAUDE_CONFIG_DIR/.credentials.json\"";
    let (status, _, stderr) = scratch.brood(&["exec", "--", "sh", "-c", rename]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(Path::new(&home).join(".claude/.credentials.json").exists());
    // The seed of plugins is the host's, read-only.
    let seed = "test \"$CLAUDE_CODE_PLUGIN_SEED_DIR\" = /brood/claude-plugins && \
                ! touch /brood/claude-plugins/x";
    let (status, _, stderr) = scratch.brood(&["exec", "--", "sh", "-c", seed]);
    assert_eq!(status, Some(0), "{stderr}");
}

// Verifies: OPS-claude-data-kept-per-workspace
#[test]
#[ignore = "needs a container engine"]
fn a_removal_keeps_claude_codes_data_off_a_terminal_and_claude_data_lists_and_removes_it() {
    let scratch = Scratch::new("claude-data-rm");
    let pid = std::process::id();
    let home = scratch.home();
    let data = Path::new(&home).join(".local/share/brood/claude");
    let names = [
        format!("brood-cl-keep-{pid}"),
        format!("brood-cl-drop-{pid}"),
    ];
    // The second gets no login, and keeps its data in a volume of its own (§8).
    for (name, logins) in names.iter().zip(["host", "none"]) {
        let folder = scratch.definition(name, false);
        let up = ["up", folder.to_str().unwrap(), "--logins", logins];
        let (status, _, stderr) = scratch.brood(&up);
        assert_eq!(status, Some(0), "brood up failed: {stderr}");
        assert!(data.join(name).is_dir(), "{name}");
    }
    let volume = format!("brood-claude-{}", names[1]);
    assert!(has_volume(&volume), "{volume}");
    // In use, a folder is listed with its Workspace, and cannot be removed alone.
    let (status, stdout, stderr) = scratch.brood(&["claude-data", "ls"]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(stdout.contains(&names[0]), "{stdout}");
    let (status, _, stderr) = scratch.brood(&["claude-data", "rm", &names[0]]);
    assert_ne!(status, Some(0));
    assert!(stderr.contains("--claude-data remove"), "{stderr}");
    // Without a terminal and without the option, the folder stays; with `remove`, it goes after
    // the container.
    let (status, stdout, stderr) = scratch.brood(&["rm", &names[0]]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(stdout.contains("brood claude-data rm"), "{stdout}");
    assert!(data.join(&names[0]).is_dir());
    let (status, _, stderr) = scratch.brood(&["rm", &names[1], "--claude-data", "remove"]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(!data.join(&names[1]).exists());
    assert!(!data.join(format!("{}.brood-source", names[1])).exists());
    assert!(!has_volume(&volume), "{volume}");
    // The kept one is listed without a Workspace, and removed with its record.
    let (_, stdout, _) = scratch.brood(&["claude-data", "ls"]);
    let line = stdout
        .lines()
        .find(|l| l.starts_with(&names[0]))
        .unwrap_or_default();
    // The columns stand at fixed places: NAME 24, SIZE 10, WORKSPACE 24, SOURCE; a size such as
    // `0 B` holds a space.
    let column = |from: usize, to: usize| line.get(from..to.min(line.len())).unwrap_or("").trim();
    assert_eq!(column(36, 60), "-", "no Workspace: {stdout}");
    let size = column(25, 35);
    assert!(!size.is_empty() && size != "-", "a size: {stdout}");
    let source = format!("/src/{}", names[0]);
    assert!(
        column(61, line.len()).ends_with(&source),
        "its source: {stdout}"
    );
    let (status, _, stderr) = scratch.brood(&["claude-data", "rm", &names[0]]);
    assert_eq!(status, Some(0), "{stderr}");
    assert!(!data.join(&names[0]).exists());
}

// Verifies: ARC-start-removal-steps-in-core OPS-claude-data-kept-per-workspace
#[test]
#[ignore = "needs a container engine"]
fn a_removal_whose_data_cannot_be_removed_ends_non_zero_and_says_what_is_gone() {
    let scratch = Scratch::new("claude-data-locked");
    let name = format!("brood-cl-locked-{}", std::process::id());
    let data = Path::new(&scratch.home()).join(".local/share/brood/claude");
    let folder = scratch.definition(&name, false);
    let up = ["up", folder.to_str().unwrap(), "--logins", "host"];
    let (status, _, stderr) = scratch.brood(&up);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    // A folder in the data that its owner may not write cannot be emptied.
    let locked = data.join(&name).join("locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::write(locked.join("kept"), "0").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    // Where the test runs as root, the mode does not hold, and nothing fails.
    let holds = std::fs::write(locked.join("probe"), "").is_err();
    let (status, stdout, stderr) = scratch.brood(&["rm", &name, "--claude-data", "remove"]);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !holds {
        assert_eq!(status, Some(0), "{stderr}");
        return;
    }
    assert_ne!(status, Some(0), "{stdout}");
    let said = format!("the container of '{name}' is removed, its data of Claude Code not: ");
    assert!(stderr.contains(&said), "{stderr}");
    assert!(
        stdout.contains(&format!("removed workspace {name}")),
        "{stdout}"
    );
    assert!(data.join(&name).join("locked/kept").exists());
    let (status, _, stderr) = scratch.brood(&["claude-data", "rm", &name]);
    assert_eq!(status, Some(0), "{stderr}");
}

// Verifies: ARC-start-removal-steps-in-core
#[test]
#[ignore = "needs a container engine"]
fn a_paused_workspace_is_neither_stopped_nor_rebuilt_nor_removed_without_force() {
    let scratch = Scratch::new("paused-guard");
    let name = format!("brood-cl-paused-guard-{}", std::process::id());
    let folder = scratch.definition(&name, false);
    let (status, _, stderr) = scratch.brood(&["up", folder.to_str().unwrap(), "--no-gh"]);
    assert_eq!(status, Some(0), "brood up failed: {stderr}");
    let source = std::fs::canonicalize(&folder)
        .unwrap()
        .display()
        .to_string();
    let paused = |pause: bool| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let docker = Docker::connect_with_defaults().expect("engine");
                let (id, _) = workspaces(&docker)
                    .await
                    .into_iter()
                    .find(|(_, of)| *of == source)
                    .expect("the Workspace's container");
                if pause {
                    docker.pause_container(&id).await.expect("pause");
                } else {
                    docker.unpause_container(&id).await.expect("unpause");
                }
            });
    };
    paused(true);
    for (command, does) in [
        ("stop", "stops"),
        ("rebuild", "rebuilds"),
        ("rm", "removes"),
    ] {
        let (status, _, stderr) = scratch.brood(&[command, &name]);
        assert_ne!(status, Some(0), "brood {command} ended with 0: {stderr}");
        let said = format!(
            "cannot list the Sessions of '{name}': it is paused; `--force` {does} it anyway"
        );
        assert!(stderr.contains(&said), "brood {command}: {stderr}");
    }
    paused(false);
    let (status, _, stderr) = scratch.brood(&["rm", &name, "--force"]);
    assert_eq!(status, Some(0), "brood rm --force failed: {stderr}");
}
