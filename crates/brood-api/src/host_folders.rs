//! The folders inside one folder of the host, by their names alone, so that a UI can offer them
//! for a start (API-host-folders-listed-by-name). It reads, and changes nothing.

use std::fs::DirEntry;
use std::io::{Error, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::Backend;
use serde::{Deserialize, Serialize};

use crate::{Shared, error};

/// How long a folder may take to answer, such as one on a network mount (§5).
const PATIENCE: Duration = Duration::from_secs(10);

/// How long the entries of a folder may go without an answer before the rest is left out, such as
/// a link to a mount that hangs (§2). It is shorter than `PATIENCE`, so that the others are listed.
const ENTRY_PATIENCE: Duration = Duration::from_secs(2);

/// How long the entries may go without an answer before another thread joins in.
const ENTRY_STALL: Duration = Duration::from_millis(100);

#[derive(Deserialize)]
pub(crate) struct FolderQuery {
    path: Option<String>,
}

/// What the endpoint answers: the folder listed, its parent, and the names of the folders in it.
#[derive(Debug, PartialEq, Serialize)]
struct Listing {
    path: String,
    parent: Option<String>,
    folders: Vec<String>,
}

/// `GET /api/v1/host/folders?path=`: the folders in `path`, or in the home of the user that runs
/// `brood serve` where no path is given (§1).
pub(crate) async fn list<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Query(query): Query<FolderQuery>,
) -> Response {
    let Some(path) = query
        .path
        .filter(|p| !p.is_empty())
        .or_else(|| (shared.env)("HOME").filter(|h| !h.is_empty()))
    else {
        return error(StatusCode::NOT_FOUND, "brood serve runs without a home");
    };
    if !Path::new(&path).is_absolute() {
        return error(
            StatusCode::BAD_REQUEST,
            format!("'{path}' is no absolute folder; the API takes no relative path"),
        );
    }
    let folder = PathBuf::from(&path);
    match within(PATIENCE, move || listing(&folder)).await {
        None => error(
            StatusCode::GATEWAY_TIMEOUT,
            format!(
                "{path} did not answer within {} seconds",
                PATIENCE.as_secs()
            ),
        ),
        Some(Ok(listing)) => axum::Json(listing).into_response(),
        Some(Err(e)) => error(status_of(e.kind()), format!("{path}: {e}")),
    }
}

