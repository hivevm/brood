//! The files service: reads, writes, and lists paths in the container (G-7).
//!
//! The file system calls run on tokio's blocking threads, which need no driver
//! (API-server-relay-and-listen-ports §3).

use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use brood_proto::v1::dir_entry::Kind;
use brood_proto::v1::write_file_input::Input;
use brood_proto::v1::{DirEntry, FileChunk, WriteFileInput};
use tokio::sync::mpsc;
use tonic::{Status, Streaming};

/// The size of a chunk of a file the server sends.
const CHUNK: usize = 64 * 1024;
/// The permission bits of a new file whose client gives none.
const DEFAULT_MODE: u32 = 0o644;

/// The stream of a file's content, as the generated service returns it.
pub type ReadFileStream = tokio_stream::wrappers::ReceiverStream<Result<FileChunk, Status>>;

/// `path` as a path the server touches: absolute, and without `..`, so that no path names a
/// place above the container's root by a detour.
pub(crate) fn checked(path: &str) -> Result<PathBuf, Status> {
    let path = Path::new(path);
    if !path.is_absolute() {
        return Err(Status::invalid_argument(format!(
            "'{}' is no absolute path",
            path.display()
        )));
    }
    if path.components().any(|c| c == Component::ParentDir) {
        return Err(Status::invalid_argument(format!(
            "'{}' holds '..'; give the path without it",
            path.display()
        )));
    }
    Ok(path.to_path_buf())
}

/// The status of a failed file system call on `path`.
pub(crate) fn io_status(path: &Path, error: std::io::Error) -> Status {
    let message = format!("{}: {error}", path.display());
    match error.kind() {
        ErrorKind::NotFound => Status::not_found(message),
        ErrorKind::PermissionDenied => Status::permission_denied(message),
        ErrorKind::AlreadyExists => Status::already_exists(message),
        ErrorKind::IsADirectory | ErrorKind::NotADirectory => Status::failed_precondition(message),
        _ => Status::internal(message),
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, Status> + Send + 'static,
) -> Result<T, Status> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| Status::internal(e.to_string()))?
}

/// The folders of a login that a user's environment names, beneath `home`, and the file in each.
const IN_HOME: [&str; 2] = [".claude/.credentials.json", ".config/gh/hosts.yml"];

