//! Sources from a Git URL: cloned by a short-lived helper container that runs git, into the
//! volume `dc-projects` or into a host folder the user names (ARC-git-urls-cloned-by-helper,
//! ARC-workspace-paths-and-clone-targets §5).

use std::io::Read;
use std::path::{Path, PathBuf};

use brood_devcontainer::{LOCATIONS, Mount, MountKind};

use crate::bounded::Budget;
use crate::clones::{self, Provenance};
use crate::start_steps::Source;
use crate::{Backend, ContainerSpec, CoreError};

/// The volume that holds the clones of Git URLs (ARC-workspace-paths-and-clone-targets §5).
pub const VOLUME: &str = "dc-projects";

/// The image of the helper, named with its digest; a change of the digest is a reviewed change
/// (ARC-git-urls-cloned-by-helper §1).
pub const HELPER_IMAGE: &str = "cgr.dev/chainguard/git@sha256:e214aaddefe33d09a130d7aef99d8a569bb6bd05571c01b701d892d37b83bf52";

/// Where the helper mounts the volume or the host folder.
const MOUNTED_AT: &str = "/target";

/// Whether `source` is a Git URL rather than a local folder: a URL with a scheme, or the form
/// `user@host:path` that git reads as SSH.
pub fn is_url(source: &str) -> bool {
    if source.contains("://") {
        return true;
    }
    let Some((user_host, _)) = source.split_once(':') else {
        return false;
    };
    user_host
        .split_once('@')
        .is_some_and(|(user, host)| !user.is_empty() && !host.is_empty() && !host.contains('/'))
}

/// The name of the Workspace from `url`: the last segment of its path without a trailing `.git`,
/// checked by ARC-workspace-paths-and-clone-targets §6 (ARC-git-urls-cloned-by-helper §2).
pub fn repo_name(url: &str) -> Result<String, CoreError> {
    // The path: after the host of a URL with a scheme, after the colon of `user@host:path`.
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/').map_or("", |(_, path)| path),
        None => url.split_once(':').map_or(url, |(_, path)| path),
    };
    let path = path.trim_end_matches('/');
    let last = path.rsplit('/').next().unwrap_or(path);
    let name = last.strip_suffix(".git").unwrap_or(last);
    crate::workspace::checked_name(name).map_err(|_| {
        CoreError::Workspace(format!(
            "'{name}', the repository's name in {url}, is no Workspace name: a name starts with a \
             letter or a digit, and holds only letters, digits, '.', '_', and '-'"
        ))
    })
}

/// Where a clone goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The subfolder `<name>` of the volume `dc-projects`.
    Volume,
    /// The subfolder `<name>` of this host folder.
    Host(PathBuf),
}

/// A clone that `brood up` starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cloned {
    pub name: String,
    /// It was cloned now, not found from before.
    pub fresh: bool,
    /// Whether Brood's record knows it as a clone of its URL
    /// (SEC-logins-host-or-none §17).
    pub origin: Provenance,
    /// The clone's folder on the host, for a clone into a host folder.
    pub folder: Option<PathBuf>,
}

/// The host folder `parent` that a clone into it lies in, and that its Workspace records: `parent`
/// made absolute from the working folder, with its symbolic links resolved, so that `/home` linked
/// to `/var/home` names the latter (ARC-workspace-paths-and-clone-targets §5). It is resolved from
/// its first component on: each component that exists is resolved physically, and a `..` after it
/// leads where the system follows it, so that `~/x/../new` with `~/x` linked to `/data/x` names
/// `/data/new`. The rest, which does not exist yet and which the clone makes first, is kept as
/// written, a `..` in it taken away with the name before it. Each component is read on the host,
/// so a caller reads it within the bound of a folder that does not answer.
pub fn host_parent(parent: &Path) -> PathBuf {
    use std::path::Component;
    let parent = std::path::absolute(parent).unwrap_or_else(|_| parent.to_path_buf());
    // The part that exists, resolved, and the names after it that do not exist yet.
    let mut real = PathBuf::new();
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    for component in parent.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => real.push(component),
            Component::CurDir => {}
            Component::ParentDir => {
                if rest.pop().is_none() {
                    real.pop();
                }
            }
            Component::Normal(name) => {
                // Below a name that does not exist, no name exists, and none is read.
                let resolved = if rest.is_empty() {
                    std::fs::canonicalize(real.join(name)).ok()
                } else {
                    None
                };
                match resolved {
                    Some(resolved) => real = resolved,
                    None => rest.push(name),
                }
            }
        }
    }
    rest.iter().fold(real, |path, name| path.join(name))
}

