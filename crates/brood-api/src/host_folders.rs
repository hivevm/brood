//! The folders inside one folder of the host, by their names alone, so that a UI can offer them
//! for a start (API-host-folders-listed-by-name). It reads, and changes nothing.

use std::io::{Error, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::Backend;
use brood_core::bounded::{PATIENCE, within_folder};
use serde::{Deserialize, Serialize};

use crate::{Shared, error};

/// How long the links in a folder may take together. One that has not answered by then, such as a
/// link to a mount that hangs, is left out (§2). It is far below `PATIENCE`, so that the folder is
/// listed without it.
const LINK_PATIENCE: Duration = Duration::from_secs(2);

/// How often another thread joins in while links wait to be followed. It bounds the threads of a
/// listing to `LINK_PATIENCE / LINK_STEP`, and with them the dead links that hold up no other.
const LINK_STEP: Duration = Duration::from_millis(10);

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
    let query_named_none = query.path.as_deref().is_none_or(str::is_empty);
    let Some(path) = query
        .path
        .filter(|p| !p.is_empty())
        .or_else(|| (shared.env)("HOME").filter(|h| !h.is_empty()))
    else {
        return error(StatusCode::NOT_FOUND, "brood serve runs without a home");
    };
    if query_named_none && !Path::new(&path).is_absolute() {
        return error(
            StatusCode::BAD_REQUEST,
            "HOME is no absolute path; name a folder to list",
        );
    }
    if !Path::new(&path).is_absolute() {
        return error(
            StatusCode::BAD_REQUEST,
            format!("'{path}' is no absolute folder; the API takes no relative path"),
        );
    }
    listed(path).await
}

