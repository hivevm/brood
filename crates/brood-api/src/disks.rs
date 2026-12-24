//! The file systems that hold the engine's data, with their size, their used, and their free space,
//! read from the file systems themselves (API-engine-capacity-shown).

use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::{Error, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::Backend;
use brood_core::bounded::within;
use serde::Serialize;

use crate::{Shared, error};

/// How long a file system may take to answer, such as one on a network mount (§8).
const PATIENCE: Duration = Duration::from_secs(2);

/// The folders whose file system is being read. One that hangs stays here, so that a client that
/// asks every few seconds adds no further thread to the one that waits.
pub(crate) type Reads = Arc<Mutex<HashSet<PathBuf>>>;

/// A folder of the engine, with the numbers of its file system where they can be read (§7, §8).
#[derive(Serialize)]
struct Disk {
    path: PathBuf,
    #[serde(flatten)]
    space: Option<Space>,
}

#[derive(Serialize)]
struct Space {
    total: u64,
    used: u64,
    available: u64,
    #[serde(skip)]
    device: u64,
}

/// `GET /api/v1/host/disks`: one entry for each file system that holds data of the engine, and one
/// for each folder that cannot be read (§7, §8).
pub(crate) async fn list<B: Backend>(State(shared): State<Arc<Shared<B>>>) -> Response {
    let folders = match shared.backend.data_folders().await {
        Ok(folders) => folders,
        Err(e) => return error(StatusCode::BAD_GATEWAY, e),
    };
    let mut disks: Vec<Disk> = Vec::new();
    for folder in folders {
        let space = read(&shared.disk_reads, folder.clone(), PATIENCE, space_of).await;
        let listed = |space: &Space| {
            let mut others = disks.iter().filter_map(|d| d.space.as_ref());
            others.any(|other| other.device == space.device)
        };
        if !space.as_ref().is_some_and(listed) {
            disks.push(Disk {
                path: folder,
                space,
            });
        }
    }
    axum::Json(disks).into_response()
}

/// What `of` reads of `folder`, or none where it fails, takes longer than `patience`, an earlier
/// read of the folder still hangs, or so many bounded reads have not answered yet that Brood does
/// not read it.
async fn read<T: Send + 'static>(
    reads: &Reads,
    folder: PathBuf,
    patience: Duration,
    of: impl FnOnce(&Path) -> Result<T, Error> + Send + 'static,
) -> Option<T> {
    // Two pages that ask at once wait for each other's read, up to the same patience.
    let free = async {
        while !reads.lock().unwrap().insert(folder.clone()) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(patience, free).await.ok()?;
    let done = Done(reads.clone(), folder.clone());
    within(patience, move || {
        let _done = done;
        of(&folder)
    })
    .await
    .ok()?
    .ok()
}

/// Takes the folder out of the reads once its read ends, whichever way.
struct Done(Reads, PathBuf);

impl Drop for Done {
    fn drop(&mut self) {
        self.0.lock().unwrap().remove(&self.1);
    }
}

/// The space of the file system that holds `folder`. Where `brood serve` runs in a container that
/// does not have the folder, the container's root answers for it, if it lies in the folder (§6).
fn space_of(folder: &Path) -> Result<Space, Error> {
    space_by(folder, Path::new("/proc/self/mountinfo"))
}

/// `space_of`, with the file that names the mounts.
fn space_by(folder: &Path, mountinfo: &Path) -> Result<Space, Error> {
    match file_system(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let mounts = std::fs::read(mountinfo)?;
            match root_upperdir(&mounts) {
                Some(upper) if upper.starts_with(folder) => file_system(Path::new("/")),
                _ => Err(e),
            }
        }
        read => read,
    }
}

fn file_system(folder: &Path) -> Result<Space, Error> {
    use std::os::unix::fs::MetadataExt;
    let device = std::fs::metadata(folder)?.dev();
    let fs = rustix::fs::statvfs(folder)?;
    Ok(Space {
        total: fs.f_blocks.saturating_mul(fs.f_frsize),
        used: fs
            .f_blocks
            .saturating_sub(fs.f_bfree)
            .saturating_mul(fs.f_frsize),
        available: fs.f_bavail.saturating_mul(fs.f_frsize),
        device,
    })
}