/// Clones `url` into `target`, or finds the clone made before (§3, §4). The helper runs as root
/// for the volume and as `host_user` (`uid:gid`) for a host folder (§1).
pub async fn clone<B: Backend>(
    backend: &B,
    url: &str,
    target: &Target,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<Cloned, CoreError> {
    clone_within(backend, &Budget::default(), url, target, host_user, env).await
}

/// `clone`, with each read of a host folder made within `budget`, such as the budget of the start
/// that plans the clone after.
pub(crate) async fn clone_within<B: Backend>(
    backend: &B,
    budget: &Budget,
    url: &str,
    target: &Target,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<Cloned, CoreError> {
    let name = repo_name(url)?;
    let (mount, user, config, folder) = match target {
        Target::Volume => {
            backend.create_volume(VOLUME, &Default::default()).await?;
            let config = volume_config(backend, &name).await?;
            (volume_mount(), "0".to_string(), config, None)
        }
        Target::Host(parent) => {
            // Made where the preview names it, also below a link (§5), and given up where the
            // folder does not answer, such as one on a network mount that hangs.
            // The one function names the folder, as the preview names it.
            let named = {
                let url = url.to_string();
                budget
                    .read(parent, move |parent| {
                        let into = Some(parent);
                        let named = crate::start_steps::named(Source::Url { url: &url, into });
                        let parent = named.into.clone().unwrap_or_else(|| parent.to_path_buf());
                        std::fs::create_dir_all(&parent).map_err(CoreError::Io)?;
                        Ok((parent, named.folder?))
                    })
                    .await?
            };
            let (parent, folder) = named;
            let folder = folder.unwrap_or_else(|| parent.join(&name));
            let mount = Mount {
                kind: MountKind::Bind,
                source: Some(parent.display().to_string()),
                target: MOUNTED_AT.into(),
                read_only: false,
                subpath: None,
                tmpfs: Default::default(),
            };
            // Under a rootless engine the container's root is the host's user (§1).
            let user = if backend.rootless().await? {
                "0".to_string()
            } else {
                host_user.to_string()
            };
            // A link there would show another clone's origin and mark as this one's.
            let config = budget
                .read(&folder, |folder| {
                    let config = folder.join(".git/config");
                    refuse_host_links(folder, &config)?;
                    Ok(std::fs::read_to_string(config).ok())
                })
                .await?;
            (mount, user, config, Some(folder))
        }
    };
    if let Some(config) = config {
        let place = match &folder {
            Some(folder) => folder.display().to_string(),
            None => format!("{VOLUME}/{name}"),
        };
        return match origin_of(&config) {
            Some(origin) if same_repository(&origin, url) => Ok(Cloned {
                name,
                fresh: false,
                origin: clones::origin(
                    env,
                    mark_of(&config).as_deref(),
                    url,
                    folder.as_deref(),
                    &place,
                )?,
                folder,
            }),
            origin => Err(CoreError::Workspace(format!(
                "{place} holds a clone of {}, not of {url}; brood reuses a clone only for its own \
                 repository",
                origin.as_deref().unwrap_or("an unknown repository")
            ))),
        };
    }
    if let Some(folder) = &folder {
        let url = url.to_string();
        let taken = move |folder: &Path| Ok(refuse_taken(folder, &url));
        budget.read(folder, taken).await??;
    }
    // Without a record the clone is made all the same, and stays unknown.
    let (mark, origin) = match clones::record(env, url, folder.as_deref()) {
        Ok(Some(mark)) => (Some(mark), Provenance::Recorded),
        Ok(None) => (None, Provenance::Unknown),
        Err(e) => (None, Provenance::Unwritten(e.to_string())),
    };
    let mut command = vec!["git".to_string(), "clone".into()];
    if let Some(mark) = &mark {
        let (section, key) = clones::MARK;
        command.extend(["--config".into(), format!("{section}.{key}={mark}")]);
    }
    // `--` ends git's options, so that a URL cannot pass as one.
    command.extend(["--".into(), url.into(), name.clone()]);
    let ran = helper(backend, mount, Some(user), command).await;
    if !matches!(ran, Ok((0, _)))
        && let Some(mark) = &mark
    {
        // What is left names no clone there is.
        let _ = clones::forget(env, mark);
    }
    let (code, output) = ran?;
    if code != 0 {
        // git removes what it made of a clone that failed. Brood removes nothing here: what lies in
        // a host folder may be the user's. A git that was killed leaves a part, which would pass as
        // the clone at the next start.
        let mut left = None;
        if let Some(folder) = folder {
            let url = url.to_string();
            let taken = move |folder: &Path| Ok(refuse_taken(folder, &url).is_err());
            // A folder that does not answer now is named all the same.
            left = budget
                .read(&folder, taken)
                .await
                .unwrap_or(true)
                .then_some(folder);
        }
        let left = left.map_or(String::new(), |folder| {
            format!(
                "; {} may hold a part of the clone: remove it before the next start",
                folder.display()
            )
        });
        return Err(CoreError::Workspace(format!(
            "git could not clone {url}: {}{left}",
            output.trim()
        )));
    }
    Ok(Cloned {
        name,
        fresh: true,
        origin,
        folder,
    })
}

/// Refuses to clone `url` into `folder` where something other than an empty folder lies there.
fn refuse_taken(folder: &Path, url: &str) -> Result<(), CoreError> {
    let free = match std::fs::symlink_metadata(folder) {
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        Ok(found) if found.is_dir() => {
            std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none())
        }
        Ok(_) => false,
    };
    free.then_some(()).ok_or_else(|| {
        CoreError::Workspace(format!(
            "{} exists and is no clone of {url} that brood can reuse; move it away, or name \
             another folder with --into",
            folder.display()
        ))
    })
}

/// The Definition of the clone `name` in the volume: the path it lies at, for messages, and its
/// text, read through the engine's archive API, no symbolic link on the way (§5,
/// SEC-url-sources-read-within-clone §3).
pub async fn read_definition<B: Backend>(
    backend: &B,
    name: &str,
) -> Result<(PathBuf, String), CoreError> {
    for location in LOCATIONS {
        if let Some(archive) = download_from_clone(backend, name, location).await? {
            let text = first_file(&archive)?;
            return Ok((PathBuf::from(format!("{VOLUME}/{name}/{location}")), text));
        }
    }
    Err(CoreError::Workspace(format!(
        "no devcontainer.json found in the clone {VOLUME}/{name}; tried {}",
        LOCATIONS.join(" and ")
    )))
}

/// The text of the file at `relative` in the clone `name` in the volume, where it lies there, no
/// symbolic link on the way (SEC-url-sources-read-within-clone §3).
pub async fn read_file<B: Backend>(
    backend: &B,
    name: &str,
    relative: &str,
) -> Result<Option<String>, CoreError> {
    download_from_clone(backend, name, relative)
        .await?
        .map(|archive| first_file(&archive))
        .transpose()
}

/// Refuses `path` where it lies outside `root`, a clone in a host folder, or where a symbolic
/// link lies on the way from `root` down to it, by `lstat`
/// (SEC-url-sources-read-within-clone §2, §3).
pub(crate) fn refuse_host_links(root: &Path, path: &Path) -> Result<(), CoreError> {
    let path = brood_devcontainer::normal(path);
    let below = path.strip_prefix(root).map_err(|_| {
        CoreError::Workspace(format!(
            "{} lies outside the clone {}",
            path.display(),
            root.display()
        ))
    })?;
    let mut at = root.to_path_buf();
    for part in std::iter::once(None).chain(below.components().map(Some)) {
        if let Some(part) = part {
            at.push(part);
        }
        let is_link = std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink());
        if is_link {
            return Err(CoreError::Workspace(format!(
                "{} is a symbolic link; brood follows none in a clone of a Git URL",
                at.display()
            )));
        }
    }
    Ok(())
}

