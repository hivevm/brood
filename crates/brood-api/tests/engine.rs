//! The terminal of the API against a real container, through the Docker Backend and the Brood
//! Server placed in it. Run by scripts/check-integration.sh, which builds the server binaries and
//! sets BROOD_SERVER_DIR.
//! Verifies: G-12 API-ui-through-local-http-api

use std::collections::HashMap;
use std::time::Duration;

use bollard::Docker;
use bollard::models::ContainerCreateBody;
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, CreateImageOptionsBuilder, RemoveContainerOptionsBuilder,
};
use brood_core::DockerBackend;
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
        let mut pull = docker.create_image(
            Some(CreateImageOptionsBuilder::new().from_image(IMAGE).build()),
            None,
            None,
        );
        while let Some(step) = pull.next().await {
            step.expect("pull the image");
        }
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
    let name = format!("brood-api-engine-{}", std::process::id());
    let _container = Labelled::start(&name).await;
    let listener = brood_api::bind(0).await.unwrap();
    let address = listener.local_addr().unwrap();
    let token = brood_api::new_token().unwrap();
    let backend = DockerBackend::connect().expect("engine");
    tokio::spawn(brood_api::serve(
        listener,
        backend,
        brood_core::server_dir().unwrap(),
        token.clone(),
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
}
