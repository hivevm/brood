//! A read of the host's folders bounded in time, since a folder on a network mount that does not
//! answer blocks whoever reads it (API-host-folders-listed-by-name §5).

use std::io::Error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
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

/// What `read` of `folder` returns, run by `within`, or, as the error, what the read was given up
/// as where it takes longer than `patience`: the words of `late`. A folder a test holds by `hold`
/// is read under the bound the test gave instead, and its read waits until the test lets it go.
pub async fn within_folder<T: Send + 'static>(
    folder: &Path,
    patience: Duration,
    read: impl FnOnce(&Path) -> Result<T, Error> + Send + 'static,
) -> Result<Result<T, Error>, String> {
    let held = holds()
        .iter()
        .find(|h| folder.starts_with(&h.folder))
        .cloned();
    let patience = held.as_ref().map_or(patience, |h| h.patience);
    let owned = folder.to_path_buf();
    let read = move || {
        if let Some(held) = held {
            held.gate.wait();
        }
        read(&owned)
    };
    within(patience, read)
        .await
        .ok_or_else(|| late(folder, patience))
}

/// What `read` of `folder` returns, run by `within_folder`, or a refusal that names the folder and
/// the bound where it takes longer than `patience`: a start that resolves its folder fails so, and
/// does not hang.
pub async fn read_folder<T: Send + 'static>(
    folder: &Path,
    patience: Duration,
    read: impl FnOnce(&Path) -> Result<T, Error> + Send + 'static,
) -> Result<T, CoreError> {
    match within_folder(folder, patience, read).await {
        Ok(read) => read.map_err(CoreError::Io),
        Err(late) => Err(CoreError::Workspace(late)),
    }
}

/// A folder whose reads a test holds, and the bound that holds for them: a stand-in for a folder
/// on a network mount that does not answer. The API's tests run side by side in one process, so a
/// hold names one folder, and every other folder is read as before, under its own bound.
#[derive(Clone)]
struct Hold {
    folder: PathBuf,
    patience: Duration,
    gate: Arc<Gate>,
}

/// Where the reads of a held folder wait, and how many came to it.
#[derive(Default)]
struct Gate {
    /// Whether the test let the folder go, and how many reads waited here.
    state: Mutex<(bool, usize)>,
    opened: Condvar,
}

impl Gate {
    fn wait(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.1 += 1;
        while !state.0 {
            state = self
                .opened
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

fn holds() -> MutexGuard<'static, Vec<Hold>> {
    static HOLDS: Mutex<Vec<Hold>> = Mutex::new(Vec::new());
    HOLDS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The hold of a test on a folder, from `hold`. Dropped, it lets the folder go: the reads that wait
/// answer late, and later reads go to the file system again.
#[doc(hidden)]
pub struct Held {
    gate: Arc<Gate>,
}

impl Held {
    /// How many reads of the folder came to the hold, and so were called.
    pub fn reads(&self) -> usize {
        self.gate
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        holds().retain(|h| !Arc::ptr_eq(&h.gate, &self.gate));
        let mut state = self
            .gate
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        state.0 = true;
        self.gate.opened.notify_all();
    }
}

/// For tests: holds every bounded read of `folder`, and of what lies below it, until the result is
/// dropped, and gives each such read up after `patience`, in place of the bound its caller passed.
/// A test of a start, a clone, or the start preview so meets a folder that does not answer, under
/// a short bound, and no other test does.
#[doc(hidden)]
pub fn hold(folder: &Path, patience: Duration) -> Held {
    let gate = Arc::new(Gate::default());
    holds().push(Hold {
        folder: folder.to_path_buf(),
        patience,
        gate: gate.clone(),
    });
    Held { gate }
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

    // Verifies: API-host-folders-listed-by-name
    #[tokio::test]
    async fn a_folder_a_test_holds_is_given_up_under_its_bound_and_no_other() {
        let folder = Path::new("/mnt/held-by-a-test/src");
        let patience = Duration::from_millis(20);
        let held = hold(folder, patience);
        // Its caller's bound gives way to the test's, also for what lies below the folder.
        let began = std::time::Instant::now();
        let read = read_folder(folder, PATIENCE, |_| Ok(())).await;
        assert!(
            began.elapsed() < Duration::from_secs(5),
            "{:?}",
            began.elapsed()
        );
        assert_eq!(read.unwrap_err().to_string(), late(folder, patience));
        let below = within_folder(&folder.join(".git"), PATIENCE, |_| Ok(())).await;
        assert_eq!(below.unwrap_err(), late(&folder.join(".git"), patience));
        // Another folder, even one beside it, is read as before.
        let beside = Path::new("/mnt/held-by-a-test/srcs");
        let answered = read_folder(beside, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap(), beside.join("app"));
        // Each held read came to the hold; let go, the folder is read again.
        while held.reads() < 2 {
            tokio::task::yield_now().await;
        }
        drop(held);
        let answered = read_folder(folder, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap(), folder.join("app"));
    }
}
