//! Claude Code in a Workspace: whether its user has it, its install with Anthropic's own installer,
//! and the command that runs it (OPS-claude-installed-by-official-installer).

use crate::{ClientError, Connection, ProcessEvent};

/// Anthropic's installer of the native Claude Code (§2).
pub const INSTALLER: &str = "https://claude.ai/install.sh";

/// Where the installer puts `claude`, under the user's home (§5).
const LOCAL: &str = "$HOME/.local/bin/claude";

/// Whether the login shell finds `claude`, on its `PATH` or where the installer puts it.
const HAS: &str = "command -v claude >/dev/null 2>&1 || [ -x \"$HOME/.local/bin/claude\" ]";

/// The install, given the installer's URL as `$1`, after `HAS` failed. Its exit code says how it
/// ended: 10 when Claude Code was installed, 3 to 6 when it could not be, with the reason on
/// standard error (§2, §3). The installer is fetched whole, with time limits, before it runs, so
/// that a cut-off download runs nothing and the downloader's own message is kept.
const INSTALL: &str = r#"
if ! command -v bash >/dev/null 2>&1; then
  echo "the image has no bash, which Anthropic's installer needs; add bash to the image" >&2
  exit 3
fi
if command -v curl >/dev/null 2>&1; then
  script=$(curl -fsSL --connect-timeout 20 --max-time 120 "$1") || {
    echo "curl could not fetch Anthropic's installer from $1" >&2; exit 5; }
elif command -v wget >/dev/null 2>&1; then
  case "$(wget --help 2>&1)" in
    *BusyBox*)
      echo "the image's wget is BusyBox's, which checks no certificates; add curl to the image" >&2
      exit 4 ;;
  esac
  script=$(wget -qO- -T 20 "$1") || {
    echo "wget could not fetch Anthropic's installer from $1" >&2; exit 5; }
else
  echo "the image has neither curl nor wget, one of which Anthropic's installer needs; add curl to the image" >&2
  exit 4
fi
# The install writes nothing into the host's configuration, which the Workspace shares.
unset CLAUDE_CONFIG_DIR
printf '%s
' "$script" | bash -s stable >&2 || exit 5
if command -v claude >/dev/null 2>&1 || [ -x "$HOME/.local/bin/claude" ]; then exit 10; fi
echo "Anthropic's installer ended without installing claude" >&2
exit 6
"#;

/// The longest an install may take before Brood gives up on it, the download included (§3).
pub const INSTALL_LIMIT: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// How a Workspace holds Claude Code after `brood up` (§4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaudeState {
    /// The Workspace had it already.
    Present,
    /// Brood installed it now.
    Installed,
    /// It could not be installed, for the reason given.
    Unavailable(String),
}

impl ClaudeState {
    /// The name of the state, for the API and the CLI.
    pub fn key(&self) -> &'static str {
        match self {
            Self::Present => "present",
            Self::Installed => "installed",
            Self::Unavailable(_) => "unavailable",
        }
    }
}

/// The script and arguments that install Claude Code from `installer` where the Workspace lacks
/// it, also for a test that runs them without a Brood Server.
pub fn install_command(installer: &str) -> Vec<String> {
    let script = format!("if {HAS}; then exit 0; fi\n{INSTALL}");
    vec![
        "sh".into(),
        "-c".into(),
        script,
        "brood-install-claude".into(),
        installer.into(),
    ]
}

/// The state an install's exit code and standard error say (§4).
pub fn state_of(code: i32, stderr: &str) -> ClaudeState {
    match code {
        0 => ClaudeState::Present,
        10 => ClaudeState::Installed,
        5 => ClaudeState::Unavailable(format!(
            "Anthropic's installer failed: {}",
            last_line(stderr)
        )),
        _ => ClaudeState::Unavailable(last_line(stderr)),
    }
}

fn last_line(text: &str) -> String {
    text.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("the install ended without a reason")
        .trim()
        .to_string()
}

/// The command that runs Claude Code with `args` through the login shell: `claude` from its
/// `PATH`, otherwise where the installer puts it (§5). A Workspace without either ends with 127.
pub fn command(args: &[String]) -> Vec<String> {
    let script =
        format!("command -v claude >/dev/null 2>&1 && exec claude \"$@\"; exec \"{LOCAL}\" \"$@\"");
    let mut argv = vec!["sh".to_string(), "-c".into(), script, "claude".into()];
    argv.extend(args.iter().cloned());
    argv
}