/// The answer for `path`: `504` where the folder does not answer in time, or where so many
/// bounded reads have not answered yet that Brood does not read it.
async fn listed(path: String) -> Response {
    match within_folder(Path::new(&path), PATIENCE, |f| listing(f, Path::is_dir)).await {
        Err(unanswered) => error(StatusCode::GATEWAY_TIMEOUT, unanswered),
        Ok(Ok(listing)) => axum::Json(listing).into_response(),
        Ok(Err(e)) => error(status_of(e.kind()), format!("{path}: {e}")),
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

/// The folders in `folder`, links to folders included (§2). An entry that cannot be examined, or
/// whose name no JSON text can carry, is left out. `leads_to_folder` follows a link, and may hang.
fn listing(
    folder: &Path,
    leads_to_folder: impl Fn(&Path) -> bool + Send + Sync + 'static,
) -> Result<Listing, Error> {
    // `..` after a link leads elsewhere than the text says, so the system resolves it. Any other
    // path stays as given: a link's name is the name of the Workspace started from it.
    let folder: PathBuf = if folder.components().any(|c| c == Component::ParentDir) {
        folder.canonicalize()?
    } else {
        folder.components().collect()
    };
    let (mut found, mut links) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(&folder)?.filter_map(Result::ok) {
        match entry.file_type() {
            Ok(kind) if kind.is_symlink() => links.push(entry.path()),
            Ok(kind) if kind.is_dir() => found.push(entry.path()),
            _ => {}
        }
    }
    found.extend(answering(links, leads_to_folder)?);
    let mut folders: Vec<String> = found
        .iter()
        .filter_map(|path| path.file_name()?.to_str().map(String::from))
        .collect();
    folders.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
    let text = |path: &Path| path.to_string_lossy().into_owned();
    Ok(Listing {
        path: text(&folder),
        parent: folder.parent().map(text),
        folders,
    })
}

/// The `links` that lead to a folder, in no order, without those that do not answer in time. The
/// threads draw the links from one queue, and another joins in at each step while links wait, so
/// neither one that hangs nor many that take their time hold up the others.
fn answering(
    links: Vec<PathBuf>,
    leads_to_folder: impl Fn(&Path) -> bool + Send + Sync + 'static,
) -> Result<Vec<PathBuf>, Error> {
    let mut waiting = links.len();
    let queue = Arc::new(Mutex::new(links.into_iter()));
    let leads_to_folder = Arc::new(leads_to_folder);
    let (answer, answers) = channel();
    let join_in = || {
        let (queue, leads_to_folder) = (queue.clone(), leads_to_folder.clone());
        let answer = answer.clone();
        std::thread::Builder::new()
            .name("host-folders".into())
            .spawn(move || {
                loop {
                    // The lock ends with this statement, so a link that hangs does not hold it.
                    let next = queue.lock().unwrap_or_else(PoisonError::into_inner).next();
                    let Some(link) = next else { break };
                    let found = leads_to_folder(&link).then_some(link);
                    // Nobody waits any more: the rest of the queue stays unread.
                    if answer.send(found).is_err() {
                        break;
                    }
                }
            })
    };
    let mut found = Vec::new();
    if waiting > 0 {
        join_in()?;
    }
    let start = Instant::now();
    let mut next_step = start + LINK_STEP;
    while waiting > 0 {
        let now = Instant::now();
        let left = (start + LINK_PATIENCE).saturating_duration_since(now);
        if now >= next_step && queue.lock().unwrap_or_else(PoisonError::into_inner).len() > 0 {
            // Without another thread, those that run go on alone.
            drop(join_in());
            next_step = now + LINK_STEP;
        }
        // An answer that is there already is taken, even after the end.
        if let Ok(link) = answers.recv_timeout(LINK_STEP.min(left)) {
            found.extend(link);
            waiting -= 1;
        } else if left.is_zero() {
            break;
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: API-host-folders-listed-by-name
    #[test]
    fn links_that_hang_are_left_out_and_every_other_folder_is_listed() {
        let scratch = std::env::temp_dir().join(format!("brood-links-{}", std::process::id()));
        std::fs::create_dir_all(scratch.join("folder")).unwrap();
        std::fs::write(scratch.join("file"), "").unwrap();
        let link = |name: &str| std::os::unix::fs::symlink("folder", scratch.join(name)).unwrap();
        (0..30).for_each(|n| link(&format!("dead-{n}")));
        (0..30).for_each(|n| link(&format!("live-{n}")));

        let (hold, held) = channel::<()>();
        let held = Mutex::new(held);
        let listed = listing(&scratch, move |path| {
            let name = path.file_name().unwrap().to_string_lossy();
            // A folder that is no link needs no look that may hang.
            assert!(name.contains('-'), "{name} is no link");
            if name.starts_with("dead") {
                let _ = held.lock().map(|held| held.recv());
            }
            true
        });
        drop(hold);
        std::fs::remove_dir_all(&scratch).unwrap();

        let mut expected: Vec<_> = (0..30).map(|n| format!("live-{n}")).collect();
        expected.push("folder".into());
        expected.sort();
        assert_eq!(listed.unwrap().folders, expected);
    }

    // Verifies: API-host-folders-listed-by-name
    #[test]
    fn many_links_that_take_their_time_are_all_listed() {
        // One after another they would take twice the time the links have.
        let each = Duration::from_millis(5);
        let links: Vec<_> = (0..800).map(|n| PathBuf::from(format!("/{n}"))).collect();
        assert!(each * 800 >= LINK_PATIENCE * 2);
        let found = answering(links, move |_| {
            std::thread::sleep(each);
            true
        });
        assert_eq!(found.unwrap().len(), 800);
    }

    /// A folder of a test's own, which no other test holds.
    fn own_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("brood-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// The error of a listing answered with `504`.
    async fn timed_out(answer: Response) -> String {
        assert_eq!(answer.status(), StatusCode::GATEWAY_TIMEOUT);
        let body = axum::body::to_bytes(answer.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        body["error"].as_str().unwrap().to_owned()
    }

    // Verifies: API-host-folder-reads-bounded API-host-folders-listed-by-name
    #[tokio::test]
    async fn a_held_folder_is_listed_with_504_under_the_bound_of_its_hold() {
        let folder = own_folder("listing-held");
        let bound = Duration::from_millis(50);
        let held = brood_core::bounded::hold(&folder, bound);
        let began = Instant::now();
        let answer = listed(folder.to_string_lossy().into_owned()).await;
        let took = began.elapsed();
        drop(held);
        assert_eq!(
            timed_out(answer).await,
            brood_core::bounded::late(&folder, bound)
        );
        assert!(took < Duration::from_secs(1), "{took:?}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    // Verifies: API-host-folder-reads-bounded API-host-folders-listed-by-name
    #[tokio::test]
    async fn a_listing_while_the_bounded_reads_are_all_pending_is_refused_at_once() {
        let folder = own_folder("listing-full");
        let held = brood_core::bounded::hold(&folder, Duration::from_millis(1));
        for _ in 0..brood_core::bounded::MOST_PENDING {
            let read = within_folder(&folder, PATIENCE, |_| Ok(())).await;
            assert_eq!(
                read.unwrap_err(),
                brood_core::bounded::late(&folder, Duration::from_millis(1))
            );
        }
        while held.reads() < brood_core::bounded::MOST_PENDING {
            tokio::task::yield_now().await;
        }
        let began = Instant::now();
        let answer = listed(folder.to_string_lossy().into_owned()).await;
        let took = began.elapsed();
        drop(held);
        assert_eq!(timed_out(answer).await, brood_core::bounded::full(&folder));
        assert!(took < Duration::from_secs(1), "{took:?}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    // Verifies: API-host-folders-listed-by-name
    #[test]
    fn each_failure_of_a_read_has_its_status() {
        assert_eq!(status_of(ErrorKind::NotFound), 404);
        assert_eq!(status_of(ErrorKind::NotADirectory), 404);
        assert_eq!(status_of(ErrorKind::PermissionDenied), 403);
    }
}