/// Every place in the container where the file of a login may lie: where the environment of the
/// Workspace's user names it, where Brood mounts it, and at each mount point, since a Definition may
/// name a place of its own (SEC-logins-one-source-per-program §3, §10).
fn login_files(env: &dyn Fn(&str) -> Option<String>, mountinfo: &str) -> Vec<PathBuf> {
    let folder = |name: &str| env(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut files = vec![
        PathBuf::from("/brood/claude/.credentials.json"),
        PathBuf::from("/brood/gh/hosts.yml"),
    ];
    files.extend(folder("CLAUDE_CONFIG_DIR").map(|f| f.join(".credentials.json")));
    files.extend(folder("GH_CONFIG_DIR").map(|f| f.join("hosts.yml")));
    files.extend(folder("XDG_CONFIG_HOME").map(|f| f.join("gh/hosts.yml")));
    let home = folder("HOME");
    // The kernel writes a space and the like in a path as `\040`.
    let points = mountinfo.lines().filter_map(|l| l.split(' ').nth(4));
    let points = points.map(|p| PathBuf::from(unescaped(p)));
    for place in home.into_iter().chain(points) {
        files.extend(IN_HOME.map(|file| place.join(file)));
        files.extend([".credentials.json", "hosts.yml"].map(|file| place.join(file)));
    }
    files
}

/// `text` with each `\` and three octal digits as the byte they name.
fn unescaped(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'\\')
            .then(|| text.get(at + 1..at + 4))
            .flatten()
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        out.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 4 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether `file` is one of `logins`, by device and inode, so that a link to it counts too.
fn is_one_of(file: &std::fs::Metadata, logins: &[PathBuf]) -> bool {
    logins
        .iter()
        .filter_map(|login| std::fs::metadata(login).ok())
        .any(|login| login.dev() == file.dev() && login.ino() == file.ino())
}

/// `read` for a file that is shown to a person: the file of a login is refused
/// (SEC-logins-one-source-per-program §10).
pub(crate) async fn show(path: String) -> Result<ReadFileStream, Status> {
    let mountinfo = std::fs::read_to_string("/proc/self/mountinfo")
        .map_err(|e| Status::internal(format!("the mounts cannot be read to tell a login: {e}")))?;
    open(
        path,
        login_files(&|name| std::env::var(name).ok(), &mountinfo),
    )
    .await
}

/// Opens the file at `path` and returns the stream of its content.
pub(crate) async fn read(path: String) -> Result<ReadFileStream, Status> {
    open(path, Vec::new()).await
}

async fn open(path: String, logins: Vec<PathBuf>) -> Result<ReadFileStream, Status> {
    let path = checked(&path)?;
    let opened = path.clone();
    let mut file = blocking(move || {
        // Opening a pipe would wait for a writer that may never come.
        if std::fs::metadata(&opened).is_ok_and(|m| m.file_type().is_fifo()) {
            return Err(Status::failed_precondition(format!(
                "{} is a pipe",
                opened.display()
            )));
        }
        let file = std::fs::File::open(&opened).map_err(|e| io_status(&opened, e))?;
        let metadata = file.metadata().map_err(|e| io_status(&opened, e))?;
        if is_one_of(&metadata, &logins) {
            return Err(Status::permission_denied(format!(
                "{} holds a login, which brood shows nobody",
                opened.display()
            )));
        }
        if metadata.is_dir() {
            return Err(Status::failed_precondition(format!(
                "{} is a directory; list it instead",
                opened.display()
            )));
        }
        Ok(file)
    })
    .await?;
    let (sender, stream) = mpsc::channel(4);
    tokio::task::spawn_blocking(move || {
        let mut buffer = vec![0u8; CHUNK];
        loop {
            let chunk = match file.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => Ok(FileChunk {
                    data: buffer[..n].to_vec(),
                }),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => Err(io_status(&path, e)),
            };
            let failed = chunk.is_err();
            if sender.blocking_send(chunk).is_err() || failed {
                break;
            }
        }
    });
    Ok(tokio_stream::wrappers::ReceiverStream::new(stream))
}