impl Connection {
    /// Whether the Workspace's user has Claude Code, as its login shell finds it.
    pub async fn has_claude(&mut self) -> Result<bool, ClientError> {
        let argv = ["sh", "-c", HAS].map(String::from).to_vec();
        Ok(self.wait(&argv).await?.0 == 0)
    }

    /// Installs Claude Code with the installer at `installer`, as the Workspace's user, where it
    /// lacks it (§1, §2). It never fails: a Brood Server that cannot run the install, or an install
    /// past `INSTALL_LIMIT`, is `Unavailable` with its reason (§3). A dropped install is hung up.
    pub async fn install_claude(&mut self, installer: &str) -> ClaudeState {
        let argv = install_command(installer);
        match tokio::time::timeout(INSTALL_LIMIT, self.wait(&argv)).await {
            Ok(Ok((code, stderr))) => state_of(code, &stderr),
            Ok(Err(e)) => ClaudeState::Unavailable(format!("the install could not run: {e}")),
            Err(_) => ClaudeState::Unavailable(format!(
                "the install took longer than {} minutes",
                INSTALL_LIMIT.as_secs() / 60
            )),
        }
    }

    /// How the Workspace holds Claude Code after `brood up`: `Present`, or what an install made of
    /// it. Like `install_claude`, it never fails (§3).
    pub async fn ensure_claude(
        &mut self,
        installer: &str,
        installing: impl FnOnce(),
    ) -> ClaudeState {
        match self.has_claude().await {
            Ok(true) => ClaudeState::Present,
            Ok(false) => {
                installing();
                self.install_claude(installer).await
            }
            Err(e) => ClaudeState::Unavailable(format!("the Workspace could not be asked: {e}")),
        }
    }

