//! A read of the host's folders bounded in time, since a folder on a network mount that does not
//! answer blocks whoever reads it (API-host-folders-listed-by-name §5).

use std::io::Error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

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
/// Where `MOST_GIVEN_UP` reads of folders were given up and have not answered yet, the read is
/// refused at once, without a thread, by the words of `full`.
pub async fn within_folder<T: Send + 'static>(
    folder: &Path,
    patience: Duration,
    read: impl FnOnce(&Path) -> Result<T, Error> + Send + 'static,
) -> Result<Result<T, Error>, String> {
    within_left(&PENDING, folder, patience, patience, read).await
}

/// How many given-up reads Brood keeps at once. Each keeps its thread until its folder answers, and
/// the start preview reads on each key typed, so a folder that hangs would otherwise leave a thread
/// per key.
pub const MOST_GIVEN_UP: usize = 16;

/// The reads of folders that were given up and have not answered yet: the process has one such
/// count for all its reads, `PENDING`, and a test makes one of its own.
#[derive(Default)]
struct Pending {
    reads: Mutex<usize>,
}

static PENDING: Pending = Pending {
    reads: Mutex::new(0),
};

impl Pending {
    fn reads(&self) -> MutexGuard<'_, usize> {
        self.reads.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What a read of `folder` beyond the cap of `MOST_GIVEN_UP` is refused as.
pub fn full(folder: &Path) -> String {
    format!(
        "{} is not read: {MOST_GIVEN_UP} reads of folders that do not answer are pending",
        folder.display()
    )
}

/// Where a read stands, which the read and whoever waits for it both change: a read given up
/// takes a place in its count, and frees it once it answers late.
enum Fate {
    Running,
    GivenUp,
    Answered,
}

/// `within_folder`, but waiting only `left` of the bound `patience` that the words of `late`
/// name: a read that shares a budget with the reads before it. With nothing left, the read is
/// given up before it runs. A read given up counts in `pending` until it answers.
async fn within_left<T: Send + 'static>(
    pending: &'static Pending,
    folder: &Path,
    patience: Duration,
    left: Duration,
    read: impl FnOnce(&Path) -> Result<T, Error> + Send + 'static,
) -> Result<Result<T, Error>, String> {
    let held = holds()
        .iter()
        .find(|h| folder.starts_with(&h.folder))
        .cloned();
    // A read the hold lets pass is read as without it.
    let passed = held.as_ref().is_some_and(|h| h.gate.passes());
    let (patience, left) = match &held {
        Some(h) if !passed => (h.patience, h.patience),
        _ => (patience, left),
    };
    if left.is_zero() {
        return Err(late(folder, patience));
    }
    if *pending.reads() >= MOST_GIVEN_UP {
        return Err(full(folder));
    }
    let fate = Arc::new(Mutex::new(Fate::Running));
    let fate_of_read = fate.clone();
    let owned = folder.to_path_buf();
    let read = move || {
        if let Some(held) = held {
            held.gate.wait(passed);
        }
        let answer = read(&owned);
        let mut fate = fate_of_read.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*fate, Fate::GivenUp) {
            *pending.reads() -= 1;
        }
        *fate = Fate::Answered;
        answer
    };
    let answer = within(left, read).await;
    if answer.is_none() {
        let mut fate = fate.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*fate, Fate::Running) {
            *fate = Fate::GivenUp;
            *pending.reads() += 1;
        }
    }
    answer.ok_or_else(|| late(folder, patience))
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

/// The bound that the reads of one start's folder share: `PATIENCE` from the first of them, so
/// that a folder whose later read hangs, such as one whose first read a cache answers, fails the
/// start too. Only the reads count against it. The engine's calls between them do not, so that a
/// slow engine is never told as a folder that does not answer.
pub struct Budget {
    bound: Duration,
    left: Mutex<Duration>,
}

impl Default for Budget {
    fn default() -> Self {
        Self::of(PATIENCE)
    }
}

impl Budget {
    /// A budget of `bound` in place of `PATIENCE`.
    fn of(bound: Duration) -> Self {
        Self {
            bound,
            left: Mutex::new(bound),
        }
    }