/// Writes the file the client's `open` names with the chunks that follow, and returns how many
/// bytes it wrote.
pub(crate) async fn write(mut input: Streaming<WriteFileInput>) -> Result<u64, Status> {
    let open = match input.message().await? {
        Some(WriteFileInput {
            input: Some(Input::Open(open)),
        }) => open,
        _ => return Err(Status::invalid_argument("a write starts with `open`")),
    };
    let path = checked(&open.path)?;
    let mode = if open.mode == 0 {
        DEFAULT_MODE
    } else {
        open.mode & 0o7777
    };
    let opened = path.clone();
    let file = blocking(move || {
        if open.create_parents
            && let Some(parent) = opened.parent()
        {
            std::fs::create_dir_all(parent).map_err(|e| io_status(parent, e))?;
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(mode)
            .open(&opened)
            .map_err(|e| io_status(&opened, e))
    })
    .await?;
    let mut file = Some(file);
    let mut written = 0u64;
    while let Some(message) = input.message().await? {
        let data = match message.input {
            Some(Input::Data(data)) => data,
            _ => return Err(Status::invalid_argument("a write sends `open` only once")),
        };
        written += data.len() as u64;
        let (mut f, path) = (file.take().expect("the file is back"), path.clone());
        file = Some(
            blocking(move || {
                f.write_all(&data).map_err(|e| io_status(&path, e))?;
                Ok(f)
            })
            .await?,
        );
    }
    Ok(written)
}

/// The entries of the directory at `path`, sorted by name.
pub(crate) async fn list(path: String) -> Result<Vec<DirEntry>, Status> {
    let path = checked(&path)?;
    blocking(move || {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&path).map_err(|e| io_status(&path, e))? {
            let entry = entry.map_err(|e| io_status(&path, e))?;
            // A link is reported as a link: its own metadata, not its target's.
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            let kind = if meta.is_symlink() {
                Kind::Symlink
            } else if meta.is_dir() {
                Kind::Directory
            } else if meta.is_file() {
                Kind::File
            } else {
                Kind::Other
            };
            entries.push(DirEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                kind: kind.into(),
                size: meta.len(),
                mode: meta.permissions().mode() & 0o7777,
                modified: meta.mtime(),
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: SEC-logins-one-source-per-program
    #[tokio::test]
    async fn a_logins_file_is_shown_by_no_path_and_by_no_link() {
        let root = std::env::temp_dir().join(format!("brood-show-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let at = |path: &str| root.join(path);
        for folder in ["home/.claude", "home/.config/gh", "named", "a mount"] {
            std::fs::create_dir_all(at(folder)).unwrap();
        }
        let secrets = [
            "home/.claude/.credentials.json",
            "home/.config/gh/hosts.yml",
            "named/.credentials.json",
            "a mount/hosts.yml",
        ];
        for secret in secrets {
            std::fs::write(at(secret), "secret").unwrap();
        }
        std::fs::write(at("home/.claude/settings.json"), "{}").unwrap();
        std::os::unix::fs::symlink(at(secrets[0]), at("soft")).unwrap();
        std::os::unix::fs::symlink(at("home"), at("folder")).unwrap();
        std::fs::hard_link(at(secrets[1]), at("hard")).unwrap();
        let env = |name: &str| match name {
            "HOME" => Some(at("home").display().to_string()),
            "CLAUDE_CONFIG_DIR" => Some(at("named").display().to_string()),
            _ => None,
        };
        let point = at("a mount").display().to_string().replace(' ', "\\040");
        let mountinfo = format!("36 35 98:0 /mnt {point} rw,noatime - ext4 /dev/root rw\n");
        let logins = || login_files(&env, &mountinfo);
        let path = |path: &str| at(path).display().to_string();
        let links = ["soft", "folder/.claude/.credentials.json", "hard"];
        for refused in secrets.into_iter().chain(links) {
            let error = open(path(refused), logins()).await.unwrap_err();
            assert_eq!(error.code(), tonic::Code::PermissionDenied, "{refused}");
            assert!(!error.message().contains("secret"), "{error}");
            // Other callers read it, as a process of the Workspace does.
            read(path(refused)).await.unwrap();
        }
        open(path("home/.claude/settings.json"), logins())
            .await
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_pipe_is_refused_and_not_waited_for() {
        let pipe = std::env::temp_dir().join(format!("brood-pipe-{}", std::process::id()));
        let _ = std::fs::remove_file(&pipe);
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        let opened = open(pipe.display().to_string(), Vec::new());
        let limit = std::time::Duration::from_secs(20);
        let error = tokio::time::timeout(limit, opened).await.unwrap();
        assert_eq!(error.unwrap_err().code(), tonic::Code::FailedPrecondition);
        let _ = std::fs::remove_file(&pipe);
    }

    #[test]
    fn only_absolute_paths_without_dot_dot_pass() {
        assert_eq!(
            checked("/etc/hostname").unwrap(),
            PathBuf::from("/etc/hostname")
        );
        assert_eq!(checked("/a/./b").unwrap(), PathBuf::from("/a/./b"));
        for bad in ["etc/hostname", "", "/../../etc/shadow", "/a/../b", "./x"] {
            assert_eq!(
                checked(bad).unwrap_err().code(),
                tonic::Code::InvalidArgument,
                "{bad}"
            );
        }
    }

    #[test]
    fn io_errors_become_the_status_they_mean() {
        let path = Path::new("/x");
        let code = |kind| io_status(path, std::io::Error::from(kind)).code();
        assert_eq!(code(ErrorKind::NotFound), tonic::Code::NotFound);
        assert_eq!(
            code(ErrorKind::PermissionDenied),
            tonic::Code::PermissionDenied
        );
        assert_eq!(code(ErrorKind::Other), tonic::Code::Internal);
    }
}
