//! An Exec Tunnel that stays idle for ten minutes still carries a call. Too slow for the
//! integration job, it runs in .github/workflows/idle-tunnel.yml, through
//! `scripts/check-integration.sh --idle`, which builds the server binaries and sets
//! BROOD_SERVER_DIR. BROOD_IDLE_SECONDS shortens the wait for a trial run.
//! Verifies: Q-3 API-grpc-over-exec-tunnel

use std::time::Duration;

use bollard::Docker;
use bollard::models::ContainerCreateBody;
use bollard::query_parameters::{CreateImageOptionsBuilder, RemoveContainerOptionsBuilder};
use brood_client::Session;
use brood_core::{DockerBackend, open_tunnel};
use futures_util::StreamExt;

/// A plain image without NUC or Dev Container metadata.
const IMAGE: &str = "debian:bookworm-slim";
/// The idle period Q-3 names.
const IDLE: Duration = Duration::from_secs(600);

/// A container that sleeps, removed when the test ends.
struct Container {
    docker: Docker,
    id: String,
}

impl Container {
    async fn sleeping() -> Self {
        let docker = Docker::connect_with_defaults().expect("a container engine");
        let mut pull = docker.create_image(
            Some(CreateImageOptionsBuilder::new().from_image(IMAGE).build()),
            None,
            None,
        );
        while let Some(step) = pull.next().await {
            step.expect("pull the image");
        }
        let body = ContainerCreateBody {
            image: Some(IMAGE.to_string()),
            cmd: Some(vec!["sleep".into(), "infinity".into()]),
            ..Default::default()
        };
        let id = docker
            .create_container(None, body)
            .await
            .expect("create")
            .id;
        docker.start_container(&id, None).await.expect("start");
        Self { docker, id }
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        let (docker, id) = (self.docker.clone(), self.id.clone());
        let _ = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(runtime) = runtime {
                let options = RemoveContainerOptionsBuilder::new().force(true).build();
                let _ = runtime.block_on(docker.remove_container(&id, Some(options)));
            }
        })
        .join();
    }
}

#[tokio::test]
#[ignore = "idles ten minutes; scripts/check-integration.sh --idle runs it"]
async fn idle_tunnel_carries_a_ping_after_ten_minutes() {
    let idle = std::env::var("BROOD_IDLE_SECONDS")
        .ok()
        .map(|s| Duration::from_secs(s.parse().expect("BROOD_IDLE_SECONDS is a number")))
        .unwrap_or(IDLE);
    let server_dir = std::env::var("BROOD_SERVER_DIR")
        .expect("BROOD_SERVER_DIR is unset; run scripts/check-integration.sh --idle");
    let container = Container::sleeping().await;
    let backend = DockerBackend::connect().expect("engine");
    let tunnel = open_tunnel(&backend, &container.id, server_dir.as_ref())
        .await
        .expect("tunnel");
    let mut session = Session::connect(tunnel).await.expect("handshake");
    assert_eq!(
        session.ping(0).await.expect("ping before the idle period"),
        0
    );

    tokio::time::sleep(idle).await;

    // The same session, so the same tunnel: no reconnect stands between the two calls.
    let answer = tokio::time::timeout(Duration::from_secs(10), session.ping(1)).await;
    match answer {
        Ok(Ok(sequence)) => assert_eq!(sequence, 1),
        Ok(Err(e)) => panic!("the ping after {} s idle failed: {e}", idle.as_secs()),
        Err(_) => panic!(
            "the ping after {} s idle got no answer in 10 s",
            idle.as_secs()
        ),
    }
}
