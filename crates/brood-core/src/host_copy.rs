//! The one copy of Claude Code's `stable` release, and of the latest release of `gh`, this host
//! keeps for its Workspaces: loaded by the host's `curl`, checked against the SHA-256 its release
//! names, and never in a container's reach (OPS-programs-installed-from-host-copies).

use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A program Brood brings into a Workspace from a copy on this host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    /// Claude Code, whose binary is kept as it is.
    Claude,
    /// `gh`, whose archive is kept as it is released, since its SHA-256 is the archive's.
    Gh,
}

impl Program {
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Gh => "gh",
        }
    }

    /// The release folder: the version of each channel, and each version's manifest and binaries;
    /// for `gh`, the releases of its repository.
    fn releases(self) -> &'static str {
        match self {
            Self::Claude => "https://downloads.claude.ai/claude-code-releases",
            Self::Gh => "https://github.com/cli/cli/releases",
        }
    }

    /// The platforms Brood's Workspaces run on, as the releases name them.
    fn platforms(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &[
                "linux-x64",
                "linux-x64-musl",
                "linux-arm64",
                "linux-arm64-musl",
            ],
            Self::Gh => &["linux_amd64", "linux_arm64"],
        }
    }

    /// The Feature that installs it, without its tag, which Brood leaves out where it brings the
    /// program itself (OPS-programs-installed-from-host-copies §12).
    pub fn feature(self) -> &'static str {
        match self {
            Self::Claude => "ghcr.io/anthropics/devcontainer-features/claude-code",
            Self::Gh => "ghcr.io/devcontainers/features/github-cli",
        }
    }

    fn folder(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Gh => "gh",
        }
    }
}

/// How long a small file, and a binary, may take to load.
const SMALL_LIMIT: Duration = Duration::from_secs(30);
const BINARY_LIMIT: Duration = Duration::from_secs(15 * 60);

/// How long one `brood` waits for another that loads, as long as a load may take.
const LOCK_LIMIT: Duration = BINARY_LIMIT;

/// Where the copy comes from, and where it is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copies {
    program: Program,
    /// The command that loads, without its arguments: `curl`; empty where the host has none.
    curl: Vec<OsString>,
    folder: PathBuf,
}

/// A copy ready to be handed to a Workspace, its SHA-256 just compared.
#[derive(Debug)]
pub struct Copy {
    /// Open since before the comparison, so that a newer version that replaces it changes nothing.
    pub file: File,
    pub version: String,
    /// Why the check for a newer version failed, where it did (§8).
    pub unchecked: Option<String>,
}

impl Copies {
    /// The host's: `brood/claude` or `brood/gh` under `$XDG_CACHE_HOME`, else under `~/.cache`
    /// (§5), and the first `curl` of `env`'s `PATH` that lies outside the home, none where `HOME`
    /// is unset or no absolute path: a Workspace that writes a folder of the home could plant one
    /// there (SEC-home-reached-by-named-folders §7).
    pub fn of_host(program: Program, env: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let folder = folder(program, env).ok_or_else(|| {
            format!(
                "the host names no cache folder: {}",
                crate::xdg::missing("XDG_CACHE_HOME")
            )
        })?;
        // A relative `HOME` counts as unset, as for every folder found from it
        // (SEC-host-paths-as-kernel-resolves §2, §7).
        let home = crate::xdg::home(env).map(|h| crate::paths::as_the_kernel(&h));
        let path = env("PATH").unwrap_or_default();
        // The file compares as the kernel resolves it, its own link included, since the host runs
        // it (SEC-host-paths-as-kernel-resolves §7).
        let outside = |curl: &Path| {
            home.as_ref()
                .is_some_and(|home| !crate::paths::as_the_kernel(curl).starts_with(home))
        };
        let curl = std::env::split_paths(&path)
            .map(|dir| dir.join("curl"))
            .find(|curl| curl.is_absolute() && curl.is_file() && outside(curl));
        Ok(Self {
            program,
            curl: curl.map(Into::into).into_iter().collect(),
            folder,
        })
    }