/// The tar archive of the file or folder at `relative` in the clone `name` in the volume; `None`
/// where nothing lies there. A symbolic link on the way is refused, so that no path leaves the
/// clone: the engine would follow it into another clone (ARC-images-built-from-dockerfile §3).
pub(crate) async fn download_from_clone<B: Backend>(
    backend: &B,
    name: &str,
    relative: &str,
) -> Result<Option<Vec<u8>>, CoreError> {
    let container = park(backend, volume_mount()).await?;
    let held = async {
        let path = checked(backend, &container, name, relative).await?;
        backend.download(&container, &path).await
    }
    .await;
    let _ = backend.remove(&container).await;
    held
}

/// `read` of the archive of the file or folder at `relative` in the clone `name`, as the engine
/// sends it; `None` where nothing lies there. The path is checked as `download_from_clone`
/// checks it (SEC-url-sources-read-within-clone §3).
pub(crate) async fn stream_from_clone<B, T, F, R>(
    backend: &B,
    name: &str,
    relative: &str,
    read: F,
) -> Result<Option<T>, CoreError>
where
    B: Backend,
    F: FnOnce(crate::Archive) -> R,
    R: std::future::Future<Output = Result<T, CoreError>>,
{
    let container = park(backend, volume_mount()).await?;
    let held = async {
        let path = checked(backend, &container, name, relative).await?;
        match backend.download_stream(&container, &path).await? {
            Some(archive) => read(archive).await.map(Some),
            None => Ok(None),
        }
    }
    .await;
    let _ = backend.remove(&container).await;
    held
}

/// The path in `container`, where the volume is mounted, of `relative` in the clone `name`,
/// refused where it climbs out of the clone or a symbolic link lies on the way.
async fn checked<B: Backend>(
    backend: &B,
    container: &str,
    name: &str,
    relative: &str,
) -> Result<String, CoreError> {
    let mut path = format!("{MOUNTED_AT}/{name}");
    let parts: Vec<&str> = relative
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    if parts.contains(&"..") {
        return Err(CoreError::Workspace(format!(
            "{VOLUME}/{name}/{relative} leaves the clone"
        )));
    }
    for part in std::iter::once("").chain(parts) {
        if !part.is_empty() {
            path = format!("{path}/{part}");
        }
        if backend.link_target(container, &path).await?.is_some() {
            let shown = path.replacen(MOUNTED_AT, VOLUME, 1);
            return Err(CoreError::Workspace(format!(
                "{shown} is a symbolic link; brood follows none in a clone of a Git URL"
            )));
        }
    }
    // Nothing else writes to the clone while `brood up` runs, and a rebuild holds the old container
    // still while the context is read (`build::image`), so the path stays as checked.
    Ok(path)
}

