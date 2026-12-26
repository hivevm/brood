//! The one wait of the API tests: for the state a test reads next, never for a time
//! (`docs/CONVENTIONS.md`, *A test waits for the state it reads next*). A wait looks again every
//! `PACE`, and its deadline only fails a run that hangs.

mod check;

use std::time::{Duration, Instant};

/// How long a wait may take before it fails the test: a bound that only fails a run that hangs,
/// since a loaded runner is slow and still gets there.
pub const HANG: Duration = Duration::from_secs(30);

/// The pause between two looks of a wait.
const PACE: Duration = Duration::from_millis(20);

/// What `look` finds, looked for again until it finds it; `None` once `bound` has passed.
pub async fn within<T>(bound: Duration, mut look: impl AsyncFnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + bound;
    loop {
        if let Some(found) = look().await {
            return Some(found);
        }
        if Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(PACE).await;
    }
}

/// What `look` finds, looked for again until it finds it; past `HANG` the test fails with `what`.
pub async fn found<T>(what: &str, look: impl AsyncFnMut() -> Option<T>) -> T {
    within(HANG, look)
        .await
        .unwrap_or_else(|| panic!("{what}, within {HANG:?}"))
}

/// Waits until `holds` is true; past `HANG` the test fails with `what`.
pub async fn until(what: &str, mut holds: impl AsyncFnMut() -> bool) {
    found(what, async || holds().await.then_some(())).await;
}

#[tokio::test]
async fn a_wait_returns_what_it_found_and_none_past_its_bound() {
    let mut looks = 0;
    let third = within(HANG, async || {
        looks += 1;
        (looks == 3).then_some(looks)
    })
    .await;
    assert_eq!(third, Some(3));
    let never = within(Duration::from_millis(50), async || None::<()>).await;
    assert_eq!(never, None);
}