    /// What `read` of `folder` returns, run by `within_folder` with what is left of the budget, or
    /// a refusal that names the folder and the bound where the budget runs out first.
    pub async fn read<T: Send + 'static>(
        &self,
        folder: &Path,
        read: impl FnOnce(&Path) -> Result<T, CoreError> + Send + 'static,
    ) -> Result<T, CoreError> {
        let left = *self.left.lock().unwrap_or_else(PoisonError::into_inner);
        let began = Instant::now();
        let answer = within_left(&PENDING, folder, self.bound, left, move |folder| {
            Ok(read(folder))
        })
        .await;
        let mut left = self.left.lock().unwrap_or_else(PoisonError::into_inner);
        *left = left.saturating_sub(began.elapsed());
        match answer {
            Ok(Ok(read)) => read,
            Ok(Err(e)) => Err(CoreError::Io(e)),
            Err(late) => Err(CoreError::Workspace(late)),
        }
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
    state: Mutex<State>,
    opened: Condvar,
}

#[derive(Default)]
struct State {
    /// Whether the test let the folder go.
    open: bool,
    /// How many reads came to the gate.
    reads: usize,
    /// How many reads more the gate lets pass before it holds them.
    passes: usize,
}

impl Gate {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the gate lets the next read pass, which takes one of its passes.
    fn passes(&self) -> bool {
        let mut state = self.state();
        let passes = state.passes > 0;
        state.passes = state.passes.saturating_sub(1);
        passes
    }

