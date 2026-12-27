//! The terminal of the API against a real container, through the Docker Backend and the Brood
//! Server placed in it. Run by scripts/check-integration.sh, which builds the server binaries and
//! sets BROOD_SERVER_DIR.
//! Verifies: G-36 API-ui-through-local-http-api

#[path = "../../brood-cli/tests/unique/mod.rs"]
mod unique;

use std::collections::HashMap;
use std::time::Duration;

use bollard::Docker;
use bollard::models::ContainerCreateBody;
use bollard::query_parameters::{CreateContainerOptionsBuilder, RemoveContainerOptionsBuilder};
use brood_core::{Backend, DockerBackend};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

const IMAGE: &str = "debian:bookworm-slim";

/// A running container labelled as the Workspace `name`, removed at the end.
struct Labelled {
    docker: Docker,
    id: String,
}

impl Labelled {
    async fn start(name: &str) -> Self {
        let docker = Docker::connect_with_defaults().expect("engine");
        brood_core::Backend::pull(
            &brood_core::DockerBackend::connect().expect("engine"),
            IMAGE,
        )
        .await
        .expect("pull the image");
        let body = ContainerCreateBody {
            image: Some(IMAGE.into()),
            cmd: Some(vec!["sleep".into(), "infinity".into()]),
            labels: Some(HashMap::from([
                ("brood.workspace".to_string(), name.to_string()),
                (
                    "brood.source".to_string(),
                    "/brood-api-engine-test".to_string(),
                ),
            ])),
            ..Default::default()
        };
        let options = CreateContainerOptionsBuilder::new().name(name).build();
        let id = docker
            .create_container(Some(options), body)
            .await
            .expect("create")
            .id;
        docker.start_container(&id, None).await.expect("start");
        Self { docker, id }
    }
}

impl Drop for Labelled {
    fn drop(&mut self) {
        let (docker, id) = (self.docker.clone(), self.id.clone());
        let _ = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    let options = RemoveContainerOptionsBuilder::new().force(true).build();
                    let _ = docker.remove_container(&id, Some(options)).await;
                });
        })
        .join();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a container engine"]
async fn the_api_opens_a_terminal_of_a_real_workspace() {
    let name = unique::name("brood-api-engine");
    let _container = Labelled::start(&name).await;
    let listener = brood_api::bind(0).await.unwrap();
    let address = listener.local_addr().unwrap();
    let token = brood_api::new_token().unwrap();
    let backend = DockerBackend::connect().expect("engine");
    tokio::spawn(brood_api::serve(
        listener,
        backend,
        brood_api::Settings::new(brood_core::servers().unwrap(), token.clone()),
        Box::new(|| Box::pin(async { None })),
    ));

    let mut request = format!("ws://{address}/api/v1/workspaces/{name}/terminal?rows=24&cols=80")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("Authorization", format!("Bearer {token}").parse().unwrap());
    let (mut socket, _) = tokio_tungstenite::connect_async(request)
        .await
        .expect("the terminal");
    socket
        .send(Message::Binary(
            b"echo \"[$((6*7))] $(id -un)\"; exit\n".to_vec().into(),
        ))
        .await
        .unwrap();
    let mut seen = String::new();
    let read = async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Binary(data))) => seen.push_str(&String::from_utf8_lossy(&data)),
                // The terminal names its Session first (API-sessions-resume-where-stopped §10).
                Some(Ok(Message::Text(text))) if text.starts_with(r#"{"session":"#) => {}
                Some(Ok(Message::Text(text))) => return text.to_string(),
                other => panic!("the terminal ended without its exit: {other:?}; seen {seen:?}"),
            }
        }
    };
    let exit = tokio::time::timeout(Duration::from_secs(30), read)
        .await
        .expect("the shell ended within 30 s");
    assert!(seen.contains("[42] root"), "{seen:?}");
    assert_eq!(exit, r#"{"exit":{"code":0,"signal":0}}"#);

    // The engine measures what the container holds (API-container-storage-measured-on-demand).
    let backend = DockerBackend::connect().expect("engine");
    let container = brood_core::workspace::find(&backend, &name)
        .await
        .unwrap()
        .container;
    let storage = backend.storage(&container).await.unwrap().expect("there");
    let (writable, total) = (storage.writable.unwrap(), storage.total.unwrap());
    assert!(
        writable > 0,
        "the Brood Server was placed in it: {storage:?}"
    );
    assert!(total > writable, "the image counts too: {storage:?}");
    let missing = format!("{name}-missing");
    assert_eq!(backend.storage(&missing).await.unwrap(), None);
}

