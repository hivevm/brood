//! A read of the host's folders bounded in time, since a folder on a network mount that does not
//! answer blocks whoever reads it (API-host-folder-reads-bounded).

use std::io::Error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::CoreError;

/// How long a folder of the host may take to answer, such as one on a network mount: the bound of
/// the listing of the host's folders, the start preview, and the budget of a start
/// (API-host-folder-reads-bounded §1, §2).
pub const PATIENCE: Duration = Duration::from_secs(10);

/// Why a bounded read has no answer.
#[derive(Debug, PartialEq, Eq)]
pub enum Unanswered {
    /// The read took longer than its bound, and was given up. Its thread runs on until it answers.
    Late,
    /// `MOST_PENDING` reads had not answered yet, so the read was not started.
    Full,
}

/// What `read` returns, or why it has none: it took longer than `patience`, or `MOST_PENDING`
/// reads of the process have not answered yet. It runs in a thread of its own: the runtime waits
/// at its end for a thread of its pool, so a mount that hangs would keep `brood serve` from
/// stopping. The thread keeps running after the bound, until the read answers.
pub async fn within<T: Send + 'static>(
    patience: Duration,
    read: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<Result<T, Error>, Unanswered> {
    within_of(&PENDING, patience, read).await
}

/// `within`, but counted in `pending` in place of the process's count, such as a hold's.
/// A read takes its place before its thread starts, and frees it when its thread ends, also by a
/// panic: a place stands for a thread.
async fn within_of<T: Send + 'static>(
    pending: &'static Pending,
    patience: Duration,
    read: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<Result<T, Error>, Unanswered> {
    let place = pending.take().ok_or(Unanswered::Full)?;
    let (answer, answered) = tokio::sync::oneshot::channel();
    let thread = std::thread::Builder::new()
        .name("bounded-read".into())
        .spawn(move || {
            // The place is free before the answer goes, so that a caller that has it can read
            // again.
            let read = {
                let _place = place;
                read()
            };
            let _ = answer.send(read);
        });
    if let Err(e) = thread {
        return Ok(Err(e));
    }
    match tokio::time::timeout(patience, answered).await {
        Ok(Ok(result)) => Ok(result),
        Ok(Err(_)) => Ok(Err(Error::other("the read ended without an answer"))),
        Err(_) => Err(Unanswered::Late),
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
/// Where `MOST_PENDING` reads have not answered yet, the read is refused at once, without a
/// thread, by the words of `full`.
pub async fn within_folder<T: Send + 'static>(
    folder: &Path,
    patience: Duration,
    read: impl FnOnce(&Path) -> Result<T, Error> + Send + 'static,
) -> Result<Result<T, Error>, String> {
    within_left(&PENDING, folder, patience, patience, read).await
}

/// How many bounded reads Brood runs at once: a read counts from the start of its thread until it
/// answers, also after it was given up. A read keeps its thread until its folder answers, and the
/// start preview reads on each key typed, so a folder that hangs would otherwise leave a thread
/// per key.
pub const MOST_PENDING: usize = 16;

/// The bounded reads that have not answered yet: the process has one such count for all its reads,
/// `PENDING`, and a test may make one of its own. A read of a folder a test holds counts in the
/// hold's count, so that the holds of tests side by side never fill the process's count.
#[derive(Default)]
struct Pending {
    reads: Mutex<usize>,
}

/// The count of the process.
static PENDING: Pending = Pending {
    reads: Mutex::new(0),
};

impl Pending {
    fn reads(&self) -> MutexGuard<'_, usize> {
        self.reads.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place in the count, or none where `MOST_PENDING` are taken.
    fn take(&'static self) -> Option<Place> {
        let mut reads = self.reads();
        if *reads >= MOST_PENDING {
            return None;
        }
        *reads += 1;
        Some(Place(self))
    }
}

/// A read's place in its count. Dropped, it frees the place.
struct Place(&'static Pending);

impl Drop for Place {
    fn drop(&mut self) {
        *self.0.reads() -= 1;
    }
}

/// What a read of `folder` beyond the cap of `MOST_PENDING` is refused as.
pub fn full(folder: &Path) -> String {
    format!(
        "{} is not read: {MOST_PENDING} reads of folders have not answered yet",
        folder.display()
    )
}

/// `within_folder`, but waiting only `left` of the bound `patience` that the words of `late`
/// name: a read that shares a budget with the reads before it. With nothing left, the read is
/// given up before it runs. The read counts in `pending`, or in its hold's count.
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
    let (pending, patience, left) = match &held {
        Some(h) if !passed => (h.pending, h.patience, h.patience),
        _ => (pending, patience, left),
    };
    if left.is_zero() {
        return Err(late(folder, patience));
    }
    let owned = folder.to_path_buf();
    let read = move || {
        if let Some(held) = held {
            held.gate.wait(passed);
        }
        read(&owned)
    };
    within_of(pending, left, read)
        .await
        .map_err(|unanswered| match unanswered {
            Unanswered::Late => late(folder, patience),
            Unanswered::Full => full(folder),
        })
}

/// The bound that the reads of one start's folder share: `PATIENCE` from the first of them, so
/// that a folder whose later read hangs, such as one whose first read a cache answers, fails the
/// start too. Only the reads count against it. The engine's calls between them do not, so that a
/// slow engine is never told as a folder that does not answer.
pub struct Budget {
    bound: Duration,
    left: Mutex<Duration>,
    /// The count its reads take their places in.
    pending: &'static Pending,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            bound: PATIENCE,
            left: Mutex::new(PATIENCE),
            pending: &PENDING,
        }
    }
}

