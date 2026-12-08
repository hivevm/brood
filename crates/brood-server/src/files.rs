//! The files service: reads, writes, and lists paths in the container (G-7).
//!
//! The file system calls run on tokio's blocking threads, which need no driver
//! (API-server-relay-and-listen-ports §3).

use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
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

/// Opens the file at `path` and returns the stream of its content.
pub(crate) async fn read(path: String) -> Result<ReadFileStream, Status> {
    let path = checked(&path)?;
    let opened = path.clone();
    let mut file = blocking(move || {
        let file = std::fs::File::open(&opened).map_err(|e| io_status(&opened, e))?;
        if file.metadata().map_err(|e| io_status(&opened, e))?.is_dir() {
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