fn status_of(kind: ErrorKind) -> StatusCode {
    match kind {
        ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::InvalidFilename => {
            StatusCode::NOT_FOUND
        }
        ErrorKind::PermissionDenied => StatusCode::FORBIDDEN,
        ErrorKind::InvalidInput => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// What `read` returns, or none where it takes longer than `patience`. It runs in a thread of its
/// own: the runtime waits at its end for a thread of its pool, so a mount that hangs would keep
/// `brood serve` from stopping.
pub(crate) async fn within<T: Send + 'static>(
    patience: Duration,
    read: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Option<Result<T, Error>> {
    let (answer, answered) = tokio::sync::oneshot::channel();
    let thread = std::thread::Builder::new()
        .name("host-folders".into())
        .spawn(move || {
            let _ = answer.send(read());
        });
    if let Err(e) = thread {
        return Some(Err(e));
    }
    match tokio::time::timeout(patience, answered).await {
        Ok(Ok(result)) => Some(result),
        Ok(Err(_)) => Some(Err(Error::other("the read ended without an answer"))),
        Err(_) => None,
    }
}

/// The folders in `folder`, links to folders included (§2). An entry that cannot be examined, or
/// whose name no JSON text can carry, is left out; so is one that does not answer.
fn listing(folder: &Path) -> Result<Listing, Error> {
    // `..` after a link leads elsewhere than the text says, so the system resolves it. Any other
    // path stays as given: a link's name is the name of the Workspace started from it.
    let folder: PathBuf = if folder.components().any(|c| c == Component::ParentDir) {
        folder.canonicalize()?
    } else {
        folder.components().collect()
    };
    let entries = std::fs::read_dir(&folder)?.filter_map(Result::ok).collect();
    let is_folder = |entry: &DirEntry| match entry.file_type() {
        Ok(kind) if kind.is_symlink() => entry.path().is_dir(),
        Ok(kind) => kind.is_dir(),
        Err(_) => false,
    };
    let mut folders: Vec<String> = kept(entries, ENTRY_PATIENCE, is_folder)?
        .into_iter()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    folders.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
    let text = |path: &Path| path.to_string_lossy().into_owned();
    Ok(Listing {
        path: text(&folder),
        parent: folder.parent().map(text),
        folders,
    })
}

/// The `items` that `keep` holds for, in no order. An item whose `keep` hangs is left out, and
/// holds up no other: the threads draw the items from one queue, and another thread joins in
/// whenever none answers for a while. It ends once no item answered for `patience`.
fn kept<T: Send + 'static>(
    items: Vec<T>,
    patience: Duration,
    keep: impl Fn(&T) -> bool + Send + Sync + 'static,
) -> Result<Vec<T>, Error> {
    let mut waiting = items.len();
    let queue = Arc::new(Mutex::new(items.into_iter()));
    let keep = Arc::new(keep);
    let (answer, answers) = channel();
    let join_in = || {
        let (queue, keep, answer) = (queue.clone(), keep.clone(), answer.clone());
        std::thread::Builder::new()
            .name("host-folders".into())
            .spawn(move || {
                loop {
                    // The lock ends with this statement, so a `keep` that hangs does not hold it.
                    let next = queue.lock().unwrap_or_else(PoisonError::into_inner).next();
                    let Some(item) = next else { break };
                    let kept = keep(&item).then_some(item);
                    // Nobody waits any more: the rest of the queue stays unread.
                    if answer.send(kept).is_err() {
                        break;
                    }
                }
            })
    };
    let mut found = Vec::new();
    if waiting > 0 {
        join_in()?;
    }
    let mut last = Instant::now();
    while waiting > 0 && last.elapsed() < patience {
        match answers.recv_timeout(ENTRY_STALL.min(patience)) {
            Ok(item) => {
                found.extend(item);
                waiting -= 1;
                last = Instant::now();
            }
            // Without another thread, those that run go on alone.
            Err(RecvTimeoutError::Timeout) => drop(join_in()),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: API-host-folders-listed-by-name
    #[test]
    fn an_entry_that_hangs_is_left_out_and_holds_up_no_other() {
        let (hold, held) = channel::<()>();
        let held = Mutex::new(held);
        // Two hang, the first and one amid the others; 5 is no folder.
        let mut found = kept((0..10).collect(), Duration::from_millis(500), move |n| {
            if [0, 4].contains(n) {
                let _ = held.lock().map(|held| held.recv());
            }
            *n != 5
        })
        .unwrap();
        found.sort_unstable();
        assert_eq!(found, [1, 2, 3, 6, 7, 8, 9]);
        drop(hold);
    }

    // Verifies: API-host-folders-listed-by-name
    #[test]
    fn a_folder_without_entries_is_listed_at_once() {
        let found = kept(Vec::<u8>::new(), Duration::from_secs(60), |_| true).unwrap();
        assert!(found.is_empty());
    }

    // Verifies: API-host-folders-listed-by-name
    #[tokio::test]
    async fn a_read_that_hangs_is_given_up() {
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let answer = within(Duration::from_millis(20), move || {
            let _ = held.recv();
            Ok(())
        })
        .await;
        assert!(answer.is_none());
        drop(hold);
    }

    // Verifies: API-host-folders-listed-by-name
    #[test]
    fn each_failure_of_a_read_has_its_status() {
        assert_eq!(status_of(ErrorKind::NotFound), 404);
        assert_eq!(status_of(ErrorKind::NotADirectory), 404);
        assert_eq!(status_of(ErrorKind::PermissionDenied), 403);
    }
}
