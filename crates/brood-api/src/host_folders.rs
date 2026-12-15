//! The folders inside one folder of the host, by their names alone, so that a UI can offer them
//! for a start (API-host-folders-listed-by-name). It reads, and changes nothing.

use std::io::{Error, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::Backend;
use serde::{Deserialize, Serialize};

use crate::{Shared, error};

/// How long a folder may take to answer, such as one on a network mount (§5).
const PATIENCE: Duration = Duration::from_secs(10);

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
/// whose name no JSON text can carry, is left out.
fn listing(folder: &Path) -> Result<Listing, Error> {
    // `..` after a link leads elsewhere than the text says, so the system resolves it. Any other
    // path stays as given: a link's name is the name of the Workspace started from it.
    let folder: PathBuf = if folder.components().any(|c| c == Component::ParentDir) {
        folder.canonicalize()?
    } else {
        folder.components().collect()
    };
    let mut folders: Vec<String> = std::fs::read_dir(&folder)?
        .filter_map(Result::ok)
        .filter(|entry| match entry.file_type() {
            Ok(kind) if kind.is_symlink() => entry.path().is_dir(),
            Ok(kind) => kind.is_dir(),
            Err(_) => false,
        })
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

#[cfg(test)]
mod tests {
    use super::*;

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