    /// The copy for `platform`, as the release names it. It is the version that is `stable`, or
    /// the latest, now, loaded where the host lacks it, which `loading` tells (§3, §4). Where that
    /// version cannot be read, it is the one the host has (§8). The error says why there is none.
    pub async fn get(&self, platform: &str, loading: impl FnOnce()) -> Result<Copy, String> {
        // The Workspace named it, so nothing else may become a path of the host (§6).
        if !self.program.platforms().contains(&platform) {
            return Err(format!(
                "the Workspace names the platform '{}', for which {} has no release",
                platform.escape_debug(),
                self.program.name()
            ));
        }
        let kept = self.folder.join(platform);
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&kept)
            .map_err(|e| format!("the host cannot keep a copy in {}: {e}", kept.display()))?;
        let _lock = self.lock().await?;
        let beside =
            |version: &str| std::fs::read_to_string(sum_file(&kept, version)).unwrap_or_default();
        let version = match self.latest().await {
            Ok(version) => version,
            Err(why) => {
                for version in versions(&kept) {
                    if let Some(file) = checked(&kept, &version, &beside(&version)).await {
                        return Ok(Copy {
                            file,
                            version,
                            unchecked: Some(why),
                        });
                    }
                }
                return Err(why);
            }
        };
        // The release's sum decides, not the one on the disk, which is read only without it.
        let sum = self.sum(&version, platform).await;
        let known = sum.clone().unwrap_or_else(|_| beside(&version));
        if let Some(file) = checked(&kept, &version, &known).await {
            return Ok(Copy {
                file,
                version,
                unchecked: None,
            });
        }
        let sum = sum?;
        loading();
        let part = kept.join("loading");
        // What a load cut off left there is not written through.
        let _ = std::fs::remove_file(&part);
        let loaded = self
            .curl(
                &self.file(&version, platform),
                BINARY_LIMIT,
                &["--output".into(), part.clone().into()],
            )
            .await;
        let done = match loaded {
            Ok(_) if sha256(&part).await.as_deref() == Some(sum.as_str()) => {
                // The sum comes first: a binary beside none counts as no copy.
                std::fs::write(sum_file(&kept, &version), &sum)
                    .and_then(|()| std::fs::rename(&part, kept.join(&version)))
                    .map_err(|e| format!("the host cannot keep the copy: {e}"))
            }
            Ok(_) => Err(format!(
                "the file loaded for {} {version} has not the SHA-256 its release names",
                self.program.name()
            )),
            Err(why) => Err(why),
        };
        if let Err(why) = done {
            let _ = std::fs::remove_file(&part);
            return Err(why);
        }
        for old in versions(&kept).into_iter().filter(|v| *v != version) {
            let _ = std::fs::remove_file(sum_file(&kept, &old));
            let _ = std::fs::remove_file(kept.join(&old));
        }
        let file = checked(&kept, &version, &sum)
            .await
            .ok_or("the copy just loaded cannot be read")?;
        Ok(Copy {
            file,
            version,
            unchecked: None,
        })
    }

    /// The version of the latest release, which becomes a file's name.
    async fn latest(&self) -> Result<String, String> {
        let text = match self.program {
            Program::Claude => self.read("stable").await?,
            Program::Gh => {
                // The address of the latest release leads to the one of its tag.
                let asked = ["--head", "--output", "/dev/null", "--write-out"];
                let args: Vec<OsString> = asked.iter().map(OsString::from).collect();
                let args = [args, vec!["%{url_effective}".into()]].concat();
                let url = self.curl("latest", SMALL_LIMIT, &args).await?;
                let tag = format!("{}/tag/v", self.program.releases());
                url.trim().strip_prefix(&tag).unwrap_or("").to_string()
            }
        };
        version_of(&text).ok_or_else(|| match self.program {
            Program::Claude => "Anthropic's release folder names no version for stable".into(),
            Program::Gh => "GitHub names no latest version of gh".into(),
        })
    }

    /// The SHA-256 that the release of `version` names for `platform`.
    async fn sum(&self, version: &str, platform: &str) -> Result<String, String> {
        match self.program {
            Program::Claude => {
                let manifest = self.read(&format!("{version}/manifest.json")).await?;
                sum_of(&manifest, platform)
            }
            Program::Gh => {
                let file = format!("gh_{version}_{platform}.tar.gz");
                let list = format!("download/v{version}/gh_{version}_checksums.txt");
                let list = self.read(&list).await?;
                list.lines()
                    .filter_map(|line| line.split_once("  "))
                    .find(|(_, name)| *name == file)
                    .and_then(|(sum, _)| sha256_text(sum))
                    .ok_or_else(|| {
                        format!("the release {version} of gh names no SHA-256 for {file}")
                    })
            }
        }
    }

    /// Where the file of `version` for `platform` lies below the release folder.
    fn file(&self, version: &str, platform: &str) -> String {
        match self.program {
            Program::Claude => format!("{version}/{platform}/claude"),
            Program::Gh => format!("download/v{version}/gh_{version}_{platform}.tar.gz"),
        }
    }

    /// Whether the host has a copy for some platform, or can ask for the latest version: what
    /// decides that a Definition's Feature is left out (OPS-programs-installed-from-host-copies §13).
    pub async fn can_bring(&self) -> bool {
        let held = |p: &&str| !versions(&self.folder.join(p)).is_empty();
        self.program.platforms().iter().any(held) || self.latest().await.is_ok()
    }

    /// A small file of the release folder.
    async fn read(&self, path: &str) -> Result<String, String> {
        self.curl(path, SMALL_LIMIT, &[]).await
    }

    /// Loads `path` of the release folder with `args` more, and returns what `curl` prints, over
    /// HTTPS alone, redirects included.
    async fn curl(&self, path: &str, limit: Duration, args: &[OsString]) -> Result<String, String> {
        let url = format!("{}/{path}", self.program.releases());
        let Some(curl) = self.curl.first() else {
            return Err("the host has no curl".into());
        };
        let mut command = tokio::process::Command::new(curl);
        command
            .args(&self.curl[1..])
            .args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--proto", "=https", "--proto-redir", "=https"])
            .args(["--connect-timeout", "20", "--max-time"])
            .arg(limit.as_secs().to_string())
            .stdin(std::process::Stdio::null())
            // A start that is dropped ends its load too.
            .kill_on_drop(true);
        let done = command.args(args).arg(&url).output().await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "the host has no curl".to_string()
            } else {
                format!("the host's curl does not run: {e}")
            }
        })?;
        if !done.status.success() {
            let said = String::from_utf8_lossy(&done.stderr);
            return Err(format!(
                "the host's curl could not load {url}: {}",
                said.trim()
            ));
        }
        String::from_utf8(done.stdout).map_err(|_| format!("{url} is no text"))
    }

    /// The lock against other `brood` processes of this host's user, held until it drops.
    async fn lock(&self) -> Result<File, String> {
        let path = self.folder.join("lock");
        let failed = |e: std::io::Error| format!("the host cannot lock {}: {e}", path.display());
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(failed)?;
        let until = tokio::time::Instant::now() + LOCK_LIMIT;
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(std::fs::TryLockError::Error(e)) => return Err(failed(e)),
                Err(std::fs::TryLockError::WouldBlock) if tokio::time::Instant::now() < until => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(std::fs::TryLockError::WouldBlock) => {
                    return Err(format!(
                        "another brood on this host still loads {}",
                        self.program.name()
                    ));
                }
            }
        }
    }
}