    /// Counts a read, and holds it until the test lets the folder go, unless it `passed`.
    fn wait(&self, passed: bool) {
        let mut state = self.state();
        state.reads += 1;
        while !passed && !state.open {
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
        self.gate.state().reads
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        holds().retain(|h| !Arc::ptr_eq(&h.gate, &self.gate));
        self.gate.state().open = true;
        self.gate.opened.notify_all();
    }
}

/// For tests: holds every bounded read of `folder`, and of what lies below it, until the result is
/// dropped, and gives each such read up after `patience`, in place of the bound its caller passed.
/// A test of a start, a clone, or the start preview so meets a folder that does not answer, under
/// a short bound, and no other test does.
#[doc(hidden)]
pub fn hold(folder: &Path, patience: Duration) -> Held {
    hold_after(folder, patience, 0)
}

/// For tests: `hold`, but the first `answered` reads of `folder` and below are read as without it,
/// so that a test meets a folder whose first reads answer and whose later ones do not.
#[doc(hidden)]
pub fn hold_after(folder: &Path, patience: Duration, answered: usize) -> Held {
    let gate = Arc::new(Gate {
        state: Mutex::new(State {
            passes: answered,
            ..State::default()
        }),
        opened: Condvar::new(),
    });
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
    async fn the_reads_of_a_budget_share_its_bound_and_the_time_between_them_is_not_counted() {
        let folder = Path::new("/mnt/net/budget");
        let bound = Duration::from_secs(2);
        let budget = Budget::of(bound);
        let read = |took: Duration| {
            move |_: &Path| {
                std::thread::sleep(took);
                Ok(())
            }
        };
        budget
            .read(folder, read(Duration::from_secs(1)))
            .await
            .unwrap();
        // The engine's calls between the reads, here a pause longer than the bound, take nothing.
        tokio::time::sleep(bound + Duration::from_millis(200)).await;
        budget.read(folder, read(Duration::ZERO)).await.unwrap();
        // What is left, about a second, does not hold a read that hangs, which fails by the
        // budget's bound.
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let began = std::time::Instant::now();
        let late_read = budget
            .read(folder, move |_| {
                let _ = held.recv();
                Ok(())
            })
            .await;
        let took = began.elapsed();
        drop(hold);
        assert_eq!(late_read.unwrap_err().to_string(), late(folder, bound));
        assert!(took < Duration::from_millis(1500), "{took:?}");
        // With nothing left, a read is given up before it runs.
        let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let runs = ran.clone();
        let refused = budget
            .read(folder, move |_| {
                runs.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            })
            .await;
        assert_eq!(refused.unwrap_err().to_string(), late(folder, bound));
        assert!(!ran.load(std::sync::atomic::Ordering::SeqCst));
    }

    /// Gives up `reads` held reads of `folder` under a count of their own, side by side.
    async fn given_up(pending: &'static Pending, folder: &Path, reads: usize) {
        let given_up =
            (0..reads).map(|_| within_left(pending, folder, PATIENCE, PATIENCE, |_| Ok(())));
        for read in futures_util::future::join_all(given_up).await {
            assert_eq!(read.unwrap_err(), late(folder, HELD_FOR));
        }
    }

    const HELD_FOR: Duration = Duration::from_millis(50);

    // Verifies: API-host-folders-listed-by-name
    #[tokio::test]
    async fn a_read_beyond_the_given_up_reads_that_are_pending_fails_at_once_and_is_not_called() {
        let pending: &'static Pending = Box::leak(Box::default());
        let folder = Path::new("/mnt/held-sixteen-times/src");
        let held = hold(folder, HELD_FOR);
        given_up(pending, folder, MOST_GIVEN_UP).await;
        while held.reads() < MOST_GIVEN_UP {
            tokio::task::yield_now().await;
        }
        let called = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let calls = called.clone();
        let began = Instant::now();
        let refused = within_left(pending, folder, PATIENCE, PATIENCE, move |_| {
            calls.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        })
        .await;
        let took = began.elapsed();
        assert_eq!(refused.unwrap_err(), full(folder));
        assert_eq!(
            full(folder),
            "/mnt/held-sixteen-times/src is not read: 16 reads of folders that do not answer are \
             pending"
        );
        assert!(took < HELD_FOR, "{took:?}");
        // Neither the hold nor the read itself saw it.
        tokio::time::sleep(HELD_FOR).await;
        assert_eq!(held.reads(), MOST_GIVEN_UP);
        assert!(!called.load(std::sync::atomic::Ordering::SeqCst));
        // A folder no test holds is refused as well, since the count is of all its reads.
        let other = Path::new("/mnt/not-held/src");
        let refused = within_left(pending, other, PATIENCE, PATIENCE, |_| Ok(())).await;
        assert_eq!(refused.unwrap_err(), full(other));
        drop(held);
    }

    // Verifies: API-host-folders-listed-by-name
    #[tokio::test]
    async fn a_given_up_read_that_answers_late_frees_its_place() {
        let pending: &'static Pending = Box::leak(Box::default());
        let many = Path::new("/mnt/held-fifteen-times/src");
        let one = Path::new("/mnt/held-once/src");
        let held_many = hold(many, HELD_FOR);
        let held_one = hold(one, HELD_FOR);
        given_up(pending, many, MOST_GIVEN_UP - 1).await;
        given_up(pending, one, 1).await;
        let other = Path::new("/mnt/not-held-either/src");
        let refused = within_left(pending, other, PATIENCE, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(refused.unwrap_err(), full(other));
        // The one held read answers once its folder is let go; the next read runs again.
        drop(held_one);
        let began = Instant::now();
        while *pending.reads() == MOST_GIVEN_UP {
            assert!(began.elapsed() < Duration::from_secs(5), "never freed");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let answered = within_left(pending, other, PATIENCE, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap().unwrap(), other.join("app"));
        drop(held_many);
    }

    // Verifies: API-host-folders-listed-by-name
    #[tokio::test]
    async fn a_hold_lets_the_reads_it_was_told_answer_and_holds_the_later_ones() {
        let folder = Path::new("/mnt/held-after-a-read/src");
        let patience = Duration::from_millis(20);
        let held = hold_after(folder, patience, 1);
        let answered = read_folder(folder, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap(), folder.join("app"));
        let read = read_folder(folder, PATIENCE, |_| Ok(())).await;
        assert_eq!(read.unwrap_err().to_string(), late(folder, patience));
        while held.reads() < 2 {
            tokio::task::yield_now().await;
        }
        drop(held);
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
