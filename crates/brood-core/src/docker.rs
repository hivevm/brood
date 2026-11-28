//! The Backend of the Docker Engine API through bollard, which serves Podman's and Kiri's
//! compatible APIs too (ARC-backends-behind-one-trait §3).

use bollard::Docker;
use bollard::container::LogOutput;
use bollard::exec::StartExecResults;
use bollard::models::ExecConfig;
use bollard::query_parameters::UploadToContainerOptionsBuilder;
use bytes::Bytes;
use futures_util::StreamExt;
use tokio_util::io::StreamReader;

use crate::{Backend, ContainerInfo, CoreError, Tunnel};

/// The Docker Backend, connected to the socket `DOCKER_HOST` or the platform's default names.
pub struct DockerBackend {
    docker: Docker,
}

impl DockerBackend {
    /// Connects to the engine `DOCKER_HOST` names, or to the platform's default socket.
    pub fn connect() -> Result<Self, CoreError> {
        Docker::connect_with_defaults()
            .map(|docker| Self { docker })
            .map_err(engine)
    }
}

fn engine(error: bollard::errors::Error) -> CoreError {
    CoreError::Engine(error.to_string())
}

impl Backend for DockerBackend {
    async fn inspect(&self, container: &str) -> Result<ContainerInfo, CoreError> {
        let inspect = self
            .docker
            .inspect_container(container, None)
            .await
            .map_err(engine)?;
        let id = inspect.id.unwrap_or_else(|| container.to_string());
        let image = inspect.image.unwrap_or_default();
        let architecture = self
            .docker
            .inspect_image(&image)
            .await
            .map_err(engine)?
            .architecture
            .unwrap_or_default();
        let labels = inspect.config.and_then(|c| c.labels).unwrap_or_default();
        let remote_user = labels
            .get("devcontainer.metadata")
            .and_then(|m| remote_user(m));
        Ok(ContainerInfo {
            id,
            architecture,
            remote_user,
        })
    }

    async fn upload(&self, container: &str, archive: Vec<u8>) -> Result<(), CoreError> {
        let options = UploadToContainerOptionsBuilder::new().path("/").build();
        self.docker
            .upload_to_container(
                container,
                Some(options),
                bollard::body_full(Bytes::from(archive)),
            )
            .await
            .map_err(engine)
    }

    async fn exec(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
    ) -> Result<Tunnel, CoreError> {
        let config = ExecConfig {
            attach_stdin: Some(true),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            tty: Some(false),
            cmd: Some(command),
            user,
            ..Default::default()
        };
        let exec = self
            .docker
            .create_exec(container, config)
            .await
            .map_err(engine)?;
        match self
            .docker
            .start_exec(&exec.id, None)
            .await
            .map_err(engine)?
        {
            StartExecResults::Attached { output, input } => {
                // The engine multiplexes both output streams; only standard output carries the
                // tunnel, and the server's log goes to brood's standard error.
                let stdout = output.filter_map(|frame| async move {
                    match frame {
                        Ok(LogOutput::StdOut { message } | LogOutput::Console { message }) => {
                            Some(Ok(message))
                        }
                        Ok(LogOutput::StdErr { message }) => {
                            eprint!("brood-server: {}", String::from_utf8_lossy(&message));
                            None
                        }
                        Ok(LogOutput::StdIn { .. }) => None,
                        Err(e) => Some(Err(std::io::Error::other(e))),
                    }
                });
                Ok(Box::pin(tokio::io::join(
                    StreamReader::new(Box::pin(stdout)),
                    input,
                )))
            }
            StartExecResults::Detached => {
                Err(CoreError::Engine("the exec started detached".into()))
            }
        }
    }
}

/// The last `remoteUser` of a `devcontainer.metadata` label, a JSON array of objects in which a
/// later entry overrides an earlier one.
fn remote_user(metadata: &str) -> Option<String> {
    let entries: serde_json::Value = serde_json::from_str(metadata).ok()?;
    let entries = match entries {
        serde_json::Value::Array(a) => a,
        single => vec![single],
    };
    entries.iter().rev().find_map(|e| {
        e.get("remoteUser")
            .and_then(|u| u.as_str())
            .map(String::from)
    })
}

#[cfg(test)]
mod tests {
    use super::remote_user;

    #[test]
    fn remote_user_takes_the_last_entry_that_names_one() {
        let metadata = r#"[{"remoteUser":"root"},{"id":"feature"},{"remoteUser":"vscode"},{}]"#;
        assert_eq!(remote_user(metadata).as_deref(), Some("vscode"));
    }

    #[test]
    fn remote_user_is_none_without_an_entry_or_with_bad_json() {
        assert_eq!(remote_user(r#"[{"id":"x"}]"#), None);
        assert_eq!(remote_user("not json"), None);
    }
}