    /// Runs `argv` through the login shell without input, and returns its exit code and standard
    /// error.
    async fn wait(&mut self, argv: &[String]) -> Result<(i32, String), ClientError> {
        let mut process = self.run_in_login_shell(argv, &[], "").await?;
        process.control().close_stdin().await?;
        let mut stderr = Vec::new();
        loop {
            match process.next().await? {
                Some(ProcessEvent::Stdout(_)) => {}
                Some(ProcessEvent::Stderr(data)) => stderr.extend(data),
                Some(ProcessEvent::Exit(status)) => {
                    let code = if status.signal != 0 {
                        128 + status.signal
                    } else {
                        status.code
                    };
                    return Ok((code, String::from_utf8_lossy(&stderr).into_owned()));
                }
                // A bound process is no Session, which another client could take over.
                Some(ProcessEvent::TakenOver) | None => return Err(ClientError::Closed),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: OPS-claude-installed-by-official-installer
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    /// A folder of the test's own: a home, a bin of chosen tools, and a fake installer.
    struct Box_ {
        root: PathBuf,
    }

    impl Box_ {
        fn new(case: &str, tools: &[&str]) -> Self {
            let root =
                std::env::temp_dir().join(format!("brood-claude-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("bin")).unwrap();
            std::fs::create_dir_all(root.join("home")).unwrap();
            for tool in tools {
                let path = which(tool);
                std::os::unix::fs::symlink(path, root.join("bin").join(tool)).unwrap();
            }
            Self { root }
        }

        /// A downloader named `name` that prints the file of its last argument, a `file://` URL.
        fn downloader(&self, name: &str) {
            let script = "#!/bin/sh\nfor a; do u=\"$a\"; done\ncat \"${u#file://}\"\n";
            write_exec(&self.root.join("bin").join(name), script);
        }

        /// An installer that puts a claude where Anthropic's does, or one that fails.
        fn installer(&self, works: bool) -> String {
            let body = if works {
                "mkdir -p \"$HOME/.local/bin\"\nprintf '#!/bin/sh\\necho claude\\n' > \"$HOME/.local/bin/claude\"\nchmod +x \"$HOME/.local/bin/claude\"\n"
            } else {
                "echo 'unsupported platform' >&2\nexit 1\n"
            };
            let path = self.root.join("install.sh");
            std::fs::write(&path, format!("[ \"$1\" = stable ] || exit 9\n{body}")).unwrap();
            format!("file://{}", path.display())
        }

        fn run(&self, installer: &str) -> ClaudeState {
            let argv = install_command(installer);
            let output = std::process::Command::new(which("sh"))
                .args(&argv[1..])
                .env_clear()
                .env("PATH", self.root.join("bin"))
                .env("HOME", self.root.join("home"))
                .output()
                .unwrap();
            state_of(
                output.status.code().unwrap_or(-1),
                &String::from_utf8_lossy(&output.stderr),
            )
        }
    }

    impl Drop for Box_ {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn which(tool: &str) -> PathBuf {
        for dir in ["/usr/bin", "/bin", "/usr/local/bin"] {
            let path = Path::new(dir).join(tool);
            if path.exists() {
                return path;
            }
        }
        panic!("the test needs {tool}");
    }

    fn write_exec(path: &Path, text: &str) {
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    const TOOLS: &[&str] = &["bash", "cat", "mkdir", "chmod", "printf"];

    #[test]
    fn a_workspace_without_claude_gets_it_from_the_installer_with_curl_or_wget() {
        for downloader in ["curl", "wget"] {
            let b = Box_::new(downloader, TOOLS);
            b.downloader(downloader);
            assert_eq!(
                b.run(&b.installer(true)),
                ClaudeState::Installed,
                "{downloader}"
            );
            assert!(b.root.join("home/.local/bin/claude").exists());
            // A second start finds it, and installs nothing.
            assert_eq!(
                b.run(&b.installer(true)),
                ClaudeState::Present,
                "{downloader}"
            );
        }
    }

    #[test]
    fn a_workspace_that_cannot_install_names_the_reason() {
        let b = Box_::new("nodownloader", TOOLS);
        match b.run(&b.installer(true)) {
            ClaudeState::Unavailable(reason) => {
                assert!(reason.contains("neither curl nor wget"), "{reason}")
            }
            other => panic!("{other:?}"),
        }
        let b = Box_::new("nobash", &["cat", "mkdir", "chmod"]);
        b.downloader("curl");
        match b.run(&b.installer(true)) {
            ClaudeState::Unavailable(reason) => assert!(reason.contains("no bash"), "{reason}"),
            other => panic!("{other:?}"),
        }
        let b = Box_::new("busybox", TOOLS);
        write_exec(
            &b.root.join("bin/wget"),
            "#!/bin/sh\n[ \"$1\" = --help ] && echo 'BusyBox v1.36 multi-call binary.'\nexit 0\n",
        );
        match b.run(&b.installer(true)) {
            ClaudeState::Unavailable(reason) => assert!(reason.contains("BusyBox"), "{reason}"),
            other => panic!("{other:?}"),
        }
        let b = Box_::new("unreachable", TOOLS);
        write_exec(
            &b.root.join("bin/curl"),
            "#!/bin/sh\necho 'curl: (6) Could not resolve host' >&2\nexit 6\n",
        );
        match b.run(&b.installer(true)) {
            ClaudeState::Unavailable(reason) => {
                assert!(reason.contains("curl could not fetch"), "{reason}");
            }
            other => panic!("{other:?}"),
        }
        let b = Box_::new("fails", TOOLS);
        b.downloader("curl");
        match b.run(&b.installer(false)) {
            ClaudeState::Unavailable(reason) => assert!(
                reason.contains("installed claude") || reason.contains("unsupported"),
                "{reason}"
            ),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_command_runs_claude_from_the_path_or_where_the_installer_puts_it() {
        let argv = command(&["-p".to_string(), "hi".to_string()]);
        assert_eq!(&argv[..2], ["sh", "-c"]);
        assert_eq!(&argv[3..], ["claude", "-p", "hi"]);
        let b = Box_::new("command", &["cat"]);
        let home = b.root.join("home");
        std::fs::create_dir_all(home.join(".local/bin")).unwrap();
        write_exec(
            &home.join(".local/bin/claude"),
            "#!/bin/sh\necho \"local[$*]\"\n",
        );
        let output = std::process::Command::new(which("sh"))
            .args(&argv[1..])
            .env_clear()
            .env("PATH", b.root.join("bin"))
            .env("HOME", &home)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "local[-p hi]\n");
    }
}
