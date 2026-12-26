//! The guard of running Sessions before a Workspace ends by a stop, a rebuild, or a removal, for
//! every UI alike (ARC-start-removal-steps-in-core §4).

use std::fmt;
use std::future::Future;

use crate::workspace::Workspace;

/// The Sessions that run in `found`, which a stop, a rebuild, or a removal would end, as `list`
/// gives them. Without `force`, a running Workspace's are listed; any other's are none, and so are
/// those of one that goes on with `force`.
///
/// A paused Workspace, and one whose Sessions cannot be listed, is refused with the reason. The
/// reason names no option to go on: each UI adds its own, such as `--force` or `force=true`.
pub async fn sessions<S, E, Listed>(
    found: &Workspace,
    force: bool,
    list: impl FnOnce() -> Listed,
) -> Result<Vec<S>, String>
where
    Listed: Future<Output = Result<Vec<S>, E>>,
    E: fmt::Display,
{
    let unlisted =
        |why: &dyn fmt::Display| format!("cannot list the Sessions of '{}': {why}", found.name);
    if force {
        return Ok(Vec::new());
    }
    match found.state.as_str() {
        "running" => list().await.map_err(|e| unlisted(&e)),
        "paused" => Err(unlisted(&"it is paused")),
        _ => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-start-removal-steps-in-core
    use super::*;

    fn workspace(state: &str) -> Workspace {
        Workspace {
            name: "alpha".into(),
            source: "/src/alpha".into(),
            state: state.into(),
            container: "1".into(),
            display: false,
            logins: None,
            git: None,
            claude_data: None,
            again: Default::default(),
        }
    }

    /// `sessions` of a Workspace in `state`, with `force`, whose list gives `listed`; and whether
    /// it was asked for the list.
    async fn guarded(
        state: &str,
        force: bool,
        listed: Result<Vec<u32>, &str>,
    ) -> (Result<Vec<u32>, String>, bool) {
        let asked = std::cell::Cell::new(false);
        let found = workspace(state);
        let answer = sessions(&found, force, || {
            asked.set(true);
            async { listed }
        })
        .await;
        (answer, asked.get())
    }

    #[tokio::test]
    async fn a_workspace_that_does_not_run_ends_without_a_list() {
        for state in ["exited", "created", "restarting", ""] {
            assert_eq!(guarded(state, false, Err("x")).await, (Ok(vec![]), false));
        }
    }

    #[tokio::test]
    async fn a_paused_workspace_is_refused_without_a_list_and_without_an_option() {
        let (answer, asked) = guarded("paused", false, Ok(vec![])).await;
        let reason = answer.unwrap_err();
        assert_eq!(reason, "cannot list the Sessions of 'alpha': it is paused");
        assert!(!asked);
    }

    #[tokio::test]
    async fn a_running_workspace_whose_sessions_cannot_be_listed_is_refused_with_why() {
        let (answer, asked) = guarded("running", false, Err("no answer")).await;
        assert_eq!(
            answer.unwrap_err(),
            "cannot list the Sessions of 'alpha': no answer"
        );
        assert!(asked);
    }

    #[tokio::test]
    async fn a_running_workspace_gives_its_sessions_to_the_caller() {
        assert_eq!(
            guarded("running", false, Ok(vec![3, 5])).await,
            (Ok(vec![3, 5]), true)
        );
        assert_eq!(
            guarded("running", false, Ok(vec![])).await,
            (Ok(vec![]), true)
        );
    }

    #[tokio::test]
    async fn force_ends_any_workspace_without_a_list() {
        for state in ["running", "paused", "exited"] {
            assert_eq!(guarded(state, true, Err("x")).await, (Ok(vec![]), false));
        }
    }
}