fn volume_mount() -> Mount {
    Mount {
        kind: MountKind::Volume,
        source: Some(VOLUME.into()),
        target: MOUNTED_AT.into(),
        read_only: false,
        subpath: None,
        tmpfs: Default::default(),
    }
}

/// The `.git/config` of the clone `name` in the volume, where it holds one: a small file that
/// tells a clone from a folder, and names its origin (§3).
async fn volume_config<B: Backend>(backend: &B, name: &str) -> Result<Option<String>, CoreError> {
    let container = park(backend, volume_mount()).await?;
    let held = async {
        let path = checked(backend, &container, name, ".git/config").await?;
        backend.download(&container, &path).await
    }
    .await;
    let _ = backend.remove(&container).await;
    held?.map(|archive| first_file(&archive)).transpose()
}

/// Whether the volume holds the clone of `url` already.
pub(crate) async fn volume_holds<B: Backend>(backend: &B, url: &str) -> Result<bool, CoreError> {
    backend.create_volume(VOLUME, &Default::default()).await?;
    let config = volume_config(backend, &repo_name(url)?).await?;
    Ok(config.is_some_and(|c| origin_of(&c).is_some_and(|o| same_repository(&o, url))))
}

/// Refuses the clone in the host folder `folder` where its `origin` was changed since Brood made it
/// (SEC-logins-host-or-none §17), with the folder read within `budget`.
pub(crate) async fn check_host_clone_within(
    budget: &Budget,
    folder: &Path,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<(), CoreError> {
    let config = budget.read(folder, host_config).await?;
    check_host_config(folder, &config, env)
}

/// The text of the `.git/config` of the clone `folder` on the host, empty where it has none, with
/// no symbolic link on the way.
pub(crate) fn host_config(folder: &Path) -> Result<String, CoreError> {
    let config = folder.join(".git/config");
    refuse_host_links(folder, &config)?;
    Ok(std::fs::read_to_string(config).unwrap_or_default())
}

/// Checks the `.git/config` text `config` of the clone `folder`, as `check_host_clone_within` says.
pub(crate) fn check_host_config(
    folder: &Path,
    config: &str,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(), CoreError> {
    if let Some(url) = origin_of(config) {
        let place = folder.display().to_string();
        clones::origin(env, mark_of(config).as_deref(), &url, Some(folder), &place)?;
    }
    Ok(())
}

/// Whether the folder `folder` on the host carries the mark of a clone Brood made, and whether it
/// names an `origin` at all.
pub(crate) fn host_clone_signs(folder: &Path) -> (bool, bool) {
    let config = std::fs::read_to_string(folder.join(".git/config")).unwrap_or_default();
    (mark_of(&config).is_some(), origin_of(&config).is_some())
}

/// The URL of the remote `origin` in the text of a `.git/config`.
fn origin_of(config: &str) -> Option<String> {
    value_of(config, "[remote\"origin\"]", "url")
}

/// The mark Brood gave the clone, in the text of its `.git/config`.
fn mark_of(config: &str) -> Option<String> {
    let (section, key) = clones::MARK;
    value_of(config, &format!("[{section}]"), key)
}

/// The first value of `wanted` in `section`, written without spaces, of the text of a
/// `.git/config`.
fn value_of(config: &str, section: &str, wanted: &str) -> Option<String> {
    let mut inside = false;
    for line in config.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line.replace(' ', "") == section;
        } else if inside
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == wanted
        {
            return Some(value.trim().to_string());
        }
    }
    None
}

/// The first GitHub remote of the repository that holds `folder`, as `(remote, URL)`, its URL
/// without what stands before an `@` of a URL with a scheme. Brood reads each `url` and `pushurl`
/// of a `remote` section as the file states it, before any `insteadOf`. It reads the text of the
/// repository's `config`, and so runs no hook and no program the configuration names. A folder in
/// no repository, or a `config` that cannot be read, has none (SEC-logins-host-or-none §18).
/// The folder is looked up by its real path, so that neither `..` nor a link leads to the
/// repository of another folder.
pub(crate) fn github_remote(folder: &Path) -> Option<(String, String)> {
    let folder = std::fs::canonicalize(folder).ok()?;
    let config = std::fs::read_to_string(config_of_repository(&folder)?).ok()?;
    remotes_of(&config)
        .into_iter()
        .find_map(|(remote, url)| github_url(&url).map(|shown| (remote, shown)))
}

