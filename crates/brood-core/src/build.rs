//! The image of a Definition built from its Dockerfile, under a tag hashed from what it is built
//! from (ARC-images-built-from-dockerfile).

use std::collections::HashMap;
use std::io::Read;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use brood_devcontainer::{Build, Definition};
use rustix::fs;
use sha2::{Digest, Sha256};

use crate::aside::Aside;
use crate::phases::{Phase, Progress};
use crate::{Backend, BuildRequest, CoreError, git};

mod ignore;

use ignore::Ignore;

/// The repository of the images Brood builds (§4).
pub(crate) const REPOSITORY: &str = "brood-build";

/// Where a Dockerfile outside the context lies in the archive: a name of Brood's own (§3).
pub(crate) const OUTSIDE: &str = ".brood.Dockerfile";

/// The date of each entry of the archive, 1980-01-01: the same for the same entries, and one the
/// tools that read zip files take, as no date before 1980 is.
const DATED: u64 = 315_532_800;

/// One entry of a build's context: its path, `/`-separated and relative to the context, its mode,
/// and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub path: String,
    pub mode: u32,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Folder,
    File(Vec<u8>),
    /// A symbolic link, by its target.
    Link(String),
}

fn io(path: &Path, e: std::io::Error) -> CoreError {
    CoreError::Workspace(format!("{}: {e}", path.display()))
}

/// The name of `path` as UTF-8, refused where it is none: the archive would carry another name.
fn utf8(name: std::ffi::OsString, path: &Path) -> Result<String, CoreError> {
    name.into_string().map_err(|_| {
        CoreError::Workspace(format!(
            "{} has a name that is no UTF-8, which brood does not send to a build",
            path.display()
        ))
    })
}

/// Opens for reading, follows no link, and does not wait at a pipe.
const NO_LINK: fs::OFlags = fs::OFlags::RDONLY
    .union(fs::OFlags::NOFOLLOW)
    .union(fs::OFlags::NONBLOCK)
    .union(fs::OFlags::CLOEXEC);

/// Opens what lies at `below` in the folder `root`. It opens each part from the one before, so that
/// no link below `root` is followed, whenever it was put there.
fn open_below(root: &Path, below: &Path) -> std::io::Result<OwnedFd> {
    let mut at = OwnedFd::from(std::fs::File::open(root)?);
    for part in below.components() {
        let std::path::Component::Normal(name) = part else {
            return Err(std::io::ErrorKind::InvalidInput.into());
        };
        at = fs::openat(&at, name, NO_LINK, fs::Mode::empty())?;
    }
    Ok(at)
}

