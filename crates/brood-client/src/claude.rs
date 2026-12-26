//! Claude Code in a Workspace: whether its user has it, its install from the host's copy or with
//! Anthropic's own installer, and the command that runs it (OPS-programs-installed-from-host-copies).

use crate::{ClientError, Connection, ProcessEvent};

/// Anthropic's installer of the native Claude Code, where the host has no copy (§9).
pub const INSTALLER: &str = "https://claude.ai/install.sh";

/// Where the install puts `claude`, under the user's home (§15).
const LOCAL: &str = "$HOME/.local/bin/claude";

/// Whether the login shell finds `claude`, on its `PATH` or where the installer puts it.
const HAS: &str = "command -v claude >/dev/null 2>&1 || [ -x \"$HOME/.local/bin/claude\" ]";

/// The install, given the installer's URL as `$1`, after `HAS` failed. Its exit code says how it
/// ended: 10 when Claude Code was installed, 3 to 6 when it could not be, with the reason on
/// standard error (§9, §10). The installer is fetched whole, with time limits, before it runs, so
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

/// Names the platform of the container as Anthropic's releases do, by the same signs of musl as its
/// installer reads (§7). A login shell may print before it, so the line carries a mark.
const PLATFORM: &str = r#"
case "$(uname -m)" in
  x86_64|amd64) arch=x64 ;;
  aarch64|arm64) arch=arm64 ;;
  *) echo "Anthropic releases no Claude Code for $(uname -m)" >&2; exit 3 ;;
esac
if [ -f /lib/libc.musl-x86_64.so.1 ] || [ -f /lib/libc.musl-aarch64.so.1 ] \
  || ldd /bin/ls 2>&1 | grep -q musl; then arch="$arch-musl"; fi
echo "brood-says=linux-$arch"
"#;

/// Makes a folder of the user's own for the host's copy, outside `/tmp`, which an image may mount
/// without `exec`. One older than an hour is of a start cut off while the copy was still on its way.
const FOLDER: &str = r#"
find "$HOME/.cache" -maxdepth 1 -name 'brood-claude.*' -mmin +60 -exec rm -rf {} + 2>/dev/null
mkdir -p "$HOME/.cache" && folder=$(mktemp -d "$HOME/.cache/brood-claude.XXXXXX") || exit 3
echo "brood-says=$folder"
"#;

/// Installs the copy `$1/claude` of version `$2`, and removes it and its folder (§7). Its own
/// install asks Anthropic for the version, so where that fails, the binary goes where it would
/// have put it (§8). A binary that does not run in the image is put nowhere.
const INSTALL_COPY: &str = r#"
copy="$1/claude"
trap 'rm -f "$copy"; rmdir "$1" 2>/dev/null' EXIT
# dash runs the EXIT trap at no signal, and a dropped install is hung up.
child=""
trap 'kill "$child" 2>/dev/null; exit 9' HUP TERM INT
# Without a version, the copy did not arrive whole, and only its removal is left to do.
[ -n "$2" ] || exit 8
# The install writes nothing into the host's configuration, which the Workspace shares.
unset CLAUDE_CONFIG_DIR
if ! "$copy" --version >/dev/null 2>&1 </dev/null; then
  echo "the host's copy of Claude Code does not run in this image" >&2
  exit 7
fi
limit=""
if command -v timeout >/dev/null 2>&1; then limit="timeout 120"; fi
# Behind the shell, so that a signal ends the wait at once: timeout is no part of its group.
$limit "$copy" install stable >&2 </dev/null &
child=$!
if wait "$child" && [ -x "$HOME/.local/bin/claude" ]; then exit 0; fi
child=""
versions="$HOME/.local/share/claude/versions"
mkdir -p "$versions" "$HOME/.local/bin" && mv -f "$copy" "$versions/$2" \
  && ln -sf "$versions/$2" "$HOME/.local/bin/claude"
"#;