/// Removes the Workspaces whose source lies under its folder, and the folder, when dropped.
struct Cleanup(std::path::PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        clean(&self.0);
    }
}

/// Removes the Workspaces whose source lies under `root`, and `root`.
fn clean(root: &std::path::Path) {
    let root = root.to_path_buf();
    let _ = std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let docker = Docker::connect_with_defaults().expect("engine");
                let filters = HashMap::from([("label", vec!["brood.workspace"])]);
                let options = bollard::query_parameters::ListContainersOptionsBuilder::new()
                    .all(true)
                    .filters(&filters)
                    .build();
                for c in docker
                    .list_containers(Some(options))
                    .await
                    .unwrap_or_default()
                {
                    let source = c
                        .labels
                        .as_ref()
                        .and_then(|l| l.get("brood.source"))
                        .cloned()
                        .unwrap_or_default();
                    if let (true, Some(id)) =
                        (source.starts_with(&root.display().to_string()), c.id)
                    {
                        let options = RemoveContainerOptionsBuilder::new().force(true).build();
                        let _ = docker.remove_container(&id, Some(options)).await;
                    }
                }
            });
        let _ = std::fs::remove_dir_all(&root);
    })
    .join();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a container engine"]
async fn the_api_starts_a_workspace_and_runs_claude_code_in_it() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(unique::name("brood-api-start"));
    let _ = std::fs::remove_dir_all(&root);
    // The Workspace is removed however the test ends.
    let _cleanup = Cleanup(root.clone());
    let name = unique::name("brood-api-start");
    let folder = root.join(&name);
    let stub = root.join("stub");
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    std::fs::create_dir_all(&stub).unwrap();
    std::fs::write(
        stub.join("claude"),
        "#!/bin/sh\nprintf 'stub[%s] in %s\\n' \"$*\" \"$(pwd)\"\nexit 7\n",
    )
    .unwrap();
    std::fs::set_permissions(stub.join("claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        folder.join(".devcontainer/devcontainer.json"),
        format!(
            r#"{{ "image": "{IMAGE}", "mounts": [ "source={},target=/usr/local/bin,type=bind,readonly" ] }}"#,
            stub.display()
        ),
    )
    .unwrap();

    let listener = brood_api::bind(0).await.unwrap();
    let address = listener.local_addr().unwrap();
    let token = brood_api::new_token().unwrap();
    let mut settings = brood_api::Settings::new(brood_core::servers().unwrap(), token.clone());
    let home = root.join("home").display().to_string();
    settings.env = std::sync::Arc::new(move |n| (n == "HOME").then(|| home.clone()));
    tokio::spawn(brood_api::serve(
        listener,
        DockerBackend::connect().expect("engine"),
        settings,
        Box::new(|| Box::pin(async { None })),
    ));

    // Start the folder through the API's stream.
    let mut request = format!("ws://{address}/api/v1/start")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("Authorization", format!("Bearer {token}").parse().unwrap());
    let (mut socket, _) = tokio_tungstenite::connect_async(request)
        .await
        .expect("the stream");
    let start = serde_json::json!({ "source": folder.display().to_string() });
    socket
        .send(Message::Text(start.to_string().into()))
        .await
        .unwrap();
    let done = tokio::time::timeout(Duration::from_secs(300), async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    let message: serde_json::Value = serde_json::from_str(&text).unwrap();
                    if message.get("phase").is_none() {
                        return message;
                    }
                }
                other => panic!("the start ended without a result: {other:?}"),
            }
        }
    })
    .await
    .expect("the start ended within 5 minutes");
    let started = done["done"]["name"].as_str().map(String::from);

    // Run the stub of Claude Code headless through the API.
    let body = r#"{ "prompt": "say hi" }"#;
    let raw = async {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        let request = format!(
            "POST /api/v1/workspaces/{name}/claude HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
             Authorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).await.unwrap();
        raw
    }
    .await;
    assert_eq!(started.as_deref(), Some(name.as_str()), "{done}");
    // The stub on the PATH counts as Claude Code: nothing is installed.
    assert_eq!(done["done"]["claude"]["state"], "present", "{done}");
    assert!(raw.starts_with("HTTP/1.1 200"), "{raw}");
    assert!(
        raw.contains(&format!("stub[-p say hi] in /workspaces/{name}")),
        "{raw}"
    );
    assert!(raw.contains(r#""code":7"#), "{raw}");
}

/// Removes a container with its anonymous volumes when dropped, where the test left it.
struct Left {
    id: String,
    volume: Option<String>,
}

impl Drop for Left {
    fn drop(&mut self) {
        let (id, volume) = (self.id.clone(), self.volume.clone());
        let _ = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    let docker = Docker::connect_with_defaults().expect("engine");
                    let options = RemoveContainerOptionsBuilder::new()
                        .force(true)
                        .v(true)
                        .build();
                    let _ = docker.remove_container(&id, Some(options)).await;
                    if let Some(volume) = volume {
                        let none = None::<bollard::query_parameters::RemoveVolumeOptions>;
                        let _ = docker.remove_volume(&volume, none).await;
                    }
                });
        })
        .join();
    }
}