/// The folder of the host's copies of `program` (§5); `None` where the host names no cache
/// folder.
pub(crate) fn folder(program: Program, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    crate::xdg::cache(env).map(|cache| cache.join("brood").join(program.folder()))
}

/// The version `text` names. It becomes a file's name, so anything else is refused.
fn version_of(text: &str) -> Option<String> {
    let version = text.trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    let named = version.starts_with(|c: char| c.is_ascii_digit())
        && version.len() <= 64
        && version.chars().all(plain);
    named.then(|| version.to_string())
}

/// `text` as a SHA-256, in lower case.
fn sha256_text(text: &str) -> Option<String> {
    let is_one = text.len() == 64 && text.chars().all(|c| c.is_ascii_hexdigit());
    is_one.then(|| text.to_ascii_lowercase())
}

/// The SHA-256 the manifest holds for the binary of `platform`.
fn sum_of(manifest: &str, platform: &str) -> Result<String, String> {
    serde_json::from_str::<serde_json::Value>(manifest)
        .ok()
        .and_then(|m| sha256_text(m["platforms"][platform]["checksum"].as_str()?))
        .ok_or_else(|| format!("Anthropic's manifest holds no SHA-256 for {platform}"))
}

fn sum_file(kept: &Path, version: &str) -> PathBuf {
    kept.join(format!("{version}.sha256"))
}