/// Prints the first line that the `claude` the login shell finds prints for `--version`, marked
/// for Brood (OPS-programs-current-from-host-copies §2). One that fails says why on its last line.
const VERSION: &str = r#"
claude=$(command -v claude 2>/dev/null) || claude="$HOME/.local/bin/claude"
said=$("$claude" --version </dev/null 2>&1) || {
  echo "claude --version failed: $(printf '%s\n' "$said" | tail -n 1)" >&2; exit 3; }
echo "brood-says=$(printf '%s\n' "$said" | head -n 1)"
"#;

/// The version that the first line of `claude --version` names, such as `2.1.352` of
/// `2.1.352 (Claude Code)`: two or more numbers joined by dots, else none.
pub fn version_in(said: &str) -> Option<String> {
    let word = said.split_whitespace().next()?;
    let parts: Vec<&str> = word.split('.').collect();
    let numbers = parts
        .iter()
        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    (parts.len() >= 2 && numbers).then(|| word.to_string())
}

/// Whether the version `had` is older than `copy`, compared part by part as numbers, a missing
/// part as 0; `None` where either names no version (OPS-programs-current-from-host-copies §2).
pub fn is_older(had: &str, copy: &str) -> Option<bool> {
    let parts = |version: &str| -> Option<Vec<u64>> {
        version_in(version)?
            .split('.')
            .map(|p| p.parse().ok())
            .collect()
    };
    let (mut had, mut copy) = (parts(had)?, parts(copy)?);
    let len = had.len().max(copy.len());
    had.resize(len, 0);
    copy.resize(len, 0);
    Some(had < copy)
}

/// The longest an install may take before Brood gives up on it, the download included (§10).
pub const INSTALL_LIMIT: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// The longest a question to the login shell may take.
const ASK_LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// How a Workspace holds Claude Code after `brood up` (§11).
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

/// The command that installs the host's copy of `version` from `folder` in the Workspace.
fn copy_command(folder: &str, version: &str) -> Vec<String> {
    [
        "sh",
        "-c",
        INSTALL_COPY,
        "brood-install-claude",
        folder,
        version,
    ]
    .map(String::from)
    .to_vec()
}

fn unheard(e: ClientError) -> String {
    format!("the Workspace could not be asked: {e}")
}

/// The state an install's exit code and standard error say (§11).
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
/// `PATH`, otherwise where the install puts it (§15). A Workspace without either ends with 127.
pub fn command(args: &[String]) -> Vec<String> {
    let script =
        format!("command -v claude >/dev/null 2>&1 && exec claude \"$@\"; exec \"{LOCAL}\" \"$@\"");
    let mut argv = vec!["sh".to_string(), "-c".into(), script, "claude".into()];
    argv.extend(args.iter().cloned());
    argv
}

impl Connection {
    /// Whether the Workspace's user has Claude Code, as its login shell finds it.
    pub async fn has_claude(&mut self) -> Result<bool, String> {
        Ok(self.ask(HAS).await?.0 == 0)
    }

    /// Whether the login shell of the Workspace's user finds `program`, a plain name.
    pub async fn has_program(&mut self, program: &str) -> Result<bool, String> {
        let script = format!("command -v {program} >/dev/null 2>&1");
        Ok(self.ask(&script).await?.0 == 0)
    }

    /// Installs Claude Code with the installer at `installer`, as the Workspace's user, where it
    /// lacks it (§9). It never fails: a Brood Server that cannot run the install, or an install
    /// past `INSTALL_LIMIT`, is `Unavailable` with its reason (§10). A dropped install is hung up.
    pub async fn install_claude(&mut self, installer: &str) -> ClaudeState {
        let argv = install_command(installer);
        match tokio::time::timeout(INSTALL_LIMIT, self.wait(&argv)).await {
            Ok(Ok((code, _, stderr))) => state_of(code, &stderr),
            Ok(Err(e)) => ClaudeState::Unavailable(format!("the install could not run: {e}")),
            Err(_) => ClaudeState::Unavailable(format!(
                "the install took longer than {} minutes",
                INSTALL_LIMIT.as_secs() / 60
            )),
        }
    }

