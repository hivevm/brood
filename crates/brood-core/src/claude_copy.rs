//! The one copy of Claude Code's `stable` release this host keeps for its Workspaces: loaded by
//! the host's `curl`, checked against Anthropic's manifest, and never in a container's reach
//! (OPS-claude-kept-on-host).

use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Anthropic's release folder: the version of each channel, and each version's manifest and
/// binaries.
const RELEASES: &str = "https://downloads.claude.ai/claude-code-releases";

/// The platforms Brood's Workspaces run on, as Anthropic's manifest names them.
const PLATFORMS: [&str; 4] = [
    "linux-x64",
    "linux-x64-musl",
    "linux-arm64",
    "linux-arm64-musl",
];

/// How long a small file, and a binary, may take to load.
const SMALL_LIMIT: Duration = Duration::from_secs(30);
const BINARY_LIMIT: Duration = Duration::from_secs(15 * 60);

/// How long one `brood` waits for another that loads, as long as a load may take.
const LOCK_LIMIT: Duration = BINARY_LIMIT;

/// Where the copy comes from, and where it is kept.
pub struct Copies {
    /// The command that loads, without its arguments: `curl`.
    curl: Vec<OsString>,
    folder: PathBuf,
}

/// A copy ready to be handed to a Workspace, its SHA-256 just compared.
#[derive(Debug)]
pub struct Copy {
    /// Open since before the comparison, so that a newer version that replaces it changes nothing.
    pub file: File,
    pub version: String,
    /// Why the check for a newer version failed, where it did (§7).
    pub unchecked: Option<String>,
}

impl Copies {
    /// The host's: `brood/claude` under `$XDG_CACHE_HOME`, else under `~/.cache` (§4).
    pub fn of_host(env: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let folder = folder(env)
            .ok_or("the host names no cache folder: neither XDG_CACHE_HOME nor HOME is set")?;
        Ok(Self {
            curl: vec!["curl".into()],
            folder,
        })
    }

    /// The copy for `platform`, as Anthropic's manifest names it. It is the version `stable`
    /// names now, loaded where the host lacks it, which `loading` tells (§2, §3). Where that
    /// version cannot be read, it is the one the host has (§7). The error says why there is none.
    pub async fn get(&self, platform: &str, loading: impl FnOnce()) -> Result<Copy, String> {
        // The Workspace named it, so nothing else may become a path of the host (§5).
        if !PLATFORMS.contains(&platform) {
            return Err(format!(
                "the Workspace names the platform '{}', which Anthropic releases nothing for",
                platform.escape_debug()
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
        let version = match self.read("stable").await.and_then(version_of) {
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
        // The manifest's sum decides, not the one on the disk, which is read only without it.
        let manifest = self.read(&format!("{version}/manifest.json")).await;
        let sum = manifest.and_then(|text| sum_of(&text, platform));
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
                &format!("{version}/{platform}/claude"),
                BINARY_LIMIT,
                Some(&part),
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
                "the binary loaded for Claude Code {version} has not the SHA-256 of its manifest"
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

    /// A small file of the release folder.
    async fn read(&self, path: &str) -> Result<String, String> {
        self.curl(path, SMALL_LIMIT, None).await
    }

    /// Loads `path` of the release folder, into `output` or as the text returned, over HTTPS
    /// alone, redirects included.
    async fn curl(
        &self,
        path: &str,
        limit: Duration,
        output: Option<&Path>,
    ) -> Result<String, String> {
        let url = format!("{RELEASES}/{path}");
        let mut command = tokio::process::Command::new(&self.curl[0]);
        command
            .args(&self.curl[1..])
            .args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--proto", "=https", "--proto-redir", "=https"])
            .args(["--connect-timeout", "20", "--max-time"])
            .arg(limit.as_secs().to_string())
            .stdin(std::process::Stdio::null())
            // A start that is dropped ends its load too.
            .kill_on_drop(true);
        if let Some(output) = output {
            command.arg("--output").arg(output);
        }
        let done = command.arg(&url).output().await.map_err(|e| {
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
                    return Err("another brood on this host still loads Claude Code".into());
                }
            }
        }
    }
}

/// The folder of the host's copies (§4); `None` where the host names no cache folder.
pub(crate) fn folder(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).filter(|v| v.starts_with('/')).map(PathBuf::from);
    let cache =
        absolute("XDG_CACHE_HOME").or_else(|| absolute("HOME").map(|home| home.join(".cache")))?;
    Some(cache.join("brood").join("claude"))
}

/// The version a channel's file names. It becomes a file's name, so anything else is refused.
fn version_of(text: String) -> Result<String, String> {
    let version = text.trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    if version.starts_with(|c: char| c.is_ascii_digit())
        && version.len() <= 64
        && version.chars().all(plain)
    {
        Ok(version.to_string())
    } else {
        Err("Anthropic's release folder names no version for stable".into())
    }
}

/// The SHA-256 the manifest holds for the binary of `platform`.
fn sum_of(manifest: &str, platform: &str) -> Result<String, String> {
    serde_json::from_str::<serde_json::Value>(manifest)
        .ok()
        .and_then(|m| Some(m["platforms"][platform]["checksum"].as_str()?.to_string()))
        .filter(|sum| sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|sum| sum.to_ascii_lowercase())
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

/// The binary of `version` in `kept`, where it has the SHA-256 `sum` (§6).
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
    //! Verifies: OPS-claude-kept-on-host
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
            let root =
                std::env::temp_dir().join(format!("brood-copy-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("releases")).unwrap();
            let script = format!(
                r#"root={}; out=/dev/stdout; case " $* " in *" --proto =https --proto-redir =https "*) ;; *) exit 2 ;; esac
while [ $# -gt 1 ]; do [ "$1" = --output ] && out=$2; shift; done
echo "${{1#{RELEASES}/}}" >> "$root/asked"
cat "$root/releases/${{1#{RELEASES}/}}" > "$out" 2>/dev/null || {{ echo "curl: (6) no host" >&2; exit 6; }}
"#,
                root.display()
            );
            // Read by `sh`, not run: no exec meets a file another test's child still writes.
            std::fs::write(root.join("curl.sh"), script).unwrap();
            let copies = Copies {
                curl: vec!["sh".into(), root.join("curl.sh").into()],
                folder: root.join("cache/brood/claude"),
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

    #[test]
    fn the_cache_lies_in_the_hosts_cache_folder() {
        let folder = |set: &'static [(&str, &str)]| {
            Copies::of_host(&move |name| {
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