/// The bytes of the file at `below` in `root`, opened as `open_below` does.
fn read_below(root: &Path, below: &Path) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::from(open_below(root, below)?).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The entries of the folder that `ignore` keeps, in the order of their paths, each file
/// read only where it is kept. A folder nothing in it is kept is not entered. A symbolic link
/// stays a link; what is neither a folder, a file, nor a link is left out.
///
/// The folder is `below` `root`, and no link on the way from `root` is followed, also not one put
/// there meanwhile: the old container of a rebuild runs on and can write to its clone
/// (SEC-url-sources-read-within-clone §3).
pub(crate) fn read_folder(
    root: &Path,
    below: &Path,
    ignore: &Ignore,
) -> Result<Vec<Entry>, CoreError> {
    let dir = root.join(below);
    let mut entries = Vec::new();
    let mut pending = vec![String::new()];
    while let Some(prefix) = pending.pop() {
        let folder = dir.join(&prefix);
        let failed = |e: rustix::io::Errno| io(&folder, e.into());
        let open = open_below(root, &below.join(&prefix)).map_err(|e| io(&folder, e))?;
        for item in fs::Dir::read_from(&open).map_err(failed)? {
            let item = item.map_err(failed)?;
            let name = item.file_name();
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            let written = std::ffi::OsStr::from_bytes(name.to_bytes()).to_os_string();
            let path = folder.join(&written);
            let failed = |e: rustix::io::Errno| io(&path, e.into());
            let relative = format!("{prefix}{}", utf8(written, &path)?);
            let meta = fs::statat(&open, name, fs::AtFlags::SYMLINK_NOFOLLOW).map_err(failed)?;
            let of = fs::FileType::from_raw_mode(meta.st_mode);
            #[allow(clippy::unnecessary_cast)] // Its width is the host's.
            let mode = meta.st_mode as u32 & 0o7777;
            let kept = ignore.keeps(&relative);
            let kind = if of.is_dir() {
                if ignore.may_keep_under(&relative) {
                    pending.push(format!("{relative}/"));
                }
                Kind::Folder
            } else if !kept {
                continue;
            } else if of.is_file() {
                let file = fs::openat(&open, name, NO_LINK, fs::Mode::empty()).map_err(failed)?;
                let mut bytes = Vec::new();
                let read = std::fs::File::from(file).read_to_end(&mut bytes);
                read.map_err(|e| io(&path, e))?;
                Kind::File(bytes)
            } else if of.is_symlink() {
                let target = fs::readlinkat(&open, name, Vec::new()).map_err(failed)?;
                let target = std::ffi::OsStr::from_bytes(target.to_bytes());
                Kind::Link(utf8(target.to_os_string(), &path)?)
            } else {
                continue;
            };
            if kept {
                entries.push(Entry {
                    path: relative,
                    mode,
                    kind,
                });
            }
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

/// The path of an entry of the engine's archive of a folder, without the folder's own name,
/// which comes first; `None` for the folder itself.
fn below<R: Read>(item: &tar::Entry<'_, R>) -> Result<Option<String>, CoreError> {
    let bytes = item.path_bytes();
    let path = std::str::from_utf8(&bytes).map_err(|_| {
        CoreError::Workspace(format!(
            "{} has a name that is no UTF-8, which brood does not send to a build",
            String::from_utf8_lossy(&bytes)
        ))
    })?;
    Ok(path
        .trim_end_matches('/')
        .split_once('/')
        .map(|(_, below)| below.to_string()))
}

/// The entries of `archive`, the engine's archive of a folder as it comes, that `ignore` keeps,
/// in the order of their paths. An entry left out is passed over and its bytes are not kept. A
/// hard link takes the bytes of the file it names, which must be kept too.
pub(crate) fn read_archive(archive: impl Read, ignore: &Ignore) -> Result<Vec<Entry>, CoreError> {
    let mut entries: Vec<Entry> = Vec::new();
    // Where each kept file lies in `entries`, and the files left out, for the hard links.
    let mut kept_at: HashMap<String, usize> = HashMap::new();
    let mut left_out = std::collections::HashSet::new();
    let mut tar = tar::Archive::new(archive);
    for item in tar.entries().map_err(CoreError::Io)? {
        let mut item = item.map_err(CoreError::Io)?;
        let Some(relative) = below(&item)? else {
            continue;
        };
        let kind = item.header().entry_type();
        if relative == ignore::FILE && kind != tar::EntryType::Regular {
            return Err(link_refused(ignore::FILE));
        }
        if !ignore.keeps(&relative) {
            left_out.insert(relative);
            continue;
        }
        let mode = item.header().mode().map_err(CoreError::Io)? & 0o7777;
        let kind = match kind {
            tar::EntryType::Directory => Kind::Folder,
            tar::EntryType::Regular => {
                let mut bytes = Vec::new();
                item.read_to_end(&mut bytes).map_err(CoreError::Io)?;
                kept_at.insert(relative.clone(), entries.len());
                Kind::File(bytes)
            }
            tar::EntryType::Link => {
                let name = item
                    .link_name_bytes()
                    .map(|n| String::from_utf8_lossy(&n).into_owned())
                    .unwrap_or_default();
                let named = name
                    .trim_end_matches('/')
                    .split_once('/')
                    .map(|(_, b)| b.to_string())
                    .unwrap_or_default();
                match kept_at.get(&named).map(|at| &entries[*at].kind) {
                    Some(Kind::File(bytes)) => Kind::File(bytes.clone()),
                    _ if left_out.contains(&named) => {
                        return Err(CoreError::Workspace(format!(
                            "{relative} is a hard link to {named}, which .dockerignore leaves out; \
                             leave out both, or keep both"
                        )));
                    }
                    _ => {
                        return Err(CoreError::Workspace(format!(
                            "{relative} is a hard link to {named}, which the archive does not hold"
                        )));
                    }
                }
            }
            tar::EntryType::Symlink => Kind::Link(
                item.link_name()
                    .map_err(CoreError::Io)?
                    .map(|l| l.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            _ => continue,
        };
        entries.push(Entry {
            path: relative,
            mode,
            kind,
        });
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

/// The refusal of `name`, a symbolic link where Brood reads a file of its own.
fn link_refused(name: &str) -> CoreError {
    CoreError::Workspace(format!(
        "{name} of the build is a symbolic link, which brood does not follow for a Definition \
         from a Git URL; make it a file"
    ))
}

/// The tar archive of `entries`, the same bytes for the same entries: owned by root, of one date.
pub(crate) fn archive(entries: &[Entry]) -> Result<Vec<u8>, CoreError> {
    let mut tar = tar::Builder::new(Vec::new());
    for entry in entries {
        let mut header = tar::Header::new_gnu();
        header.set_mode(entry.mode);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(DATED);
        match &entry.kind {
            Kind::Folder => {
                header.set_entry_type(tar::EntryType::Directory);
                header.set_size(0);
                tar.append_data(&mut header, format!("{}/", entry.path), std::io::empty())
            }
            Kind::File(bytes) => {
                header.set_entry_type(tar::EntryType::Regular);
                header.set_size(bytes.len() as u64);
                tar.append_data(&mut header, &entry.path, bytes.as_slice())
            }
            Kind::Link(target) => {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_size(0);
                tar.append_link(&mut header, &entry.path, target)
            }
        }
        .map_err(CoreError::Io)?;
    }
    tar.into_inner().map_err(CoreError::Io)
}

/// The tag of the image `request` builds from `entries`: the SHA-256 over the Dockerfile's path,
/// the entries' paths, modes, and contents in order, the arguments, and the target (§4).
pub(crate) fn tag(request: &BuildRequest, entries: &[Entry]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"dockerfile\0");
    hash.update(request.dockerfile.as_bytes());
    for entry in entries {
        hash.update(b"\0entry\0");
        hash.update(entry.path.as_bytes());
        hash.update(format!("\0{:o}\0", entry.mode).as_bytes());
        match &entry.kind {
            Kind::Folder => hash.update(b"folder"),
            Kind::File(bytes) => {
                hash.update(format!("file {}\0", bytes.len()).as_bytes());
                hash.update(bytes);
            }
            Kind::Link(target) => {
                hash.update(b"link\0");
                hash.update(target.as_bytes());
            }
        }
    }
    for (name, value) in &request.args {
        hash.update(format!("\0arg\0{}\0{name}\0{}\0", name.len(), value.len()).as_bytes());
        hash.update(value.as_bytes());
    }
    if let Some(target) = &request.target {
        hash.update(b"\0target\0");
        hash.update(target.as_bytes());
    }
    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    format!("{REPOSITORY}:{hex}")
}

/// Where the context and the Dockerfile may lie (§2, §3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Bounds {
    /// Anywhere on the host: the user's own folder.
    Host,
    /// In the host folder a Git URL was cloned into, symbolic links resolved: a Definition from a
    /// URL reads no other folder of the host into a build.
    Folder(PathBuf),
    /// In the clone `name` in the volume, with the container that runs on and can write to it.
    Clone(String, Option<String>),
}

/// `folder` resolved, and the way from it to `path`, refused where that lies outside.
fn within(path: &Path, folder: &Path, what: &str) -> Result<(PathBuf, PathBuf), CoreError> {
    let resolved = std::fs::canonicalize(path).map_err(|e| io(path, e))?;
    let folder = std::fs::canonicalize(folder).map_err(|e| io(folder, e))?;
    match resolved.strip_prefix(&folder) {
        Ok(below) => Ok((folder.clone(), below.to_path_buf())),
        Err(_) => Err(CoreError::Workspace(format!(
            "{what} {} lies outside the clone {}",
            path.display(),
            folder.display()
        ))),
    }
}

/// The path in the clone `name` of `path`, a path under the volume's name, refused where it
/// lies outside the clone.
fn in_clone(path: &Path, name: &str, what: &str) -> Result<String, CoreError> {
    let text = path.to_string_lossy();
    let clone = format!("{}/{name}", git::VOLUME);
    match text.strip_prefix(&clone) {
        Some("") => Ok(String::new()),
        Some(rest) if rest.starts_with('/') => Ok(rest[1..].to_string()),
        _ => Err(CoreError::Workspace(format!(
            "{what} {text} lies outside the clone {clone}"
        ))),
    }
}

/// The context's entries of `build` that its `.dockerignore` keeps, the Dockerfile at
/// `dockerfile` among them where it lies inside.
async fn entries<B: Backend>(
    backend: &B,
    build: &Build,
    bounds: &Bounds,
    dockerfile: Option<&str>,
) -> Result<Vec<Entry>, CoreError> {
    let dockerfile = dockerfile.map(String::from);
    let blocking = |e: tokio::task::JoinError| {
        CoreError::Workspace(format!("reading the build's context: {e}"))
    };
    if let Bounds::Clone(name, _) = bounds {
        let path = in_clone(&build.context, name, "the build's context")?;
        // The `.dockerignore` first, through the same check, then the context as the engine
        // sends it, what is left out passed over as it comes.
        let file = if path.is_empty() {
            ignore::FILE.to_string()
        } else {
            format!("{path}/{}", ignore::FILE)
        };
        let text = git::read_file(backend, name, &file)
            .await?
            .unwrap_or_default();
        let ignore = Ignore::parse(&text).keeping(dockerfile);
        let read = |archive: crate::Archive| async move {
            let archive = tokio_util::io::SyncIoBridge::new(archive);
            tokio::task::spawn_blocking(move || read_archive(archive, &ignore))
                .await
                .map_err(blocking)?
        };
        return git::stream_from_clone(backend, name, &path, read)
            .await?
            .ok_or_else(|| {
                CoreError::Workspace(format!(
                    "the build's context {} is missing",
                    build.context.display()
                ))
            });
    }
    let (root, below) = match bounds {
        Bounds::Folder(folder) => {
            git::refuse_host_links(folder, &build.context)?;
            within(&build.context, folder, "the build's context")?
        }
        _ => (build.context.clone(), PathBuf::new()),
    };
    let bounded = matches!(bounds, Bounds::Folder(_));
    tokio::task::spawn_blocking(move || {
        let file = below.join(ignore::FILE);
        let text = if bounded {
            match read_below(&root, &file) {
                Err(e) if e.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error()) => {
                    return Err(link_refused(ignore::FILE));
                }
                read => read.ok().and_then(|bytes| String::from_utf8(bytes).ok()),
            }
        } else {
            std::fs::read_to_string(root.join(&file)).ok()
        };
        let ignore = Ignore::parse(&text.unwrap_or_default()).keeping(dockerfile);
        read_folder(&root, &below, &ignore)
    })
    .await
    .map_err(blocking)?
}

/// The bytes of the Dockerfile of `build`, where it lies outside the context.
async fn dockerfile_outside<B: Backend>(
    backend: &B,
    build: &Build,
    bounds: &Bounds,
) -> Result<Vec<u8>, CoreError> {
    let missing =
        || CoreError::Workspace(format!("no Dockerfile at {}", build.dockerfile.display()));
    match bounds {
        Bounds::Clone(name, _) => {
            let path = in_clone(&build.dockerfile, name, "the Dockerfile")?;
            let archive = git::download_from_clone(backend, name, &path)
                .await?
                .ok_or_else(missing)?;
            Ok(git::first_file(&archive)?.into_bytes())
        }
        Bounds::Folder(folder) => {
            git::refuse_host_links(folder, &build.dockerfile)?;
            let (root, below) =
                within(&build.dockerfile, folder, "the Dockerfile").map_err(|e| {
                    if build.dockerfile.exists() {
                        e
                    } else {
                        missing()
                    }
                })?;
            read_below(&root, &below).map_err(|_| missing())
        }
        Bounds::Host => std::fs::read(&build.dockerfile).map_err(|_| missing()),
    }
}

/// Pauses `writer`, the old container of a rebuild, so that nobody in it changes the clone between
/// a check and what relies on it.
pub(crate) async fn hold_still<B: Backend>(backend: &B, writer: &str) -> Result<(), CoreError> {
    backend.pause(writer).await.map_err(|e| {
        CoreError::Workspace(format!(
            "brood reads the clone only while the old container holds still, and the engine \
             cannot pause it ({e}); stop the Workspace with `brood stop`, then rebuild it"
        ))
    })
}

/// The tag of the image the Definition's Dockerfile builds, built where the engine lacks it,
/// its output reported to `progress` (§2 to §5). `bounds` says where its files may lie. With
/// `aside`, an image built before stands aside there, and it is built anew.
pub(crate) async fn image<B: Backend>(
    backend: &B,
    definition: &Definition,
    bounds: &Bounds,
    aside: Option<&Aside>,
    progress: Progress<'_>,
) -> Result<String, CoreError> {
    let build = definition
        .build
        .as_ref()
        .ok_or_else(|| CoreError::Workspace("the Definition names no build".into()))?;
    let inside = build
        .dockerfile
        .strip_prefix(&build.context)
        .ok()
        .map(|p| p.to_string_lossy().into_owned());
    // The engine follows a link in the volume into another clone, so nobody may put one there
    // between the check and the read (SEC-url-sources-read-within-clone §3).
    let writer = match bounds {
        Bounds::Clone(_, writer) => writer.as_deref(),
        _ => None,
    };
    if let Some(writer) = writer {
        hold_still(backend, writer).await?;
    }
    let read = async {
        let entries = entries(backend, build, bounds, inside.as_deref()).await?;
        let outside = match inside {
            Some(_) => None,
            None => Some(dockerfile_outside(backend, build, bounds).await?),
        };
        Ok::<_, CoreError>((entries, outside))
    }
    .await;
    if let Some(writer) = writer {
        backend.unpause(writer).await?;
    }
    let (mut entries, outside) = read?;
    let dockerfile = match inside {
        Some(path) => path,
        None => {
            if entries.iter().any(|e| e.path == OUTSIDE) {
                return Err(CoreError::Workspace(format!(
                    "the build's context holds {OUTSIDE}, the name brood gives a Dockerfile \
                     outside the context; rename it, or move the Dockerfile into the context"
                )));
            }
            let bytes = outside.unwrap_or_default();
            entries.push(Entry {
                path: OUTSIDE.into(),
                mode: 0o644,
                kind: Kind::File(bytes),
            });
            // The engine reads it as the Dockerfile, and copies it nowhere, as Docker's own
            // client has it.
            ignore::leave_out(&mut entries, OUTSIDE);
            entries.sort_by(|a, b| a.path.cmp(&b.path));
            OUTSIDE.to_string()
        }
    };
    // A link the builder follows within the context counts as the Dockerfile too, where the
    // Definition is the user's own; an engine may follow it out of the context.
    let found = entries.iter().find(|e| e.path == dockerfile);
    if matches!(
        found,
        Some(Entry {
            kind: Kind::Link(_),
            ..
        })
    ) && *bounds != Bounds::Host
    {
        return Err(link_refused("the Dockerfile"));
    }
    if found.is_none_or(|e| matches!(e.kind, Kind::Folder)) {
        return Err(CoreError::Workspace(format!(
            "no Dockerfile at {}",
            build.dockerfile.display()
        )));
    }
    let mut request = BuildRequest {
        dockerfile,
        args: build.args.clone(),
        target: build.target.clone(),
        anew: aside.is_some(),
        ..Default::default()
    };
    request.tag = tag(&request, &entries);
    if backend.image(&request.tag).await?.is_some() {
        match aside {
            None => return Ok(request.tag),
            Some(aside) => aside.set(backend, &request.tag).await?,
        }
    }
    progress(Phase::Building(build.dockerfile.display().to_string()));
    let output = |text: String| progress(Phase::Output(text));
    backend.build(archive(&entries)?, &request, &output).await?;
    Ok(request.tag)
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-images-built-from-dockerfile G-21 SEC-url-sources-read-within-clone
    use super::*;
    use crate::fake::FakeBackend;
    use crate::phases::Outcome;
    use crate::workspace::{plan, up_with};
    use std::path::PathBuf;

    /// A source folder `<tmp>/<case>/alpha` with `files` under `.devcontainer/`.
    fn source(case: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("brood-build-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("alpha/.devcontainer");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        std::fs::canonicalize(root.join("alpha")).unwrap()
    }

    const BUILD: &str = r#"{ "build": { "dockerfile": "Dockerfile" } }"#;

    /// A HOME of the tests' own, where the host's logins lie, and an `XDG_DATA_HOME` of each
    /// test's own, by the name of its thread, for the folders of Claude Code's data.
    fn no_env(name: &str) -> Option<String> {
        let temp = std::env::temp_dir();
        match name {
            "HOME" => Some(temp.join(format!("brood-build-home-{}", std::process::id()))),
            "XDG_DATA_HOME" => {
                let test = std::thread::current()
                    .name()
                    .unwrap_or("main")
                    .replace("::", "-");
                Some(temp.join(format!("brood-build-data-{}/{test}", std::process::id())))
            }
            _ => None,
        }
        .map(|path| path.display().to_string())
    }

    #[tokio::test]
    async fn up_builds_the_dockerfile_and_starts_the_workspace_from_its_tag() {
        let folder = source(
            "up",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM debian\n"),
            ],
        );
        let backend = FakeBackend::default();
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        let up = up_with(&backend, plan(&folder, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        assert_eq!(up.outcome, Outcome::Created);
        let builds = backend.builds.lock().unwrap();
        let (archive, request) = &builds[0];
        let tag = &request.tag;
        assert_eq!(request.dockerfile, "Dockerfile");
        assert!(tag.starts_with("brood-build:"), "{tag}");
        // The context is the Definition's folder, sent whole.
        let sent: Vec<String> = read_archive_flat(archive);
        assert_eq!(sent, ["Dockerfile", "devcontainer.json"]);
        assert_eq!(&backend.created.lock().unwrap()[0].image, tag);
        // Nothing is pulled but the image that writes the volume of git's configuration
        // (SEC-git-config-in-a-volume §8).
        let writer = format!("pull {}", crate::git::HELPER_IMAGE);
        assert!(
            !backend
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.starts_with("pull") && *c != writer)
        );
        assert_eq!(
            *phases.lock().unwrap(),
            [
                "logins-by-remote",
                "claude-data",
                "building",
                "output",
                "creating",
                "starting"
            ]
        );
    }

    /// The paths of an archive `archive` made, which has no folder of its own on top.
    fn read_archive_flat(bytes: &[u8]) -> Vec<String> {
        let mut tar = tar::Archive::new(bytes);
        tar.entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().display().to_string())
            .collect()
    }

    #[tokio::test]
    async fn the_same_inputs_build_once_and_a_change_builds_a_new_tag() {
        let folder = source(
            "again",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM debian\n"),
            ],
        );
        let backend = FakeBackend::default();
        let definition = plan(&folder, &no_env).unwrap().definition;
        let first = image(&backend, &definition, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        let again = image(&backend, &definition, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        assert_eq!(first, again);
        assert_eq!(backend.builds.lock().unwrap().len(), 1);

        std::fs::write(folder.join(".devcontainer/Dockerfile"), "FROM alpine\n").unwrap();
        let changed = image(&backend, &definition, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        assert_ne!(changed, first);
        std::fs::write(folder.join(".devcontainer/extra.sh"), "true\n").unwrap();
        let added = image(&backend, &definition, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        assert_ne!(added, changed);
        assert_eq!(backend.builds.lock().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn a_failed_build_ends_with_the_builders_message_and_writes_no_tag() {
        let folder = source(
            "fails",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM nowhere\n"),
            ],
        );
        let backend = FakeBackend {
            build_fails: Some("pull access denied for nowhere".into()),
            ..Default::default()
        };
        let error = up_with(&backend, plan(&folder, &no_env).unwrap(), &|_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("pull access denied for nowhere"), "{error}");
        assert!(backend.images.lock().unwrap().is_empty());
        assert!(backend.created.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_missing_dockerfile_is_named_inside_the_context_or_outside() {
        let missing = source("missing", &[("devcontainer.json", BUILD)]);
        let definition = plan(&missing, &no_env).unwrap().definition;
        let error = image(
            &FakeBackend::default(),
            &definition,
            &Bounds::Host,
            None,
            &|_| {},
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("no Dockerfile at"), "{error}");

        let outside = source(
            "outside",
            &[(
                "devcontainer.json",
                r#"{ "build": { "dockerfile": "../Dockerfile", "context": "." } }"#,
            )],
        );
        let definition = plan(&outside, &no_env).unwrap().definition;
        let error = image(
            &FakeBackend::default(),
            &definition,
            &Bounds::Host,
            None,
            &|_| {},
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("no Dockerfile at"), "{error}");
    }

    #[tokio::test]
    async fn the_arguments_the_target_and_a_dockerfile_outside_the_context_reach_the_build() {
        let folder = source(
            "args",
            &[(
                "devcontainer.json",
                r#"{ "build": { "dockerfile": "../Dockerfile", "context": ".",
                                "args": { "GREETING": "hi-${localEnv:HOME}" },
                                "target": "wanted" } }"#,
            )],
        );
        std::fs::write(folder.join("Dockerfile"), "FROM debian AS wanted\n").unwrap();
        let backend = FakeBackend::default();
        let definition = plan(&folder, &no_env).unwrap().definition;
        let first = image(&backend, &definition, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        let (sent, request) = backend.builds.lock().unwrap()[0].clone();
        assert_eq!(request.dockerfile, OUTSIDE);
        assert_eq!(request.target.as_deref(), Some("wanted"));
        assert_eq!(
            request.args["GREETING"],
            format!("hi-{}", no_env("HOME").unwrap())
        );
        // The engine reads it as the Dockerfile, and copies it nowhere.
        assert_eq!(
            read_archive_flat(&sent),
            [OUTSIDE, ".dockerignore", "devcontainer.json"]
        );

        // A change of an argument or of the target alone builds a new tag.
        let mut other = definition.clone();
        other
            .build
            .as_mut()
            .unwrap()
            .args
            .insert("GREETING".into(), "ho".into());
        let by_arg = image(&backend, &other, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        other.build.as_mut().unwrap().target = Some("base".into());
        let by_target = image(&backend, &other, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        assert!(first != by_arg && by_arg != by_target && first != by_target);
    }

    #[tokio::test]
    async fn what_the_dockerignore_leaves_out_is_neither_sent_nor_counted() {
        let folder = source(
            "ignore",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM debian\n"),
                (".dockerignore", "cache\n*.log\n!keep.log\n"),
                ("keep.log", "kept\n"),
                ("noise.log", "left out\n"),
            ],
        );
        std::fs::create_dir_all(folder.join(".devcontainer/cache")).unwrap();
        std::fs::write(folder.join(".devcontainer/cache/blob"), "1").unwrap();
        let backend = FakeBackend::default();
        let definition = plan(&folder, &no_env).unwrap().definition;
        let first = image(&backend, &definition, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        let sent = backend.builds.lock().unwrap()[0].0.clone();
        assert_eq!(
            read_archive_flat(&sent),
            [
                ".dockerignore",
                "Dockerfile",
                "devcontainer.json",
                "keep.log"
            ]
        );
        // A change in what is left out builds nothing new.
        std::fs::write(folder.join(".devcontainer/cache/blob"), "2").unwrap();
        std::fs::write(folder.join(".devcontainer/noise.log"), "more\n").unwrap();
        let again = image(&backend, &definition, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        assert_eq!(again, first);
        assert_eq!(backend.builds.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_context_of_a_clone_in_the_volume_comes_through_the_engine() {
        let entries = vec![
            Entry {
                path: "Dockerfile".into(),
                mode: 0o644,
                kind: Kind::File(b"FROM debian\n".to_vec()),
            },
            Entry {
                path: "bin".into(),
                mode: 0o755,
                kind: Kind::Folder,
            },
            Entry {
                path: "bin/run".into(),
                mode: 0o755,
                kind: Kind::Link("../Dockerfile".into()),
            },
        ];
        // The engine's archive names the folder itself first.
        let mut held = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Directory);
        header.set_mode(0o755);
        header.set_size(0);
        held.append_data(&mut header, ".devcontainer/", std::io::empty())
            .unwrap();
        let inner = archive(&entries).unwrap();
        let mut inner = tar::Archive::new(inner.as_slice());
        for item in inner.entries().unwrap() {
            let mut item = item.unwrap();
            let mut header = item.header().clone();
            let path = format!(".devcontainer/{}", item.path().unwrap().display());
            if header.entry_type() == tar::EntryType::Symlink {
                let target = item.link_name().unwrap().unwrap().into_owned();
                held.append_link(&mut header, path, target).unwrap();
            } else {
                held.append_data(&mut header, path, &mut item).unwrap();
            }
        }
        let backend = FakeBackend::default();
        backend.files.lock().unwrap().insert(
            "/target/alpha/.devcontainer".into(),
            held.into_inner().unwrap(),
        );
        let definition = Definition {
            build: Some(Build {
                dockerfile: "dc-projects/alpha/.devcontainer/Dockerfile".into(),
                context: "dc-projects/alpha/.devcontainer".into(),
                ..Default::default()
            }),
            ..plan(&source("volume", &[("devcontainer.json", BUILD)]), &no_env)
                .unwrap()
                .definition
        };
        let alpha = Bounds::Clone("alpha".into(), None);
        let tag_built = image(&backend, &definition, &alpha, None, &|_| {})
            .await
            .unwrap();
        let request = BuildRequest {
            dockerfile: "Dockerfile".into(),
            ..Default::default()
        };
        assert_eq!(tag_built, tag(&request, &entries));
        let sent = backend.builds.lock().unwrap()[0].0.clone();
        assert_eq!(read_archive_flat(&sent), ["Dockerfile", "bin/", "bin/run"]);

        // A context above the clone is refused.
        let above = Definition {
            build: Some(Build {
                dockerfile: "dc-projects/Dockerfile".into(),
                context: "dc-projects".into(),
                ..Default::default()
            }),
            ..definition.clone()
        };
        let error = image(&backend, &above, &alpha, None, &|_| {})
            .await
            .unwrap_err();
        assert!(error.to_string().contains("outside the clone"), "{error}");

        // Beside a container that can write to the clone, it is read while that one holds still,
        // which goes on also where the read fails.
        let written = Bounds::Clone("alpha".into(), Some("old".into()));
        for (definition, works) in [(&definition, true), (&above, false)] {
            backend.calls.lock().unwrap().clear();
            let built = image(&backend, definition, &written, None, &|_| {}).await;
            assert_eq!(built.is_ok(), works);
            let calls = backend.calls.lock().unwrap().clone();
            let at = |call: &str| calls.iter().position(|c| c == call).unwrap();
            assert_eq!(at("pause old"), 0);
            assert!(calls[at("unpause old")..].iter().all(|c| c != "create"));
            assert_eq!(calls.contains(&"create".to_string()), works, "{calls:?}");
        }
        let backend = FakeBackend {
            pause_fails: Some("no freezer".into()),
            ..backend
        };
        backend.calls.lock().unwrap().clear();
        let error = image(&backend, &definition, &written, None, &|_| {})
            .await
            .unwrap_err();
        assert!(error.to_string().contains("brood stop"), "{error}");
        assert_eq!(*backend.calls.lock().unwrap(), ["pause old"]);
    }

    #[tokio::test]
    async fn a_feature_installs_on_top_of_the_built_image() {
        let folder = source(
            "feature",
            &[
                (
                    "devcontainer.json",
                    r#"{ "build": { "dockerfile": "Dockerfile" },
                         "features": { "ghcr.io/devcontainers/features/github-cli:1": {} } }"#,
                ),
                ("Dockerfile", "FROM debian\n"),
            ],
        );
        let digest = format!("sha256:{}", "ab".repeat(32));
        let backend = FakeBackend {
            log: format!("{digest}\n"),
            ..Default::default()
        };
        let mut metadata = tar::Builder::new(Vec::new());
        let text = br#"{ "id": "github-cli" }"#;
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_cksum();
        metadata
            .append_data(&mut header, "devcontainer-feature.json", &text[..])
            .unwrap();
        backend.files.lock().unwrap().insert(
            format!("/features/{}/devcontainer-feature.json", "ab".repeat(32)),
            metadata.into_inner().unwrap(),
        );
        up_with(&backend, plan(&folder, &no_env).unwrap(), &|_| {})
            .await
            .unwrap();
        let built = backend.builds.lock().unwrap()[0].1.tag.clone();
        let created = backend.created.lock().unwrap();
        // The container that installs the Feature runs the built image, and the Workspace the
        // derived one.
        assert!(created.iter().any(|c| c.image == built), "{created:?}");
        let workspace = created.last().unwrap();
        assert!(
            workspace.image.starts_with("brood-features:"),
            "{}",
            workspace.image
        );
    }

    #[tokio::test]
    async fn a_clone_sends_nothing_outside_itself_into_a_build() {
        let alpha = Bounds::Clone("alpha".into(), None);
        let built = |context: &str, dockerfile: &str| Definition {
            build: Some(Build {
                dockerfile: dockerfile.into(),
                context: context.into(),
                ..Default::default()
            }),
            ..plan(&source("bounds", &[("devcontainer.json", BUILD)]), &no_env)
                .unwrap()
                .definition
        };
        // Another clone in the volume is refused by its path.
        let other = built("dc-projects/other", "dc-projects/other/Dockerfile");
        let error = image(&FakeBackend::default(), &other, &alpha, None, &|_| {})
            .await
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("outside the clone dc-projects/alpha"),
            "{error}"
        );
        let prefix = built("dc-projects/alphabet", "dc-projects/alphabet/Dockerfile");
        assert!(
            image(&FakeBackend::default(), &prefix, &alpha, None, &|_| {})
                .await
                .is_err()
        );

        // A symbolic link on the way, which the engine would follow, is refused.
        let backend = FakeBackend::default();
        backend
            .links
            .lock()
            .unwrap()
            .insert("/target/alpha/ctx".into(), "/target/other".into());
        let linked = built("dc-projects/alpha/ctx", "dc-projects/alpha/ctx/Dockerfile");
        let error = image(&backend, &linked, &alpha, None, &|_| {})
            .await
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("dc-projects/alpha/ctx is a symbolic link"),
            "{error}"
        );
        assert!(backend.downloads.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_host_clone_of_a_url_sends_nothing_outside_its_folder() {
        let folder = source(
            "url-bounds",
            &[(
                "devcontainer.json",
                r#"{ "build": { "dockerfile": "Dockerfile", "context": "../.." } }"#,
            )],
        );
        let definition = plan(&folder, &no_env).unwrap().definition;
        let error = image(
            &FakeBackend::default(),
            &definition,
            &Bounds::Folder(folder.clone()),
            None,
            &|_| {},
        )
        .await
        .unwrap_err();
        assert!(
            error.to_string().contains("lies outside the clone"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn a_url_clones_context_or_outside_dockerfile_reached_through_a_link_is_refused() {
        let folder = source(
            "url-ctx-link",
            &[(
                "devcontainer.json",
                r#"{ "build": { "dockerfile": "../Dockerfile", "context": "ctx" } }"#,
            )],
        );
        let dir = folder.join(".devcontainer");
        std::fs::create_dir_all(dir.join("real")).unwrap();
        std::os::unix::fs::symlink("real", dir.join("ctx")).unwrap();
        std::fs::write(folder.join("Dockerfile"), "FROM debian\n").unwrap();
        let definition = plan(&folder, &no_env).unwrap().definition;
        let bounds = Bounds::Folder(folder.clone());
        let error = image(&FakeBackend::default(), &definition, &bounds, None, &|_| {})
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains("ctx is a symbolic link"),
            "{error}"
        );

        // The context a folder, the Dockerfile outside it a link.
        std::fs::remove_file(dir.join("ctx")).unwrap();
        std::fs::create_dir_all(dir.join("ctx")).unwrap();
        std::fs::remove_file(folder.join("Dockerfile")).unwrap();
        std::fs::write(dir.join("real/Dockerfile"), "FROM debian\n").unwrap();
        std::os::unix::fs::symlink(".devcontainer/real/Dockerfile", folder.join("Dockerfile"))
            .unwrap();
        let error = image(&FakeBackend::default(), &definition, &bounds, None, &|_| {})
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains("Dockerfile is a symbolic link"),
            "{error}"
        );
        // The user's own folder may link either.
        image(
            &FakeBackend::default(),
            &definition,
            &Bounds::Host,
            None,
            &|_| {},
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn a_dockerfile_that_links_within_the_context_is_sent_as_a_link() {
        let folder = source(
            "linked",
            &[
                ("devcontainer.json", BUILD),
                ("real.Dockerfile", "FROM debian\n"),
            ],
        );
        std::os::unix::fs::symlink("real.Dockerfile", folder.join(".devcontainer/Dockerfile"))
            .unwrap();
        let backend = FakeBackend::default();
        let definition = plan(&folder, &no_env).unwrap().definition;
        image(&backend, &definition, &Bounds::Host, None, &|_| {})
            .await
            .unwrap();
        assert_eq!(backend.builds.lock().unwrap()[0].1.dockerfile, "Dockerfile");
    }

    #[tokio::test]
    async fn a_context_that_holds_broods_own_name_is_refused_with_an_outside_dockerfile() {
        let folder = source(
            "clash",
            &[
                (
                    "devcontainer.json",
                    r#"{ "build": { "dockerfile": "../Dockerfile", "context": "." } }"#,
                ),
                (OUTSIDE, "mine\n"),
            ],
        );
        std::fs::write(folder.join("Dockerfile"), "FROM debian\n").unwrap();
        let definition = plan(&folder, &no_env).unwrap().definition;
        let error = image(
            &FakeBackend::default(),
            &definition,
            &Bounds::Host,
            None,
            &|_| {},
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("rename it"), "{error}");
    }

    #[test]
    fn the_engines_archive_keeps_a_hard_link_and_its_ignore_file_applies() {
        let mut held = tar::Builder::new(Vec::new());
        let mut add = |path: &str, kind: tar::EntryType, body: &[u8], link: Option<&str>| {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(kind);
            header.set_mode(0o644);
            header.set_size(body.len() as u64);
            match link {
                Some(target) => held.append_link(&mut header, path, target).unwrap(),
                None => held.append_data(&mut header, path, body).unwrap(),
            }
        };
        add("ctx/", tar::EntryType::Directory, b"", None);
        add("ctx/a", tar::EntryType::Regular, b"same", None);
        add("ctx/b", tar::EntryType::Link, b"", Some("ctx/a"));
        add("ctx/big", tar::EntryType::Regular, b"left out", None);
        add("ctx/.dockerignore", tar::EntryType::Regular, b"big\n", None);
        let bytes = held.into_inner().unwrap();
        let entries = read_archive(bytes.as_slice(), &Ignore::parse("big\n")).unwrap();
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, [".dockerignore", "a", "b"]);
        assert_eq!(entries[2].kind, Kind::File(b"same".to_vec()));
    }

    #[test]
    fn a_hard_link_to_a_file_left_out_and_a_linked_ignore_file_are_refused() {
        let held = |files: &[(&str, tar::EntryType, &[u8], Option<&str>)]| {
            let mut held = tar::Builder::new(Vec::new());
            for (path, kind, body, link) in files {
                let mut header = tar::Header::new_gnu();
                header.set_entry_type(*kind);
                header.set_mode(0o644);
                header.set_size(body.len() as u64);
                match link {
                    Some(target) => held.append_link(&mut header, path, target).unwrap(),
                    None => held.append_data(&mut header, path, *body).unwrap(),
                }
            }
            held.into_inner().unwrap()
        };
        use tar::EntryType::{Link, Regular, Symlink};
        let bytes = held(&[
            ("ctx/a", Regular, b"same", None),
            ("ctx/b", Link, b"", Some("ctx/a")),
            ("ctx/.dockerignore", Regular, b"a\n", None),
        ]);
        // The bytes of what is left out are never kept, so a link to it is named, not dropped.
        let error = read_archive(bytes.as_slice(), &Ignore::parse("a\n")).unwrap_err();
        assert!(
            error.to_string().contains("b is a hard link to a"),
            "{error}"
        );

        let linked = held(&[("ctx/.dockerignore", Symlink, b"", Some("/etc/passwd"))]);
        let error = read_archive(linked.as_slice(), &Ignore::parse("")).unwrap_err();
        assert!(error.to_string().contains("is a symbolic link"), "{error}");
    }

    #[tokio::test]
    async fn a_linked_dockerfile_or_ignore_file_of_a_urls_clone_is_refused() {
        let folder = source(
            "url-links",
            &[("devcontainer.json", BUILD), ("real", "FROM debian\n")],
        );
        let dir = folder.join(".devcontainer");
        std::os::unix::fs::symlink("real", dir.join("Dockerfile")).unwrap();
        let definition = plan(&folder, &no_env).unwrap().definition;
        let bounds = Bounds::Folder(folder.clone());
        let error = image(&FakeBackend::default(), &definition, &bounds, None, &|_| {})
            .await
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("the Dockerfile of the build is a symbolic link")
        );

        std::fs::remove_file(dir.join("Dockerfile")).unwrap();
        std::fs::write(dir.join("Dockerfile"), "FROM debian\n").unwrap();
        std::os::unix::fs::symlink("/etc/hostname", dir.join(".dockerignore")).unwrap();
        let error = image(&FakeBackend::default(), &definition, &bounds, None, &|_| {})
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains(".dockerignore of the build"),
            "{error}"
        );
        // The user's own folder may link either.
        image(
            &FakeBackend::default(),
            &definition,
            &Bounds::Host,
            None,
            &|_| {},
        )
        .await
        .unwrap();
    }

    #[test]
    fn a_name_that_is_no_utf8_is_refused_and_each_entry_is_dated_1980() {
        use std::os::unix::ffi::OsStrExt;
        let folder = source("names", &[("Dockerfile", "FROM debian\n")]);
        let dir = folder.join(".devcontainer");
        let built =
            archive(&read_folder(&dir, Path::new(""), &Ignore::default()).unwrap()).unwrap();
        let mut tar = tar::Archive::new(built.as_slice());
        let first = tar.entries().unwrap().next().unwrap().unwrap();
        assert_eq!(first.header().mtime().unwrap(), DATED);
        std::fs::write(dir.join(std::ffi::OsStr::from_bytes(b"bad\xff")), "x").unwrap();
        let error = read_folder(&dir, Path::new(""), &Ignore::default()).unwrap_err();
        assert!(error.to_string().contains("no UTF-8"), "{error}");
    }

    #[tokio::test]
    async fn a_clones_context_comes_as_it_streams_without_what_its_ignore_file_leaves_out() {
        //! Verifies: SEC-url-sources-read-within-clone
        let one_file = |name: &str, text: &[u8]| {
            let mut held = tar::Builder::new(Vec::new());
            let mut header = tar::Header::new_gnu();
            header.set_mode(0o644);
            header.set_size(text.len() as u64);
            held.append_data(&mut header, name, text).unwrap();
            held.into_inner().unwrap()
        };
        let context = archive(&[
            Entry {
                path: "Dockerfile".into(),
                mode: 0o644,
                kind: Kind::File(b"FROM debian\n".to_vec()),
            },
            Entry {
                path: "big".into(),
                mode: 0o644,
                kind: Kind::File(vec![0; 1 << 20]),
            },
        ])
        .unwrap();
        // The engine names the folder first.
        let mut held = tar::Builder::new(Vec::new());
        for item in tar::Archive::new(context.as_slice()).entries().unwrap() {
            let mut item = item.unwrap();
            let mut header = item.header().clone();
            let path = format!("ctx/{}", item.path().unwrap().display());
            held.append_data(&mut header, path, &mut item).unwrap();
        }
        let backend = FakeBackend::default();
        let files = [
            ("/target/alpha/ctx".to_string(), held.into_inner().unwrap()),
            (
                "/target/alpha/ctx/.dockerignore".to_string(),
                one_file(".dockerignore", b"big\n"),
            ),
        ];
        backend.files.lock().unwrap().extend(files);
        let definition = Definition {
            build: Some(Build {
                dockerfile: "dc-projects/alpha/ctx/Dockerfile".into(),
                context: "dc-projects/alpha/ctx".into(),
                ..Default::default()
            }),
            ..plan(&source("stream", &[("devcontainer.json", BUILD)]), &no_env)
                .unwrap()
                .definition
        };
        let alpha = Bounds::Clone("alpha".into(), None);
        image(&backend, &definition, &alpha, None, &|_| {})
            .await
            .unwrap();
        let sent = backend.builds.lock().unwrap()[0].0.clone();
        assert_eq!(read_archive_flat(&sent), ["Dockerfile"]);

        // A .dockerignore that is a link is refused before the context is read.
        let linked = FakeBackend::default();
        linked.links.lock().unwrap().insert(
            "/target/alpha/ctx/.dockerignore".into(),
            "/target/other/.dockerignore".into(),
        );
        let error = image(&linked, &definition, &alpha, None, &|_| {})
            .await
            .unwrap_err();
        assert!(error.to_string().contains("is a symbolic link"), "{error}");
    }

    #[test]
    fn the_archive_of_the_same_entries_is_the_same_bytes() {
        let folder = source(
            "bytes",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM debian\n"),
            ],
        );
        let first = read_folder(&folder, Path::new(".devcontainer"), &Ignore::default()).unwrap();
        let second = read_folder(&folder, Path::new(".devcontainer"), &Ignore::default()).unwrap();
        assert_eq!(archive(&first).unwrap(), archive(&second).unwrap());
        assert_eq!(first[0].path, "Dockerfile");
    }

    // Verifies: SEC-url-sources-read-within-clone ARC-images-built-from-dockerfile
    #[test]
    fn a_link_put_on_the_way_after_the_check_is_not_followed() {
        let root = std::env::temp_dir().join(format!("brood-below-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("secret")).unwrap();
        std::fs::create_dir_all(root.join("clone/context")).unwrap();
        std::fs::write(root.join("secret/key"), "key").unwrap();
        std::fs::write(root.join("clone/context/file"), "mine").unwrap();
        let clone = root.join("clone");
        let below = Path::new("context");
        let read = || read_folder(&clone, below, &Ignore::default());
        assert_eq!(read().unwrap().len(), 1);
        assert_eq!(read_below(&clone, &below.join("file")).unwrap(), b"mine");
        // As the old container may do once the paths were checked.
        std::fs::remove_dir_all(clone.join("context")).unwrap();
        std::os::unix::fs::symlink(root.join("secret"), clone.join("context")).unwrap();
        assert!(read().is_err());
        assert!(read_below(&clone, &below.join("key")).is_err());
        assert!(read_below(&clone, Path::new("../secret/key")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