    /// The version of the Claude Code the login shell finds, or why it cannot be read
    /// (OPS-programs-current-from-host-copies §2).
    pub async fn claude_version(&mut self) -> Result<String, String> {
        let said = self.answer(VERSION).await?;
        version_in(&said)
            .ok_or_else(|| format!("`claude --version` printed '{said}', which names no version"))
    }

    /// The platform of the Workspace, as Anthropic's releases name it, or why there is none.
    pub async fn claude_platform(&mut self) -> Result<String, String> {
        self.answer(PLATFORM).await
    }

    /// Installs Claude Code from `copy`, the host's binary of `version`, as the Workspace's user
    /// (§7, §8). The error says why it could not.
    pub async fn install_claude_copy(
        &mut self,
        copy: std::fs::File,
        version: &str,
    ) -> Result<(), String> {
        let install = async {
            let size = copy
                .metadata()
                .map_err(|e| format!("the host's copy cannot be read: {e}"))?
                .len();
            let folder = self.answer(FOLDER).await?;
            let written = self
                .write_file_from(&format!("{folder}/claude"), copy, 0o700)
                .await;
            let whole = matches!(written, Ok(n) if n == size);
            let argv = copy_command(&folder, if whole { version } else { "" });
            let (code, _, stderr) = self.wait(&argv).await.map_err(unheard)?;
            match written {
                Err(e) => Err(format!(
                    "the host's copy did not reach the Workspace: {}",
                    unheard(e)
                )),
                Ok(_) if !whole => Err("the host's copy reached the Workspace in part".into()),
                Ok(_) if code == 0 => Ok(()),
                Ok(_) => Err(last_line(&stderr)),
            }
        };
        tokio::time::timeout(INSTALL_LIMIT, install)
            .await
            .unwrap_or_else(|_| {
                Err(format!(
                    "the install took longer than {} minutes",
                    INSTALL_LIMIT.as_secs() / 60
                ))
            })
    }

    /// `wait` for `script`, which only answers a question, with a time limit: the login shell runs
    /// what the image's profile holds (§10).
    async fn ask(&mut self, script: &str) -> Result<(i32, String, String), String> {
        let argv = ["sh", "-c", script].map(String::from);
        match tokio::time::timeout(ASK_LIMIT, self.wait(&argv)).await {
            Ok(answer) => answer.map_err(unheard),
            Err(_) => Err(format!(
                "the Workspace's login shell did not answer within {} seconds",
                ASK_LIMIT.as_secs()
            )),
        }
    }

    /// What `script` says on the line it marks for Brood, or why it failed.
    async fn answer(&mut self, script: &str) -> Result<String, String> {
        let (code, stdout, stderr) = self.ask(script).await?;
        match stdout.lines().find_map(|l| l.strip_prefix("brood-says=")) {
            Some(said) if code == 0 => Ok(said.trim().to_string()),
            _ => Err(last_line(&stderr)),
        }
    }

    /// Runs `argv` through the login shell without input, and returns its exit code, its standard
    /// output, and its standard error.
    async fn wait(&mut self, argv: &[String]) -> Result<(i32, String, String), ClientError> {
        let (code, stdout, stderr) = self.capture(argv, "", true).await?;
        Ok((code, String::from_utf8_lossy(&stdout).into_owned(), stderr))
    }