/// The `config` of the repository that holds `folder`: in the `.git` folder of `folder` or of the
/// nearest folder above it, or where the `.git` file of a linked worktree leads.
fn config_of_repository(folder: &Path) -> Option<PathBuf> {
    let (above, dot_git) = folder
        .ancestors()
        .map(|above| (above, above.join(".git")))
        .find(|(_, dot_git)| dot_git.symlink_metadata().is_ok())?;
    if dot_git.is_dir() {
        return Some(dot_git.join("config"));
    }
    let text = std::fs::read_to_string(&dot_git).ok()?;
    let git_dir = above.join(text.trim().strip_prefix("gitdir:")?.trim());
    let common = std::fs::read_to_string(git_dir.join("commondir"))
        .map(|common| git_dir.join(common.trim()))
        .unwrap_or(git_dir);
    Some(common.join("config"))
}

/// Each `url` and `pushurl` of each `remote` section in the text of a git `config`, with the name
/// of its remote.
fn remotes_of(config: &str) -> Vec<(String, String)> {
    let mut remote: Option<String> = None;
    let mut found = Vec::new();
    for line in config.lines() {
        let mut line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            let Some((inside, rest)) = header.split_once(']') else {
                remote = None;
                continue;
            };
            remote = inside
                .trim()
                .split_once(char::is_whitespace)
                .filter(|(section, _)| section.eq_ignore_ascii_case("remote"))
                .and_then(|(_, name)| {
                    let name = name.trim();
                    name.strip_prefix('"')?.strip_suffix('"').map(String::from)
                });
            line = rest.trim();
        }
        let Some(name) = &remote else { continue };
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.eq_ignore_ascii_case("url") || key.eq_ignore_ascii_case("pushurl") {
            found.push((name.clone(), value_of_line(value)));
        }
    }
    found
}

/// A value of a git `config` line: without a comment, and without its quotes.
fn value_of_line(value: &str) -> String {
    let mut text = String::new();
    let mut quoted = false;
    let mut chars = value.trim().chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '#' | ';' if !quoted => break,
            '\\' => text.extend(chars.next()),
            _ => text.push(c),
        }
    }
    text.trim().to_string()
}

/// `url` as Brood names it, where it is GitHub's: an `https://` or `ssh://` URL, or the form
/// `user@host:path`, whose host is `github.com` in any case. A URL with a scheme is named without
/// what stands before its `@` and without its query or fragment, which can hold a token; its host
/// ends at the first `/`, `?`, `#`, or `\`. The form `user@host:path` is GitHub's only with no `/`
/// before its `:`, which git reads as a local path (SEC-logins-host-or-none §18).
fn github_url(url: &str) -> Option<String> {
    let is_github = |host: &str| host.eq_ignore_ascii_case("github.com");
    for scheme in ["https://", "ssh://"] {
        let Some(rest) = url
            .get(..scheme.len())
            .filter(|s| s.eq_ignore_ascii_case(scheme))
            .map(|_| &url[scheme.len()..])
        else {
            continue;
        };
        let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(end);
        let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        let host = host_port.split(':').next().unwrap_or_default();
        let path = path.split(['?', '#']).next().unwrap_or_default();
        return is_github(host).then(|| format!("{scheme}{host_port}{path}"));
    }
    if url.contains("://") {
        return None;
    }
    let (user_host, _) = url.split_once(':')?;
    let (user, host) = user_host.split_once('@')?;
    let plain = !user.is_empty() && !user_host.contains('/');
    (plain && is_github(host)).then(|| url.to_string())
}

/// Whether two URLs name the same repository: equal up to a trailing `/` or `.git`.
pub(crate) fn same_repository(a: &str, b: &str) -> bool {
    let plain = |url: &str| {
        let url = url.trim().trim_end_matches('/');
        url.strip_suffix(".git").unwrap_or(url).to_string()
    };
    plain(a) == plain(b)
}

/// A helper container that is created but never started, to read the volume through.
async fn park<B: Backend>(backend: &B, mount: Mount) -> Result<String, CoreError> {
    backend.pull(HELPER_IMAGE).await?;
    backend.create(spec(mount, None, vec!["true".into()])).await
}

/// Runs `command` in a helper container with `mount`, as `user`, and removes it once it ended.
/// Returns its exit code and output.
async fn helper<B: Backend>(
    backend: &B,
    mount: Mount,
    user: Option<String>,
    command: Vec<String>,
) -> Result<(i64, String), CoreError> {
    backend.pull(HELPER_IMAGE).await?;
    let mut spec = spec(mount, user, command);
    // A clone into a host folder binds it (SEC-selinux-off-and-no-relabel §3).
    crate::label_off_for_host_binds(backend, &mut spec).await?;
    let container = backend.create(spec).await?;
    let ran = async {
        backend.start(&container).await?;
        let code = backend.wait(&container).await?;
        Ok::<_, CoreError>((code, backend.logs(&container).await?))
    }
    .await;
    let _ = backend.remove(&container).await;
    ran
}

fn spec(mount: Mount, user: Option<String>, command: Vec<String>) -> ContainerSpec {
    ContainerSpec {
        image: HELPER_IMAGE.into(),
        labels: crate::labels::of_helper("clone"),
        env: Vec::new(),
        user,
        working_dir: MOUNTED_AT.into(),
        entrypoint: command,
        mounts: vec![mount],
        userns: None,
        run_args: Default::default(),
        devices: Vec::new(),
        group_add: Vec::new(),
        security_opt: Vec::new(),
    }
}