impl Budget {
    /// For tests: a budget of `bound` in place of `PATIENCE`, its reads counted in a count of its
    /// own.
    #[cfg(test)]
    fn of(bound: Duration) -> Self {
        Self {
            bound,
            left: Mutex::new(bound),
            pending: Box::leak(Box::default()),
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
        let answer = within_left(self.pending, folder, self.bound, left, move |folder| {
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
    /// The count its held reads take their places in.
    pending: &'static Pending,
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
/// A test of a start, a clone, the start preview, or the listing of the host's folders so meets a
/// folder that does not answer, under a short bound, and no other test does. The held reads count
/// in a count of the hold's own, not in the process's, which the tests side by side share.
#[doc(hidden)]
pub fn hold(folder: &Path, patience: Duration) -> Held {
    hold_after(folder, patience, 0)
}

/// For tests: `hold`, but the first `answered` reads of `folder` and below are read as without it,
/// so that a test meets a folder whose first reads answer and whose later ones do not.
#[doc(hidden)]
pub fn hold_after(folder: &Path, patience: Duration, answered: usize) -> Held {
    hold_in(folder, patience, answered, Box::leak(Box::default()))
}

/// `hold_after`, with the held reads counted in `pending`.
fn hold_in(folder: &Path, patience: Duration, answered: usize, pending: &'static Pending) -> Held {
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
        pending,
    });
    Held { gate }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A count of a test's own, so that filling it touches no other test.
    fn own() -> &'static Pending {
        Box::leak(Box::default())
    }

    // Verifies: API-host-folder-reads-bounded API-host-folders-listed-by-name Q-6
    #[tokio::test]
    async fn a_read_that_hangs_is_given_up() {
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let answer = within_of(own(), Duration::from_millis(20), move || {
            let _ = held.recv();
            Ok(())
        })
        .await;
        assert_eq!(answer.unwrap_err(), Unanswered::Late);
        drop(hold);
    }

    #[test]
    fn a_late_read_names_its_folder_and_the_bound() {
        assert_eq!(
            late(Path::new("/mnt/net/src"), PATIENCE),
            "/mnt/net/src did not answer within 10 seconds"
        );
    }

    // Verifies: API-host-folder-reads-bounded Q-6
    #[tokio::test]
    async fn a_folder_that_does_not_answer_fails_its_read_with_the_folder_and_the_bound() {
        let pending = own();
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let folder = Path::new("/mnt/net/src");
        let patience = Duration::from_millis(20);
        let read = within_left(pending, folder, patience, patience, move |_| {
            let _ = held.recv();
            Ok(())
        })
        .await;
        drop(hold);
        let refused = read.unwrap_err();
        assert_eq!(refused, late(folder, patience));
        assert!(
            refused.starts_with("/mnt/net/src did not answer"),
            "{refused}"
        );
        // One that answers in time gives its answer, and its own failure.
        let answered =
            within_left(pending, folder, patience, patience, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap().unwrap(), folder.join("app"));
        let failed = within_left(
            pending,
            folder,
            patience,
            patience,
            |_| -> Result<(), Error> { Err(Error::from(std::io::ErrorKind::NotFound)) },
        )
        .await;
        assert!(matches!(failed, Ok(Err(_))), "{failed:?}");
    }

    // Verifies: API-host-folder-reads-bounded Q-6
    #[tokio::test]
    async fn the_reads_of_a_budget_share_its_bound_and_the_time_between_them_is_not_counted() {
        let folder = Path::new("/mnt/net/budget");
        let bound = Duration::from_secs(4);
        let budget = Budget::of(bound);
        let read = |took: Duration| {
            move |_: &Path| {
                std::thread::sleep(took);
                Ok(())
            }
        };
        budget
            .read(folder, read(Duration::from_secs(3)))
            .await
            .unwrap();
        // The engine's calls between the reads, here a pause longer than what is left, take
        // nothing.
        tokio::time::sleep(Duration::from_millis(1500)).await;
        budget.read(folder, read(Duration::ZERO)).await.unwrap();
        // What is left, about a second, does not hold a read that hangs, which fails by the
        // budget's bound. A budget that took nothing off would wait its whole bound of 4 s.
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
        assert!(took < Duration::from_secs(3), "{took:?}");
        // With nothing left, a read is given up before it runs.
        let ran = Arc::new(AtomicBool::new(false));
        let runs = ran.clone();
        let refused = budget
            .read(folder, move |_| {
                runs.store(true, Ordering::SeqCst);
                Ok(())
            })
            .await;
        assert_eq!(refused.unwrap_err().to_string(), late(folder, bound));
        assert!(!ran.load(Ordering::SeqCst));
    }

    /// Gives up `reads` held reads of `folder` under `pending`, side by side.
    async fn given_up(pending: &'static Pending, folder: &Path, reads: usize) {
        let given_up =
            (0..reads).map(|_| within_left(pending, folder, PATIENCE, PATIENCE, |_| Ok(())));
        for read in futures_util::future::join_all(given_up).await {
            assert_eq!(read.unwrap_err(), late(folder, HELD_FOR));
        }
    }

    const HELD_FOR: Duration = Duration::from_millis(50);

    /// Asks for a read of `folder` under `pending`, which must be refused at once by `full`
    /// without being called.
    async fn refused_at_once(pending: &'static Pending, folder: &Path) {
        let called = Arc::new(AtomicBool::new(false));
        let calls = called.clone();
        let began = Instant::now();
        let refused = within_left(pending, folder, PATIENCE, PATIENCE, move |_| {
            calls.store(true, Ordering::SeqCst);
            Ok(())
        })
        .await;
        let took = began.elapsed();
        assert_eq!(refused.unwrap_err(), full(folder));
        assert!(took < HELD_FOR, "{took:?}");
        tokio::time::sleep(HELD_FOR).await;
        assert!(!called.load(Ordering::SeqCst));
    }

    // Verifies: API-host-folder-reads-bounded Q-6
    #[tokio::test]
    async fn a_read_beyond_the_given_up_reads_that_are_pending_fails_at_once_and_is_not_called() {
        let pending = own();
        let folder = Path::new("/mnt/held-sixteen-times/src");
        let held = hold_in(folder, HELD_FOR, 0, pending);
        given_up(pending, folder, MOST_PENDING).await;
        while held.reads() < MOST_PENDING {
            tokio::task::yield_now().await;
        }
        refused_at_once(pending, folder).await;
        assert_eq!(
            full(folder),
            "/mnt/held-sixteen-times/src is not read: 16 reads of folders have not answered yet"
        );
        // Nor did the hold see it.
        assert_eq!(held.reads(), MOST_PENDING);
        // A folder no test holds is refused as well, since the count is of all its reads.
        refused_at_once(pending, Path::new("/mnt/not-held/src")).await;
        drop(held);
    }

    // Verifies: API-host-folder-reads-bounded Q-6
    #[tokio::test]
    async fn reads_that_run_count_before_they_are_given_up() {
        let pending = own();
        let folder = PathBuf::from("/mnt/held-while-it-runs/src");
        let held = hold_in(&folder, PATIENCE, 0, pending);
        let running: Vec<_> = (0..MOST_PENDING)
            .map(|_| {
                let folder = folder.clone();
                tokio::spawn(async move {
                    within_left(pending, &folder, PATIENCE, PATIENCE, |_| Ok(())).await
                })
            })
            .collect();
        while held.reads() < MOST_PENDING {
            tokio::task::yield_now().await;
        }
        // None of the sixteen was given up yet; each holds its place all the same.
        refused_at_once(pending, Path::new("/mnt/not-held-while-they-run/src")).await;
        drop(held);
        for read in futures_util::future::join_all(running).await {
            assert!(read.unwrap().unwrap().is_ok());
        }
        assert_eq!(*pending.reads(), 0);
    }

    // Verifies: API-host-folder-reads-bounded Q-6
    #[tokio::test]
    async fn a_given_up_read_that_answers_late_frees_its_place() {
        let pending = own();
        let many = Path::new("/mnt/held-fifteen-times/src");
        let one = Path::new("/mnt/held-once/src");
        let held_many = hold_in(many, HELD_FOR, 0, pending);
        let held_one = hold_in(one, HELD_FOR, 0, pending);
        given_up(pending, many, MOST_PENDING - 1).await;
        given_up(pending, one, 1).await;
        let other = Path::new("/mnt/not-held-either/src");
        let refused = within_left(pending, other, PATIENCE, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(refused.unwrap_err(), full(other));
        // The one held read answers once its folder is let go; the next read runs again.
        drop(held_one);
        let began = Instant::now();
        while *pending.reads() == MOST_PENDING {
            assert!(began.elapsed() < Duration::from_secs(5), "never freed");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let answered = within_left(pending, other, PATIENCE, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap().unwrap(), other.join("app"));
        drop(held_many);
    }

    // Verifies: API-host-folder-reads-bounded Q-6
    #[tokio::test]
    async fn a_given_up_read_that_panics_frees_its_place() {
        let pending = own();
        let folder = Path::new("/mnt/panics-late/src");
        let read = within_left(
            pending,
            folder,
            HELD_FOR,
            HELD_FOR,
            |_| -> Result<(), Error> {
                std::thread::sleep(HELD_FOR * 2);
                panic!("a read that panics after it was given up")
            },
        )
        .await;
        assert_eq!(read.unwrap_err(), late(folder, HELD_FOR));
        let began = Instant::now();
        while *pending.reads() > 0 {
            assert!(began.elapsed() < Duration::from_secs(5), "never freed");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    // Verifies: API-host-folder-reads-bounded Q-6
    #[tokio::test]
    async fn a_hold_lets_the_reads_it_was_told_answer_and_holds_the_later_ones() {
        let folder = Path::new("/mnt/held-after-a-read/src");
        let patience = Duration::from_millis(20);
        let held = hold_after(folder, patience, 1);
        let answered = within_folder(folder, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap().unwrap(), folder.join("app"));
        let read = within_folder(folder, PATIENCE, |_| Ok(())).await;
        assert_eq!(read.unwrap_err(), late(folder, patience));
        while held.reads() < 2 {
            tokio::task::yield_now().await;
        }
        drop(held);
    }

    // Verifies: API-host-folder-reads-bounded Q-6
    #[tokio::test]
    async fn a_folder_a_test_holds_is_given_up_under_its_bound_and_no_other() {
        let folder = Path::new("/mnt/held-by-a-test/src");
        let patience = Duration::from_millis(20);
        let held = hold(folder, patience);
        // Its caller's bound gives way to the test's, also for what lies below the folder.
        let began = std::time::Instant::now();
        let read = within_folder(folder, PATIENCE, |_| Ok(())).await;
        assert!(
            began.elapsed() < Duration::from_secs(5),
            "{:?}",
            began.elapsed()
        );
        assert_eq!(read.unwrap_err(), late(folder, patience));
        let below = within_folder(&folder.join(".git"), PATIENCE, |_| Ok(())).await;
        assert_eq!(below.unwrap_err(), late(&folder.join(".git"), patience));
        // Another folder, even one beside it, is read as before.
        let beside = Path::new("/mnt/held-by-a-test/srcs");
        let answered = within_folder(beside, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap().unwrap(), beside.join("app"));
        // Each held read came to the hold; let go, the folder is read again.
        while held.reads() < 2 {
            tokio::task::yield_now().await;
        }
        drop(held);
        let answered = within_folder(folder, PATIENCE, |f| Ok(f.join("app"))).await;
        assert_eq!(answered.unwrap().unwrap(), folder.join("app"));
    }
}
