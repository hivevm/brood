//! The lifecycle commands that run in a Workspace through the Brood Server, for `brood up` and
//! the API's start alike (SEC-lifecycle-and-host-commands §2, §3, §5).

use brood_client::{Connection, ProcessEvent};
use brood_core::Command;
use brood_core::workspace::Phase;

/// Runs `commands` in order in `folder`, each as its property names it, reporting each phase
/// and the output as it comes. The entries of an object run in parallel. The first command that
/// fails ends the run with an error naming it and its status.
pub async fn run(
    connection: &mut Connection,
    commands: &[(String, Command)],
    folder: &str,
    progress: &(dyn Fn(Phase) + Send + Sync),
) -> Result<(), String> {
    for (property, command) in commands {
        let entries: Vec<(String, Vec<String>)> = match command {
            Command::Parallel(entries) => entries
                .iter()
                .filter_map(|(name, c)| c.argv().map(|argv| (format!("{property} {name}"), argv)))
                .collect(),
            simple => vec![(property.clone(), simple.argv().unwrap_or_default())],
        };
        let mut started = Vec::new();
        for (name, argv) in entries {
            progress(Phase::RunningCommand(name.clone()));
            // In the login shell's environment, with no input to wait for (§2).
            let process = connection
                .run_in_login_shell(&argv, &[], folder)
                .await
                .map_err(|e| format!("the {name} could not start: {e}"))?;
            process
                .control()
                .close_stdin()
                .await
                .map_err(|e| format!("the {name} could not start: {e}"))?;
            started.push((name, process));
        }
        let runs = started.into_iter().map(|(name, mut process)| async move {
            loop {
                match process.next().await {
                    Ok(Some(ProcessEvent::Stdout(data) | ProcessEvent::Stderr(data))) => {
                        progress(Phase::Output(String::from_utf8_lossy(&data).into_owned()));
                    }
                    Ok(Some(ProcessEvent::Exit(status))) => {
                        let status = status.as_shell_status();
                        return if status == 0 {
                            Ok(())
                        } else {
                            Err(format!("the {name} ended with {status}"))
                        };
                    }
                    // A bound process is no Session, which another client could take over.
                    Ok(Some(ProcessEvent::TakenOver)) | Ok(None) => {
                        return Err(format!("the {name} ended without a status"));
                    }
                    Err(e) => return Err(format!("the {name} failed: {e}")),
                }
            }
        });
        for result in futures_util::future::join_all(runs).await {
            result?;
        }
    }
    Ok(())
}