/// The folder that takes what is written to `/`, where `/` is an overlay, from the text of
/// `/proc/self/mountinfo`. The last mount on `/` is the one in effect.
fn root_upperdir(mounts: &[u8]) -> Option<PathBuf> {
    let root = mounts
        .split(|b| *b == b'\n')
        .map(|line| line.split(|b| *b == b' ').collect::<Vec<_>>())
        .rfind(|fields| fields.get(4) == Some(&&b"/"[..]))?;
    // A dash ends the optional fields; the type, the source, and the options follow it.
    let dash = 6 + root.get(6..)?.iter().position(|field| *field == b"-")?;
    if *root.get(dash + 1)? != b"overlay" {
        return None;
    }
    let options = root.get(dash + 3)?.split(|b| *b == b',');
    let upper = options
        .filter_map(|o| o.strip_prefix(b"upperdir="))
        .next()?;
    Some(PathBuf::from(OsStr::from_bytes(&unescaped(upper))))
}

/// `text` with each `\ooo`, as the kernel writes a blank or a comma in a path, turned back.
fn unescaped(text: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some((&first, after)) = rest.split_first() {
        let code = after.get(..3).filter(|_| first == b'\\');
        let code = code.and_then(|digits| std::str::from_utf8(digits).ok());
        match code.and_then(|digits| u8::from_str_radix(digits, 8).ok()) {
            Some(byte) => {
                plain.push(byte);
                rest = &after[3..];
            }
            None => {
                plain.push(first);
                rest = after;
            }
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: API-engine-capacity-shown
    #[test]
    fn the_root_of_a_container_lies_in_the_engines_folder_only_where_its_overlay_writes_there() {
        let lies_in = |mounts: &str, folder: &str| {
            root_upperdir(mounts.as_bytes()).is_some_and(|upper| upper.starts_with(folder))
        };
        let overlay = |upper: &str| {
            format!(
                "5834 5713 0:411 / / rw,relatime master:1 - overlay overlay \
                 rw,lowerdir=/data/docker/overlay2/l/A:/data/docker/overlay2/l/B,\
                 upperdir={upper},workdir=/data/docker/overlay2/x/work\n\
                 5848 5834 259:5 /docker/hosts /etc/hosts rw - ext4 /dev/nvme0n1p5 rw\n"
            )
        };
        let own = overlay("/data/docker/overlay2/x/diff");
        assert!(lies_in(&own, "/data/docker"));
        assert!(!lies_in(&own, "/var/lib/docker"));
        assert!(!lies_in(&own, "/data/dock"));
        assert!(lies_in(&overlay(r"/my\040disk\054a/x/diff"), "/my disk,a"));
        // A path the engine shortened names no folder of the host.
        assert!(!lies_in(&overlay("x/diff"), "/data/docker"));

        // A later mount on `/` hides the overlay; a file system of its own has no such folder.
        let plain = "30 1 259:5 / / rw,relatime - ext4 /dev/nvme0n1p5 rw,upperdir=/data/docker/x\n";
        assert!(!lies_in(plain, "/data/docker"));
        assert!(!lies_in(&format!("{own}{plain}"), "/data/docker"));
        assert!(!lies_in("", "/data/docker"));
    }

    // Verifies: API-engine-capacity-shown
    #[test]
    fn the_root_answers_for_a_folder_that_is_not_there_only_where_it_lies_in_it() {
        let scratch = std::env::temp_dir().join(format!("brood-disks-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).unwrap();
        let mountinfo = scratch.join("mountinfo");
        let overlay = "1 0 0:1 / / rw - overlay overlay rw,upperdir=/not-there/docker/x/diff\n";
        std::fs::write(&mountinfo, overlay).unwrap();

        let root = file_system(Path::new("/")).unwrap();
        let own = space_by(Path::new("/not-there/docker"), &mountinfo).unwrap();
        assert_eq!((own.device, own.total), (root.device, root.total));
        let other = space_by(Path::new("/not-there/podman"), &mountinfo);
        assert_eq!(other.err().map(|e| e.kind()), Some(ErrorKind::NotFound));
        std::fs::remove_dir_all(&scratch).unwrap();
    }

    // Verifies: API-engine-capacity-shown
    #[tokio::test]
    async fn a_read_that_hangs_is_given_up_and_not_started_again_until_it_ends() {
        let reads = Reads::default();
        let short = Duration::from_millis(50);
        let folder = || PathBuf::from("/mnt/away");
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let hung = read(&reads, folder(), short, move |_| {
            let _ = held.recv();
            Ok(())
        });
        assert!(hung.await.is_none());
        let second = read(&reads, folder(), short, |_| -> Result<(), Error> {
            panic!("a second read while the first hangs")
        });
        assert!(second.await.is_none());
        // Another folder is read all the same, and this one once its read ended.
        let patient = Duration::from_secs(10);
        let other = read(&reads, PathBuf::from("/"), patient, |_| Ok(1));
        assert_eq!(other.await, Some(1));
        drop(hold);
        assert_eq!(read(&reads, folder(), patient, |_| Ok(2)).await, Some(2));
    }
}