    /// Runs `argv` in `cwd` without input, through the login shell where `login_shell` asks for it,
    /// and returns its exit code, its standard output, and its standard error. A dropped call hangs
    /// the command up.
    pub async fn capture(
        &mut self,
        argv: &[String],
        cwd: &str,
        login_shell: bool,
    ) -> Result<(i32, Vec<u8>, String), ClientError> {
        let mut process = if login_shell {
            self.run_in_login_shell(argv, &[], cwd).await?
        } else {
            self.run(argv, &[], cwd).await?
        };
        process.control().close_stdin().await?;
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        loop {
            match process.next().await? {
                Some(ProcessEvent::Stdout(data)) => stdout.extend(data),
                Some(ProcessEvent::Stderr(data)) => stderr.extend(data),
                Some(ProcessEvent::Exit(status)) => {
                    let code = if status.signal != 0 {
                        128 + status.signal
                    } else {
                        status.code
                    };
                    let stderr = String::from_utf8_lossy(&stderr).into_owned();
                    return Ok((code, stdout, stderr));
                }
                // A bound process is no Session, which another client could take over.
                Some(ProcessEvent::TakenOver) | None => return Err(ClientError::Closed),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: OPS-programs-installed-from-host-copies
    use super::*;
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

    /// Writes an executable through a child of its own: a child another test forks meanwhile would
    /// hold this process's open file, and no file open for writing can be run.
    fn write_exec(path: &Path, text: &str) {
        let script = "printf '%s' \"$2\" > \"$1\" && chmod 755 \"$1\"";
        let status = std::process::Command::new(which("sh"))
            .args(["-c", script, "write"])
            .arg(path)
            .arg(text)
            .status();
        assert!(status.unwrap().success());
    }

    const TOOLS: &[&str] = &["bash", "cat", "mkdir", "chmod", "printf"];

    /// Verifies: OPS-programs-current-from-host-copies
    #[test]
    fn the_version_claude_prints_is_read_and_compared_part_by_part() {
        assert_eq!(
            version_in("2.1.352 (Claude Code)").as_deref(),
            Some("2.1.352")
        );
        assert_eq!(version_in("1.0.0\n").as_deref(), Some("1.0.0"));
        for said in [
            "",
            "stub[--version]",
            "Claude Code",
            "2",
            "2.x.1",
            "v2.1.0",
            "2..1",
        ] {
            assert_eq!(version_in(said), None, "{said}");
        }
        for (had, copy, older) in [
            ("2.1.9", "2.1.10", Some(true)),
            ("2.1.352", "2.1.352", Some(false)),
            ("2.2.0", "2.1.999", Some(false)),
            ("1.9", "1.9.1", Some(true)),
            ("1.9.0", "1.9", Some(false)),
            ("2.1.0", "latest", None),
        ] {
            assert_eq!(is_older(had, copy), older, "{had} {copy}");
        }
    }

    /// Verifies: OPS-programs-current-from-host-copies
    #[test]
    fn the_version_is_asked_of_the_claude_the_login_shell_finds() {
        let b = Box_::new("version", &["head", "tail"]);
        let claude = "#!/bin/sh\n[ \"$1\" = --version ] && echo '2.0.1 (Claude Code)'\n";
        write_exec(&b.root.join("bin/claude"), claude);
        let output = std::process::Command::new(which("sh"))
            .args(["-c", VERSION])
            .env_clear()
            .env("PATH", b.root.join("bin"))
            .env("HOME", b.root.join("home"))
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("brood-says=2.0.1 (Claude Code)"),
            "{stdout}"
        );
    }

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

    /// What the install of a copy whose `install` runs `body` leaves: its exit code, its standard
    /// error, and what is in the folder of the copy.
    fn install_copy(b: &Box_, version: &str, body: &str) -> (i32, String, bool) {
        let folder = b.root.join("home/.cache/brood-claude.x");
        std::fs::create_dir_all(&folder).unwrap();
        let copy = format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo {version}; exit; fi\n{body}\n"
        );
        write_exec(&folder.join("claude"), &copy);
        let argv = copy_command(folder.to_str().unwrap(), version);
        let output = std::process::Command::new(which("sh"))
            .args(&argv[1..])
            .env_clear()
            .env("PATH", b.root.join("bin"))
            .env("HOME", b.root.join("home"))
            .env("CLAUDE_CONFIG_DIR", "/shared")
            .output()
            .unwrap();
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            folder.exists(),
        )
    }