// Verifies: API-foreign-containers-started-stopped-removed
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a container engine"]
async fn the_backend_stops_starts_and_removes_a_container_and_keeps_its_anonymous_volume() {
    let backend = DockerBackend::connect().expect("engine");
    backend.pull(IMAGE).await.expect("pull the image");
    let docker = Docker::connect_with_defaults().expect("engine");
    let create = async |auto_remove: bool| {
        let body = ContainerCreateBody {
            image: Some(IMAGE.into()),
            // The shell ends by the signal of the stop, so that the test waits for no kill.
            cmd: Some(
                [
                    "sh",
                    "-c",
                    "trap 'exit 0' TERM; while :; do sleep 0.1; done",
                ]
                .map(String::from)
                .into(),
            ),
            host_config: Some(bollard::models::HostConfig {
                auto_remove: Some(auto_remove),
                mounts: Some(vec![bollard::models::Mount {
                    target: Some("/kept".into()),
                    typ: Some(bollard::models::MountType::VOLUME),
                    ..Default::default()
                }]),
                ..Default::default()
            }),
            ..Default::default()
        };
        let options = None::<bollard::query_parameters::CreateContainerOptions>;
        let id = docker
            .create_container(options, body)
            .await
            .expect("create")
            .id;
        let mut left = Left { id, volume: None };
        backend.start(&left.id).await.expect("start");
        let inspect = docker.inspect_container(&left.id, None).await.unwrap();
        left.volume = inspect.mounts.unwrap_or_default()[0].name.clone();
        left
    };
    let state = async |id: &str| {
        let entries = backend.containers().await.unwrap();
        entries.into_iter().find(|c| c.id == id).map(|c| c.state)
    };

    let kept = create(false).await;
    assert!(!backend.removed_once_stopped(&kept.id).await.unwrap());
    assert!(
        backend.remove_stopped(&kept.id).await.is_err(),
        "the engine refuses the removal of a running container"
    );
    assert_eq!(state(&kept.id).await.as_deref(), Some("running"));
    backend.stop(&kept.id).await.unwrap();
    assert_eq!(state(&kept.id).await.as_deref(), Some("exited"));
    backend.start(&kept.id).await.unwrap();
    assert_eq!(state(&kept.id).await.as_deref(), Some("running"));
    backend.stop(&kept.id).await.unwrap();
    backend.remove_stopped(&kept.id).await.unwrap();
    assert_eq!(state(&kept.id).await, None);
    let volume = kept.volume.as_deref().expect("an anonymous volume");
    let volumes = backend.volumes().await.unwrap();
    assert!(volumes.iter().any(|v| v.name == volume), "{volume} is gone");

    let passing = create(true).await;
    assert!(backend.removed_once_stopped(&passing.id).await.unwrap());
}
