//! The names of what an engine test makes: Workspaces, containers, images, and scratch folders.
//! CI runs the engine tests in parallel against one engine, and the tests of one binary share the
//! process id, so a name of a prefix and the process id alone meets another test's where their
//! prefixes meet, and the two remove or start each other's container. The tests of `brood-api`
//! include this module by its path.

/// The name `<case>-<test>-<pid>`: `<test>` is a hash of the name of the test that runs on this
/// thread, and `<pid>` the id of this process, so that no other test and no other run names it.
/// It must be called on the thread of the test, not on a thread or a task the test spawns.
pub fn name(case: &str) -> String {
    let thread = std::thread::current();
    let test = thread.name().unwrap_or_default();
    // The test harness names each test's thread by the test's path, as `a::b_c`.
    let is_test = test != "main"
        && !test.is_empty()
        && test
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == ':');
    assert!(
        is_test,
        "a name is taken on the thread of a test, not on {test:?}"
    );
    // FNV-1a, which the same test name hashes alike in every run.
    let hash = test.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    format!("{case}-{hash:08x}-{}", std::process::id())
}