    const COPY_TOOLS: &[&str] = &["rm", "rmdir", "mkdir", "mv", "ln", "cp"];

    #[test]
    fn a_copy_installs_itself_and_goes_where_its_install_fails() {
        // Its own install works, without the shared configuration.
        let b = Box_::new("copy", COPY_TOOLS);
        let body = "[ \"$*\" = 'install stable' ] && [ -z \"$CLAUDE_CONFIG_DIR\" ] || exit 9\n\
                    mkdir -p \"$HOME/.local/bin\" && cp \"$0\" \"$HOME/.local/bin/claude\"";
        let (code, stderr, left) = install_copy(&b, "2.1.345", body);
        assert_eq!((code, left), (0, false), "{stderr}");
        assert!(b.root.join("home/.local/bin/claude").exists());
        assert!(!b.root.join("home/.local/share").exists());

        // Without network it fails, and the binary lies where it would have put it.
        let b = Box_::new("copyoffline", COPY_TOOLS);
        let (code, stderr, left) = install_copy(&b, "2.1.345", "echo no host >&2; exit 1");
        assert_eq!((code, left), (0, false), "{stderr}");
        assert_eq!(
            std::fs::read_link(b.root.join("home/.local/bin/claude")).unwrap(),
            b.root.join("home/.local/share/claude/versions/2.1.345")
        );

        // One that did not arrive whole is removed, and not run.
        let b = Box_::new("copypart", COPY_TOOLS);
        let argv = copy_command(b.root.join("home").to_str().unwrap(), "");
        write_exec(&b.root.join("home/claude"), "#!/bin/sh\necho ran >&2\n");
        let output = std::process::Command::new(which("sh"))
            .args(&argv[1..])
            .env_clear()
            .env("PATH", b.root.join("bin"))
            .env("HOME", b.root.join("home"))
            .output()
            .unwrap();
        assert_eq!((output.status.code(), output.stderr), (Some(8), vec![]));
        assert!(!b.root.join("home").exists());

        // A binary the image cannot run is put nowhere, and named.
        let b = Box_::new("copybroken", COPY_TOOLS);
        let (code, stderr, left) = install_copy(&b, "\nexit 1", "exit 0");
        assert_eq!((code, left), (7, false), "{stderr}");
        assert!(stderr.contains("does not run in this image"), "{stderr}");
        assert!(!b.root.join("home/.local").exists());
    }

    #[test]
    fn a_copy_whose_install_is_hung_up_is_removed_at_once() {
        let mut tools = COPY_TOOLS.to_vec();
        tools.extend(["sleep", "timeout"]);
        let b = Box_::new("copyhup", &tools);
        let folder = b.root.join("home/copy");
        std::fs::create_dir_all(&folder).unwrap();
        let started = b.root.join("started");
        let body = format!(
            "#!/bin/sh\n[ \"$1\" = install ] || exit 0\n: > {}\nexec sleep 30\n",
            started.display()
        );
        write_exec(&folder.join("claude"), &body);
        let argv = copy_command(folder.to_str().unwrap(), "2.1.345");
        let mut shell = std::process::Command::new(which("sh"))
            .args(&argv[1..])
            .env_clear()
            .env("PATH", b.root.join("bin"))
            .env("HOME", b.root.join("home"))
            .spawn()
            .unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !started.exists() {
            assert!(std::time::Instant::now() < until, "the install never began");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let hung_up = std::time::Instant::now();
        let sent = std::process::Command::new("kill")
            .args(["-HUP", &shell.id().to_string()])
            .status();
        assert!(sent.unwrap().success());
        assert_eq!(shell.wait().unwrap().code(), Some(9));
        assert!(hung_up.elapsed() < std::time::Duration::from_secs(20));
        assert!(!folder.exists());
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