/// The versions `kept` holds with their sums.
fn versions(kept: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(kept) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".sha256")?.to_string()))
        .collect()
}

/// The binary of `version` in `kept`, where it has the SHA-256 `sum` (§7).
async fn checked(kept: &Path, version: &str, sum: &str) -> Option<File> {
    let path = kept.join(version);
    let file = File::open(&path).ok()?;
    // Compared through the open file, which a rename over the path cannot exchange.
    let same = file.try_clone().ok()?;
    (hash(same).await? == sum.trim()).then_some(())?;
    let mut file = file;
    std::io::Seek::rewind(&mut file).ok()?;
    Some(file)
}

async fn sha256(path: &Path) -> Option<String> {
    hash(File::open(path).ok()?).await
}

/// The SHA-256 of what `file` holds, read on a thread of its own.
async fn hash(mut file: File) -> Option<String> {
    use sha2::{Digest, Sha256};
    tokio::task::spawn_blocking(move || {
        let mut sum = Sha256::new();
        let mut buffer = vec![0u8; 1024 * 1024];
        loop {
            match file.read(&mut buffer).ok()? {
                0 => break,
                n => sum.update(&buffer[..n]),
            }
        }
        Some(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
    })
    .await
    .ok()?
}

#[cfg(test)]
mod tests {
    //! Verifies: OPS-programs-installed-from-host-copies
    use super::*;
    use std::cell::Cell;
    use std::os::unix::fs::PermissionsExt;

    /// A release folder on the disk, with a `curl` that reads it and notes each URL it is asked.
    struct Host {
        root: PathBuf,
        copies: Copies,
    }

    impl Host {
        fn new(case: &str) -> Self {
            Self::of(Program::Claude, case)
        }

        fn of(program: Program, case: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("brood-copy-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("releases")).unwrap();
            let releases = program.releases();
            let script = format!(
                r#"root={}; out=/dev/stdout; case " $* " in *" --proto =https --proto-redir =https "*) ;; *) exit 2 ;; esac
while [ $# -gt 1 ]; do [ "$1" = --output ] && out=$2; shift; done
[ "$out" = /dev/null ] && out=/dev/stdout
echo "${{1#{releases}/}}" >> "$root/asked"
cat "$root/releases/${{1#{releases}/}}" > "$out" 2>/dev/null || {{ echo "curl: (6) no host" >&2; exit 6; }}
"#,
                root.display()
            );
            // Read by `sh`, not run: no exec meets a file another test's child still writes.
            std::fs::write(root.join("curl.sh"), script).unwrap();
            let copies = Copies {
                program,
                curl: vec!["sh".into(), root.join("curl.sh").into()],
                folder: root.join("cache/brood").join(program.folder()),
            };
            Self { root, copies }
        }

        /// Releases `version` as `stable`, its binary holding `content`.
        async fn release(&self, version: &str, content: &str) {
            let of = self.root.join("releases").join(version);
            std::fs::create_dir_all(of.join("linux-x64")).unwrap();
            std::fs::write(of.join("linux-x64/claude"), content).unwrap();
            let sum = sha256(&of.join("linux-x64/claude")).await.unwrap();
            std::fs::write(
                of.join("manifest.json"),
                format!(r#"{{"platforms":{{"linux-x64":{{"checksum":"{sum}"}}}}}}"#),
            )
            .unwrap();
            std::fs::write(self.root.join("releases/stable"), format!("{version}\n")).unwrap();
        }

        fn asked(&self) -> Vec<String> {
            let asked = std::fs::read_to_string(self.root.join("asked")).unwrap_or_default();
            let _ = std::fs::remove_file(self.root.join("asked"));
            asked.lines().map(String::from).collect()
        }

        fn kept(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(self.copies.folder.join("linux-x64"))
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Host {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn content(copy: Copy) -> String {
        std::io::read_to_string(copy.file).unwrap()
    }

    #[tokio::test]
    async fn the_stable_release_is_loaded_once_and_a_newer_one_takes_its_place() {
        let host = Host::new("once");
        host.release("2.1.345", "first").await;
        let told = Cell::new(0);
        let get = || host.copies.get("linux-x64", || told.set(told.get() + 1));
        let copy = get().await.unwrap();
        assert_eq!((copy.version.as_str(), &copy.unchecked), ("2.1.345", &None));
        assert_eq!(content(copy), "first");
        assert_eq!(told.get(), 1);
        assert_eq!(
            host.asked(),
            [
                "stable",
                "2.1.345/manifest.json",
                "2.1.345/linux-x64/claude"
            ]
        );
        let mode = std::fs::metadata(&host.copies.folder)
            .unwrap()
            .permissions();
        assert_eq!(mode.mode() & 0o777, 0o700);

        // Current: the version and its sum are asked for, and no binary is loaded.
        assert_eq!(content(get().await.unwrap()), "first");
        assert_eq!(host.asked(), ["stable", "2.1.345/manifest.json"]);
        assert_eq!(told.get(), 1);

        host.release("2.1.350", "second").await;
        let copy = get().await.unwrap();
        assert_eq!(copy.version, "2.1.350");
        assert_eq!(content(copy), "second");
        assert_eq!(host.kept(), ["2.1.350", "2.1.350.sha256"]);
    }

    #[tokio::test]
    async fn a_binary_without_the_manifests_sum_enters_no_cache() {
        let host = Host::new("sum");
        host.release("2.1.345", "first").await;
        std::fs::write(host.root.join("releases/2.1.345/linux-x64/claude"), "bad").unwrap();
        let why = host.copies.get("linux-x64", || {}).await.unwrap_err();
        assert!(why.contains("SHA-256"), "{why}");
        assert!(host.kept().is_empty(), "{:?}", host.kept());

        // A platform the manifest lacks is named.
        let why = host.copies.get("linux-arm64", || {}).await.unwrap_err();
        assert!(why.contains("linux-arm64"), "{why}");
    }

    #[tokio::test]
    async fn a_platform_the_workspace_makes_up_becomes_no_path_of_the_host() {
        let host = Host::new("platform");
        host.release("2.1.345", "first").await;
        let outside = host.root.join("outside");
        for platform in [
            outside.to_str().unwrap(),
            "../../../outside",
            "",
            ".",
            "linux-x64/..",
        ] {
            let why = host.copies.get(platform, || {}).await.unwrap_err();
            assert!(why.contains("names the platform"), "{why}");
        }
        assert!(!outside.exists());
        assert!(!host.copies.folder.exists());
    }

    #[tokio::test]
    async fn a_copy_changed_on_the_disk_is_loaded_again() {
        let host = Host::new("changed");
        host.release("2.1.345", "first").await;
        host.copies.get("linux-x64", || {}).await.unwrap();
        let kept = host.copies.folder.join("linux-x64/2.1.345");
        std::fs::write(&kept, "other").unwrap();
        // The sum beside it was changed along with it: the manifest's decides.
        let sum = sha256(&kept).await.unwrap();
        std::fs::write(host.copies.folder.join("linux-x64/2.1.345.sha256"), sum).unwrap();
        let told = Cell::new(false);
        let copy = host.copies.get("linux-x64", || told.set(true)).await;
        assert_eq!(content(copy.unwrap()), "first");
        assert!(told.get());
    }

    #[tokio::test]
    async fn an_older_copy_does_not_serve_where_only_the_newer_manifest_is_missing() {
        let host = Host::new("manifest");
        host.release("2.1.345", "first").await;
        host.copies.get("linux-x64", || {}).await.unwrap();
        std::fs::remove_file(host.root.join("releases/2.1.345/manifest.json")).unwrap();
        let copy = host.copies.get("linux-x64", || {}).await.unwrap();
        assert_eq!((content(copy).as_str(), host.kept().len()), ("first", 2));
        host.release("2.1.350", "second").await;
        std::fs::remove_file(host.root.join("releases/2.1.350/manifest.json")).unwrap();
        let why = host.copies.get("linux-x64", || {}).await.unwrap_err();
        assert!(why.contains("2.1.350/manifest.json"), "{why}");
    }

    #[tokio::test]
    async fn without_network_the_kept_copy_serves_and_says_it_was_not_checked() {
        let host = Host::new("offline");
        host.release("2.1.345", "first").await;
        std::fs::rename(host.root.join("releases"), host.root.join("gone")).unwrap();
        let why = host.copies.get("linux-x64", || {}).await.unwrap_err();
        assert!(why.contains("curl: (6) no host"), "{why}");

        std::fs::rename(host.root.join("gone"), host.root.join("releases")).unwrap();
        host.copies.get("linux-x64", || {}).await.unwrap();
        std::fs::remove_dir_all(host.root.join("releases")).unwrap();
        let copy = host
            .copies
            .get("linux-x64", || panic!("nothing loads"))
            .await
            .unwrap();
        assert!(copy.unchecked.as_ref().unwrap().contains("no host"));
        assert_eq!(content(copy), "first");
    }

    #[tokio::test]
    async fn a_host_without_curl_is_named_and_a_channel_that_names_a_path_is_refused() {
        let mut host = Host::new("nocurl");
        std::fs::write(host.root.join("releases/stable"), "../../etc\n").unwrap();
        let why = host.copies.get("linux-x64", || {}).await.unwrap_err();
        assert!(why.contains("names no version"), "{why}");
        host.copies.curl = vec!["/nonexistent/curl".into()];
        let why = host.copies.get("linux-x64", || {}).await.unwrap_err();
        assert_eq!(why, "the host has no curl");
    }

    // Verifies: SEC-home-reached-by-named-folders
    #[tokio::test]
    async fn no_curl_is_taken_from_the_home_and_the_kept_copy_serves_without_one() {
        let host = Host::new("curl-home");
        let root = std::fs::canonicalize(&host.root).unwrap();
        let (home, usr) = (root.join("home"), root.join("usr/bin"));
        let curl = |dir: &Path| {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("curl"), "").unwrap();
            dir.display().to_string()
        };
        let (bin, local) = (curl(&home.join("bin")), curl(&home.join(".local/bin")));
        let outside = curl(&usr);
        // A folder outside the home whose curl is a link into it.
        let linked = root.join("opt/bin");
        std::fs::create_dir_all(&linked).unwrap();
        std::os::unix::fs::symlink(home.join("bin/curl"), linked.join("curl")).unwrap();
        let linked = linked.display().to_string();
        let taken = |home: &str, path: &[&str]| {
            let (home, path) = (home.to_string(), path.join(":"));
            let env = move |name: &str| match name {
                "HOME" => Some(home.clone()),
                "XDG_CACHE_HOME" => Some("/cache".into()),
                "PATH" => Some(path.clone()),
                _ => None,
            };
            Copies::of_host(Program::Claude, &env).unwrap().curl
        };
        let home_text = home.display().to_string();
        assert_eq!(
            taken(&home_text, &[&bin, &local, &linked]),
            Vec::<OsString>::new()
        );
        let first = taken(&home_text, &[&bin, &linked, &outside, &local]);
        assert_eq!(first, [OsString::from(format!("{outside}/curl"))]);
        // Without a home, none is outside it.
        assert_eq!(taken("", &[&outside]), Vec::<OsString>::new());
        // Without one, the kept copy serves, and none kept says the host has no curl.
        let mut host = host;
        host.release("2.1.345", "first").await;
        host.copies.curl = taken(&home_text, &[&bin, &local]);
        let why = host.copies.get("linux-x64", || {}).await.unwrap_err();
        assert_eq!(why, "the host has no curl");
        host.copies.curl = vec!["sh".into(), root.join("curl.sh").into()];
        host.copies.get("linux-x64", || {}).await.unwrap();
        host.copies.curl = taken(&home_text, &[&bin, &local]);
        let copy = host
            .copies
            .get("linux-x64", || panic!("nothing loads"))
            .await
            .unwrap();
        assert!(copy.unchecked.as_ref().unwrap().contains("no curl"));
        assert_eq!(content(copy), "first");
    }

    // Verifies: SEC-host-paths-as-kernel-resolves
    #[test]
    fn a_relative_home_takes_no_curl() {
        let root = std::env::temp_dir().join(format!("brood-copy-relative-{}", std::process::id()));
        let bin = root.join("usr/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("curl"), "").unwrap();
        let path = bin.display().to_string();
        let taken = |home: &'static str| {
            let path = path.clone();
            let env = move |name: &str| match name {
                "HOME" => Some(home.to_string()),
                "XDG_CACHE_HOME" => Some("/cache".into()),
                "PATH" => Some(path.clone()),
                _ => None,
            };
            Copies::of_host(Program::Claude, &env).unwrap().curl
        };
        // The curl lies outside any absolute home.
        assert_eq!(
            taken("/home/someone"),
            [OsString::from(format!("{path}/curl"))]
        );
        // A relative home counts as unset, so none is outside it (§7).
        assert_eq!(taken("home/someone"), Vec::<OsString>::new());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_cache_lies_in_the_hosts_cache_folder() {
        let folder = |set: &'static [(&str, &str)]| {
            Copies::of_host(Program::Claude, &move |name| {
                let found = set.iter().find(|(n, _)| *n == name);
                found.map(|(_, v)| v.to_string())
            })
            .map(|c| c.folder)
        };
        let xdg = folder(&[("XDG_CACHE_HOME", "/c"), ("HOME", "/h")]);
        assert_eq!(xdg.unwrap(), Path::new("/c/brood/claude"));
        let home = folder(&[("XDG_CACHE_HOME", "c"), ("HOME", "/h")]);
        assert_eq!(home.unwrap(), Path::new("/h/.cache/brood/claude"));
        assert!(folder(&[]).is_err());
    }

    #[tokio::test]
    async fn the_latest_gh_is_loaded_once_and_only_with_the_sum_of_its_release() {
        let host = Host::of(Program::Gh, "gh");
        let releases = host.root.join("releases");
        let of = releases.join("download/v2.108.0");
        std::fs::create_dir_all(&of).unwrap();
        let archive = of.join("gh_2.108.0_linux_amd64.tar.gz");
        std::fs::write(&archive, "packed").unwrap();
        let latest = format!("{}/tag/v2.108.0", Program::Gh.releases());
        std::fs::write(releases.join("latest"), latest).unwrap();
        let list = |sum: &str| {
            let text = format!("{sum}  gh_2.108.0_linux_amd64.tar.gz\n");
            std::fs::write(of.join("gh_2.108.0_checksums.txt"), text).unwrap();
        };
        assert!(host.copies.can_bring().await);
        list(&"0".repeat(64));
        let why = host.copies.get("linux_amd64", || {}).await.unwrap_err();
        assert!(why.contains("loaded for gh 2.108.0 has not"), "{why}");
        let why = host.copies.get("linux_arm64", || {}).await.unwrap_err();
        assert!(why.contains("names no SHA-256"), "{why}");

        list(&sha256(&archive).await.unwrap());
        let told = Cell::new(0);
        for _ in 0..2 {
            let get = host.copies.get("linux_amd64", || told.set(told.get() + 1));
            let copy = get.await.unwrap();
            assert_eq!(copy.version, "2.108.0");
            assert_eq!(content(copy), "packed");
        }
        assert_eq!(told.get(), 1);

        // Without network, the copy it has serves, and says so.
        std::fs::remove_dir_all(&releases).unwrap();
        assert!(host.copies.can_bring().await);
        let copy = host.copies.get("linux_amd64", || {}).await.unwrap();
        assert!(copy.unchecked.is_some());
    }

    #[tokio::test]
    async fn a_host_that_can_load_nothing_and_holds_nothing_brings_nothing() {
        for program in [Program::Claude, Program::Gh] {
            assert!(!Host::of(program, "nothing").copies.can_bring().await);
        }
    }

    #[tokio::test]
    async fn two_at_once_load_one_copy() {
        let host = Host::new("both");
        host.release("2.1.345", "first").await;
        let (a, b) = tokio::join!(
            host.copies.get("linux-x64", || {}),
            host.copies.get("linux-x64", || {})
        );
        assert_eq!(content(a.unwrap()), "first");
        assert_eq!(content(b.unwrap()), "first");
        let loads = host
            .asked()
            .iter()
            .filter(|a| a.ends_with("claude"))
            .count();
        assert_eq!(loads, 1);
    }
}
