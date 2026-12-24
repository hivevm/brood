//! A read of the host's folders bounded in time, since a folder on a network mount that does not
//! answer blocks whoever reads it (API-host-folders-listed-by-name §5).

use std::io::Error;
use std::path::Path;
use std::time::Duration;

use crate::CoreError;

/// How long a folder of the host may take to answer, such as one on a network mount: the bound of
/// the listing of the host's folders (API-host-folders-listed-by-name §5). A start and the start
/// preview follow the same bound; no ADR decides it for them.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// What `read` returns, or none where it takes longer than `patience`. It runs in a thread of its
/// own: the runtime waits at its end for a thread of its pool, so a mount that hangs would keep
/// `brood serve` from stopping. The thread keeps running after the bound, until the read answers.
pub async fn within<T: Send + 'static>(
    patience: Duration,
    read: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Option<Result<T, Error>> {
    let (answer, answered) = tokio::sync::oneshot::channel();
    let thread = std::thread::Builder::new()
        .name("bounded-read".into())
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

/// What a read of `folder` that took longer than `patience` is told as.
pub fn late(folder: &Path, patience: Duration) -> String {
    format!(
        "{} did not answer within {} seconds",
        folder.display(),
        patience.as_secs()
    )
}

/// What `read` of `folder` returns, run by `within`, or a refusal that names the folder and the
/// bound where it takes longer than `patience`: a start that resolves its folder fails so, and does
/// not hang.
pub async fn read_folder<T: Send + 'static>(
    folder: &Path,
    patience: Duration,
    read: impl FnOnce(&Path) -> Result<T, Error> + Send + 'static,
) -> Result<T, CoreError> {
    let owned = folder.to_path_buf();
    match within(patience, move || read(&owned)).await {
        Some(read) => read.map_err(CoreError::Io),
        None => Err(CoreError::Workspace(late(folder, patience))),
    }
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

    #[test]
    fn a_late_read_names_its_folder_and_the_bound() {
        assert_eq!(
            late(Path::new("/mnt/net/src"), PATIENCE),
            "/mnt/net/src did not answer within 10 seconds"
        );
    }

    #[tokio::test]
    async fn a_folder_that_does_not_answer_fails_its_read_with_the_folder_and_the_bound() {
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let folder = Path::new("/mnt/net/src");
        let patience = Duration::from_millis(20);
        let read = read_folder(folder, patience, move |_| {
            let _ = held.recv();
            Ok(())
        })
        .await;
        drop(hold);
        let refused = read.unwrap_err().to_string();
        assert_eq!(refused, late(folder, patience));
        assert!(
            refused.starts_with("/mnt/net/src did not answer"),
            "{refused}"
        );
        // One that answers in time gives its answer, and its own failure.
        let answered = read_folder(folder, patience, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap(), folder.join("app"));
        let failed = read_folder(folder, patience, |_| -> Result<(), Error> {
            Err(Error::from(std::io::ErrorKind::NotFound))
        })
        .await;
        assert!(matches!(failed, Err(CoreError::Io(_))), "{failed:?}");
    }
}
