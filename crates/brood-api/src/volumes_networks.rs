//! The volumes and networks of the engine, watched and never changed: each with the containers that
//! use it, and the size of each volume (API-volumes-networks-watched-read-only).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{WebSocket, WebSocketUpgrade};
use axum::response::Response;
use brood_core::{Backend, ContainerEntry, NetworkEntry, VolumeEntry};

use crate::Shared;
use crate::containers::{AbortOnDrop, by_name, foreign, send_on_change, sorted};

/// How often the stream of the volumes reads their sizes (§3).
const SIZE_EVERY: Duration = Duration::from_secs(60);

/// The volumes Brood creates itself (§2).
const BROODS_OWN: [&str; 2] = [brood_core::git::VOLUME, brood_core::features::VOLUME];

/// The containers that use something, as §3 names them.
fn users<'a>(using: impl Iterator<Item = &'a ContainerEntry>) -> Vec<serde_json::Value> {
    using
        .map(|c| serde_json::json!({ "id": c.id, "name": c.name, "brood": !foreign(c) }))
        .collect()
}

fn volume_json(
    v: &VolumeEntry,
    containers: &[ContainerEntry],
    sizes: &HashMap<String, i64>,
) -> serde_json::Value {
    serde_json::json!({
        "name": v.name,
        "driver": v.driver,
        "scope": v.scope,
        "mountpoint": v.mountpoint,
        "created": v.created,
        "labels": v.labels,
        "brood": BROODS_OWN.contains(&v.name.as_str()),
        "size": sizes.get(&v.name),
        "containers": users(containers.iter().filter(|c| c.volumes.contains(&v.name))),
    })
}

fn network_json(n: &NetworkEntry, containers: &[ContainerEntry]) -> serde_json::Value {
    serde_json::json!({
        "id": n.id,
        "name": n.name,
        "driver": n.driver,
        "scope": n.scope,
        "internal": n.internal,
        "created": n.created,
        "labels": n.labels,
        "subnets": n.subnets.iter().map(|s| serde_json::json!({
            "subnet": s.subnet,
            "gateway": s.gateway,
        })).collect::<Vec<_>>(),
        "containers": users(containers.iter().filter(|c| c.networks.contains(&n.name))),
    })
}

/// `GET /api/v1/volumes`: the stream of the volumes (§3).
pub(crate) async fn volumes<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(move |socket| send_volumes(socket, shared))
}

async fn send_volumes<B: Backend + 'static>(socket: WebSocket, shared: Arc<Shared<B>>) {
    // The sizes come from a task of their own: `/system/df` takes seconds.
    let (measured, sizes_in) = tokio::sync::mpsc::channel(1);
    let _stop = AbortOnDrop(tokio::spawn(measure(shared.clone(), measured)));
    let list = async |backend: &B| {
        let (volumes, containers) = tokio::join!(backend.volumes(), sorted(backend));
        let mut volumes = volumes.map_err(|e| e.to_string())?;
        volumes.sort_by_cached_key(|v| by_name(&v.name, ""));
        Ok((volumes, containers?))
    };
    send_on_change(socket, &shared.backend, list, sizes_in, |(volumes, containers), sizes| {
        serde_json::json!({
            "volumes": volumes.iter().map(|v| volume_json(v, containers, sizes)).collect::<Vec<_>>(),
        })
    })
    .await;
}

/// Reads the size of each volume, at once and then every 60 seconds. Where the engine fails, the
/// sizes last read stay.
async fn measure<B: Backend>(
    shared: Arc<Shared<B>>,
    out: tokio::sync::mpsc::Sender<HashMap<String, i64>>,
) {
    loop {
        if let Ok(sizes) = shared.backend.volume_sizes().await
            && out.send(sizes).await.is_err()
        {
            return;
        }
        tokio::time::sleep(SIZE_EVERY).await;
    }
}

/// `GET /api/v1/networks`: the stream of the networks (§4).
pub(crate) async fn networks<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(move |socket| send_networks(socket, shared))
}

async fn send_networks<B: Backend + 'static>(socket: WebSocket, shared: Arc<Shared<B>>) {
    let list = async |backend: &B| {
        let (networks, containers) = tokio::join!(backend.networks(), sorted(backend));
        let mut networks = networks.map_err(|e| e.to_string())?;
        networks.sort_by_cached_key(|n| by_name(&n.name, &n.id));
        Ok((networks, containers?))
    };
    // Nothing comes beside the list: the sender is dropped at once.
    let (_, nothing) = tokio::sync::mpsc::channel::<()>(1);
    send_on_change(socket, &shared.backend, list, nothing, |(networks, containers), _| {
        serde_json::json!({
            "networks": networks.iter().map(|n| network_json(n, containers)).collect::<Vec<_>>(),
        })
    })
    .await;
}