/// The content of the first file in a tar archive.
pub(crate) fn first_file(archive: &[u8]) -> Result<String, CoreError> {
    let mut entries = tar::Archive::new(archive);
    for entry in entries.entries().map_err(CoreError::Io)? {
        let mut entry = entry.map_err(CoreError::Io)?;
        if entry.header().entry_type().is_file() {
            let mut text = String::new();
            entry.read_to_string(&mut text).map_err(CoreError::Io)?;
            return Ok(text);
        }
    }
    Err(CoreError::Workspace(
        "the engine sent an archive without a file".into(),
    ))
}

/// The user of this process as `uid:gid`, which a helper runs as for a host folder.
pub fn host_user() -> String {
    format!(
        "{}:{}",
        rustix::process::getuid().as_raw(),
        rustix::process::getgid().as_raw()
    )
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-git-urls-cloned-by-helper G-4
    use super::*;

    #[tokio::test]
    async fn a_link_on_the_way_to_a_clones_definition_or_lockfile_is_refused() {
        //! Verifies: SEC-url-sources-read-within-clone
        let backend = crate::fake::FakeBackend::default();
        backend.links.lock().unwrap().insert(
            "/target/demo/.devcontainer".into(),
            "/target/other/.devcontainer".into(),
        );
        let error = read_definition(&backend, "demo").await.unwrap_err();
        assert!(
            error
                .to_string()
                .contains("dc-projects/demo/.devcontainer is a symbolic link"),
            "{error}"
        );
        let error = read_file(&backend, "demo", ".devcontainer/devcontainer-lock.json")
            .await
            .unwrap_err();
        assert!(error.to_string().contains("is a symbolic link"), "{error}");
        // Nothing was downloaded through the link, and a path that climbs out is refused too.
        assert!(backend.downloads.lock().unwrap().is_empty());
        let error = read_file(&backend, "demo", "../other/secret")
            .await
            .unwrap_err();
        assert!(error.to_string().contains("leaves the clone"), "{error}");
    }

    #[test]
    fn a_link_or_a_path_outside_a_clone_in_a_host_folder_is_refused() {
        //! Verifies: SEC-url-sources-read-within-clone
        let root = std::env::temp_dir().join(format!("brood-host-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let clone = root.join("clone");
        std::fs::create_dir_all(clone.join("real")).unwrap();
        std::fs::create_dir_all(root.join("other/.devcontainer")).unwrap();
        std::os::unix::fs::symlink("../other/.devcontainer", clone.join(".devcontainer")).unwrap();
        let file = clone.join(".devcontainer/devcontainer.json");
        let error = refuse_host_links(&clone, &file).unwrap_err();
        assert!(error.to_string().contains("is a symbolic link"), "{error}");
        let error = refuse_host_links(&clone, &clone.join("../other")).unwrap_err();
        assert!(
            error.to_string().contains("lies outside the clone"),
            "{error}"
        );
        refuse_host_links(&clone, &clone.join("real/devcontainer.json")).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_clone_into_a_host_folder_removes_nothing_that_lies_there() {
        let root = std::env::temp_dir().join(format!("brood-into-taken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let url = "https://git.example/team/hello";
        let folder = root.join("hello");
        let work = folder.join("work.txt");
        std::fs::create_dir_all(&folder).unwrap();
        let into = Target::Host(root.clone());

        // A plain folder, and a worktree or a submodule, whose `.git` is a file.
        for other in ["notes.txt", ".git"] {
            std::fs::write(&work, "mine").unwrap();
            std::fs::write(folder.join(other), "gitdir: ../elsewhere").unwrap();
            let backend = crate::fake::FakeBackend::default();
            backend.exits.lock().unwrap().push_back(128);
            let error = clone(&backend, url, &into, "1000:1000", &|_| None)
                .await
                .unwrap_err();
            assert!(error.to_string().contains("move it away"), "{error}");
            assert!(backend.created.lock().unwrap().is_empty());
            assert_eq!(std::fs::read_to_string(&work).unwrap(), "mine");
            std::fs::remove_file(folder.join(other)).unwrap();
        }

        // An empty folder is cloned into, and one that fails says git's reason.
        std::fs::remove_file(&work).unwrap();
        let backend = crate::fake::FakeBackend::default();
        backend.exits.lock().unwrap().push_back(128);
        let error = clone(&backend, url, &into, "1000:1000", &|_| None)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("git could not clone"), "{error}");
        assert!(
            !error.to_string().contains("a part of the clone"),
            "{error}"
        );
        assert!(folder.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_clone_into_a_new_folder_under_a_link_lies_where_host_parent_names_it() {
        //! Verifies: ARC-workspace-paths-and-clone-targets
        // A stand-in for a host whose `/home` is a link to `/var/home`.
        let root = std::env::temp_dir().join(format!("brood-into-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let real = root.join("var-home");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, root.join("home")).unwrap();
        let into = root.join("home/new/src");
        let named = host_parent(&into);
        let real = std::fs::canonicalize(&real).unwrap();
        assert_eq!(named, real.join("new/src"));
        // A `..` after a link in a folder that exists leads where the system follows it.
        std::fs::create_dir_all(root.join("data/x")).unwrap();
        std::fs::create_dir_all(root.join("data/src")).unwrap();
        std::os::unix::fs::symlink(root.join("data/x"), root.join("link")).unwrap();
        assert_eq!(
            host_parent(&root.join("link/../src")),
            std::fs::canonicalize(root.join("data/src")).unwrap()
        );

        let backend = crate::fake::FakeBackend::default();
        let url = "https://git.example/team/hello";
        let cloned = clone(&backend, url, &Target::Host(into), "1000:1000", &|_| None)
            .await
            .unwrap();
        assert_eq!(cloned.folder, Some(named.join("hello")));
        let created = backend.created.lock().unwrap();
        let source = created[0].mounts[0].source.as_deref();
        assert_eq!(source, Some(named.to_str().unwrap()));
        assert!(named.is_dir());
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_clone_into_dots_after_a_link_lies_where_the_link_leads() {
        //! Verifies: ARC-workspace-paths-and-clone-targets
        // `x` links to `data/x`, and `data/new` does not exist yet.
        let root = std::env::temp_dir().join(format!("brood-dots-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data/x")).unwrap();
        std::os::unix::fs::symlink(root.join("data/x"), root.join("x")).unwrap();
        let data = std::fs::canonicalize(root.join("data")).unwrap();
        let into = root.join("x/../new");
        assert_eq!(host_parent(&into), data.join("new"));
        // A `..` in the part that does not exist takes the name before it away.
        assert_eq!(
            host_parent(&root.join("x/../new/a/../b")),
            data.join("new/b")
        );

        // Made where the link leads, and once that folder exists, the same start lies there too.
        let url = "https://git.example/team/hello";
        for made in [false, true] {
            assert_eq!(data.join("new").is_dir(), made);
            let backend = crate::fake::FakeBackend::default();
            let target = Target::Host(into.clone());
            let cloned = clone(&backend, url, &target, "1000:1000", &|_| None)
                .await
                .unwrap();
            assert_eq!(cloned.folder, Some(data.join("new/hello")));
            let created = backend.created.lock().unwrap();
            let source = created[0].mounts[0].source.as_deref();
            assert_eq!(source, Some(data.join("new").to_str().unwrap()));
        }
        assert!(!root.join("new").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn urls_are_told_from_folders() {
        for url in [
            "https://github.com/hivevm/brood.git",
            "ssh://git@host/x/y",
            "git@github.com:hivevm/brood.git",
            "file:///srv/repo",
        ] {
            assert!(is_url(url), "{url}");
        }
        for folder in ["~/src/brood", "/srv/repo", "./a:b", "brood", "C:/x"] {
            assert!(!is_url(folder), "{folder}");
        }
    }

    #[test]
    fn the_name_is_the_last_segment_without_dot_git() {
        for (url, name) in [
            ("https://github.com/hivevm/brood.git", "brood"),
            ("https://github.com/hivevm/brood/", "brood"),
            ("git@github.com:hivevm/nuc-tools.git", "nuc-tools"),
            ("git@host:repo.git", "repo"),
        ] {
            assert_eq!(repo_name(url).unwrap(), name, "{url}");
        }
        assert!(repo_name("https://example.com/").is_err());
        assert!(repo_name("https://example.com/a/.git").is_err());
    }

    #[test]
    fn a_clones_origin_is_read_and_compared_up_to_dot_git() {
        let config = "[core]\n\tbare = false\n[remote \"upstream\"]\n\turl = https://x/u\n\
                      [remote \"origin\"]\n\turl = https://example.com/team/hello.git\n";
        let origin = origin_of(config).unwrap();
        assert_eq!(origin, "https://example.com/team/hello.git");
        assert!(same_repository(&origin, "https://example.com/team/hello/"));
        assert!(!same_repository(
            &origin,
            "https://example.com/other/hello.git"
        ));
        assert_eq!(origin_of("[core]\n"), None);
    }

    /// A repository the test writes, with `config` as its git configuration, and a folder inside
    /// it.
    fn repository(name: &str, config: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("brood-remotes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("src/deep")).unwrap();
        std::fs::write(root.join(".git/config"), config).unwrap();
        (root.clone(), root.join("src/deep"))
    }

    #[test]
    fn a_github_remote_is_found_in_url_or_pushurl_in_each_form() {
        for (config, remote, shown) in [
            (
                "[remote \"origin\"]\n\turl = https://github.com/me/x.git\n",
                "origin",
                "https://github.com/me/x.git",
            ),
            (
                "[remote \"up\"]\n\turl = https://example.com/x\n\tpushurl = ssh://git@github.com/me/x\n",
                "up",
                "ssh://github.com/me/x",
            ),
            (
                "[Remote \"o\"]\n\tURL = \"git@GitHub.com:me/x.git\" # a comment\n",
                "o",
                "git@GitHub.com:me/x.git",
            ),
            (
                "[remote \"t\"] url = https://me:ghp_secret@github.com:443/me/x\n",
                "t",
                "https://github.com:443/me/x",
            ),
            (
                "[remote \"q\"] url = https://github.com/me/x?access_token=secret#f\n",
                "q",
                "https://github.com/me/x",
            ),
        ] {
            let (root, inside) = repository("found", config);
            assert_eq!(
                github_remote(&inside),
                Some((remote.to_string(), shown.to_string())),
                "{config}"
            );
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn no_github_remote_is_found_for_another_host_an_instead_of_or_no_repository() {
        for config in [
            "[remote \"origin\"]\n\turl = https://gitlab.com/me/x\n",
            "[remote \"origin\"]\n\turl = https://github.com.evil.example/me/x\n",
            "[remote \"origin\"]\n\turl = http://github.com/me/x\n",
            "[remote \"origin\"]\n\turl = git://github.com/me/x\n",
            "[remote \"origin\"]\n\turl = gh:me/x\n\
             [url \"https://github.com/\"]\n\tinsteadOf = gh:\n",
            "[core]\n\turl = https://github.com/me/x\n",
            "[remote \"origin\"]\n\t# url = https://github.com/me/x\n",
            "[remote \"origin\"]\n\turl = https://evil.example#@github.com/x\n",
            "[remote \"origin\"]\n\turl = https://evil.example?@github.com/x\n",
            "[remote \"origin\"]\n\turl = https://evil.example\\\\@github.com/x\n",
            "[remote \"origin\"]\n\turl = a/b@github.com:x\n",
        ] {
            let (root, inside) = repository("none", config);
            assert_eq!(github_remote(&inside), None, "{config}");
            let _ = std::fs::remove_dir_all(root);
        }
        let (root, inside) = repository("unreadable", "");
        std::fs::remove_file(root.join(".git/config")).unwrap();
        std::fs::create_dir(root.join(".git/config")).unwrap();
        assert_eq!(github_remote(&inside), None);
        let _ = std::fs::remove_dir_all(root);
        let lone = std::env::temp_dir().join(format!("brood-remotes-lone-{}", std::process::id()));
        std::fs::create_dir_all(&lone).unwrap();
        assert_eq!(github_remote(&lone), None);
        let _ = std::fs::remove_dir_all(lone);
    }

    #[test]
    fn a_folder_is_looked_up_by_its_real_path() {
        let (root, inside) = repository(
            "real-path",
            "[remote \"origin\"]\n\turl = https://github.com/me/x\n",
        );
        // Beside the repository, by a path through it: in no repository.
        let lone = root.with_file_name(format!("brood-remotes-beside-{}", std::process::id()));
        std::fs::create_dir_all(&lone).unwrap();
        let through = inside.join("../../..").join(lone.file_name().unwrap());
        assert_eq!(github_remote(&through), None);
        // A link into the repository is the repository's.
        let link = lone.join("link");
        std::os::unix::fs::symlink(&inside, &link).unwrap();
        assert!(github_remote(&link).is_some());
        let _ = std::fs::remove_dir_all(lone);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_remotes_of_a_linked_worktree_are_those_of_its_repository() {
        let (root, _) = repository(
            "worktree",
            "[remote \"origin\"]\n\turl = https://github.com/me/x\n",
        );
        let linked = root.join(".git/worktrees/w");
        std::fs::create_dir_all(&linked).unwrap();
        std::fs::write(linked.join("commondir"), "../..\n").unwrap();
        let tree = root.join("tree");
        std::fs::create_dir_all(&tree).unwrap();
        std::fs::write(tree.join(".git"), format!("gitdir: {}\n", linked.display())).unwrap();
        assert_eq!(
            github_remote(&tree).map(|(remote, _)| remote),
            Some("origin".into())
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reading_the_remotes_runs_no_hook_or_program_of_the_configuration() {
        let (root, inside) = repository("programs", "");
        let ran = root.join("ran");
        let program = format!("touch {}", ran.display());
        let config = format!(
            "[core]\n\tfsmonitor = {program}\n\tsshCommand = {program}\n\
             [alias]\n\tx = !{program}\n\
             [remote \"origin\"]\n\turl = https://github.com/me/x\n"
        );
        std::fs::write(root.join(".git/config"), config).unwrap();
        let hooks = root.join(".git/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        for hook in ["post-checkout", "pre-commit", "fsmonitor-watchman"] {
            std::fs::write(hooks.join(hook), format!("#!/bin/sh\n{program}\n")).unwrap();
        }
        assert!(github_remote(&inside).is_some());
        assert!(!ran.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_first_file_of_an_archive_is_read() {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(5);
        header.set_cksum();
        builder
            .append_data(&mut header, "devcontainer.json", &b"{ x }"[..])
            .unwrap();
        let archive = builder.into_inner().unwrap();
        assert_eq!(first_file(&archive).unwrap(), "{ x }");
    }
}
