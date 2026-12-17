//! The containers Brood did not start: their list with each running one's use, the logs of one,
//! and its start, stop, and removal (API-foreign-containers-started-stopped-removed).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::workspace::active;
use brood_core::{Backend, ContainerEntry, CoreError, LogPart, PublishedPort};
use futures_util::StreamExt;
use serde::Deserialize;

use crate::{POLL, Refusal, Shared, error, usage};

/// How often the stream of the containers counts what each running one uses (§3).
const COUNT_EVERY: Duration = Duration::from_secs(5);

/// The last lines of a container's logs its stream sends first (§4).
const TAIL: usize = 200;

/// Whether Brood did not start the container: it is no Workspace and no helper (§1).
pub(crate) fn foreign(entry: &ContainerEntry) -> bool {
    !entry.labels.contains_key("brood.workspace") && !entry.labels.contains_key("brood.helper")
}

/// What a list is sorted by: the name, its case ignored first, and the id where names are equal.
/// The engine answers the same list in another order each time.
pub(crate) fn by_name(name: &str, id: &str) -> (String, String, String) {
    (name.to_lowercase(), name.into(), id.into())
}

/// Every container of the engine, sorted by name, each with its ports sorted.
pub(crate) async fn sorted<B: Backend>(backend: &B) -> Result<Vec<ContainerEntry>, String> {
    let mut entries = backend.containers().await.map_err(|e| e.to_string())?;
    entries.sort_by_cached_key(|c| by_name(&c.name, &c.id));
    for entry in &mut entries {
        entry.ports.sort_by(|a, b| {
            let key = |p: &PublishedPort| (p.container_port, p.host_port);
            key(a)
                .cmp(&key(b))
                .then_with(|| a.protocol.cmp(&b.protocol))
                .then_with(|| a.host_ip.cmp(&b.host_ip))
        });
    }
    Ok(entries)
}

/// The foreign containers of the engine, sorted by name.
async fn foreign_of<B: Backend>(backend: &B) -> Result<Vec<ContainerEntry>, String> {
    Ok(sorted(backend).await?.into_iter().filter(foreign).collect())
}

/// The foreign container with the id or the name `id`, or the refusal: 404 where none is, 502 for
/// an engine that failed.
pub(crate) async fn foreign_named<B: Backend>(
    backend: &B,
    id: &str,
) -> Result<ContainerEntry, Refusal> {
    foreign_of(backend)
        .await
        .map_err(|e| Refusal(StatusCode::BAD_GATEWAY, e))?
        .into_iter()
        .find(|e| e.id == id || e.name == id)
        .ok_or_else(|| {
            Refusal(
                StatusCode::NOT_FOUND,
                format!("no container Brood did not start is named {id}"),
            )
        })
}

/// The JSON of a container as docs/API.md describes it, with its count where one was read.
fn json(entry: &ContainerEntry, count: Option<&serde_json::Value>) -> serde_json::Value {
    serde_json::json!({
        "id": entry.id,
        "name": entry.name,
        "image": entry.image,
        "state": entry.state,
        "status": entry.status,
        "created": entry.created,
        "labels": entry.labels,
        "ports": entry.ports.iter().map(|p| serde_json::json!({
            "containerPort": p.container_port,
            "protocol": p.protocol,
            "hostIp": p.host_ip,
            "hostPort": p.host_port,
        })).collect::<Vec<_>>(),
        "usage": count.filter(|_| entry.state == "running"),
    })
}

/// `GET /api/v1/containers`: the stream of the foreign containers (§3).
pub(crate) async fn stream<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(move |socket| send_containers(socket, shared))
}

async fn send_containers<B: Backend + 'static>(socket: WebSocket, shared: Arc<Shared<B>>) {
    // The counts come from a task of their own, so that the list never waits for the engine's
    // second sample of each count.
    let (counted, counts_in) = tokio::sync::mpsc::channel(1);
    let _stop = AbortOnDrop(tokio::spawn(count(shared.clone(), counted)));
    let list = async |backend: &B| foreign_of(backend).await;
    send_on_change(socket, &shared.backend, list, counts_in, |entries, counts| {
        serde_json::json!({
            "containers": entries.iter().map(|e| json(e, counts.get(&e.id))).collect::<Vec<_>>(),
        })
    })
    .await;
}

/// Asks `list` every second, and sends what `render` makes of it and of what last came on
/// `beside` whenever that changes. An error of the engine is sent as the events stream sends it.
/// Ends when the client closes the socket.
pub(crate) async fn send_on_change<B: Backend, T, S: Default>(
    mut socket: WebSocket,
    backend: &B,
    list: impl AsyncFn(&B) -> Result<T, String>,
    mut beside: tokio::sync::mpsc::Receiver<S>,
    render: impl Fn(&T, &S) -> serde_json::Value,
) {
    let mut listed: Option<Result<T, String>> = None;
    let mut extra = S::default();
    let mut last: Option<serde_json::Value> = None;
    let mut tick = tokio::time::interval(POLL);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = tick.tick() => listed = Some(list(backend).await),
            Some(now) = beside.recv() => extra = now,
            // What the client sends is ignored.
            message = socket.recv() => match message {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                Some(Ok(_)) => continue,
            },
        }
        let message = match &listed {
            None => continue,
            Some(Ok(value)) => render(value, &extra),
            Some(Err(e)) => serde_json::json!({ "error": e }),
        };
        if last.as_ref() != Some(&message) {
            if socket
                .send(Message::Text(message.to_string().into()))
                .await
                .is_err()
            {
                return;
            }
            last = Some(message);
        }
    }
}

/// Counts what each running foreign container uses, at once and then every 5 seconds, as
/// API-workspace-usage §1 reads it; a count that failed carries its error.
async fn count<B: Backend>(
    shared: Arc<Shared<B>>,
    out: tokio::sync::mpsc::Sender<HashMap<String, serde_json::Value>>,
) {
    loop {
        let running: Vec<ContainerEntry> = foreign_of(&shared.backend)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.state == "running")
            .collect();
        let read =
            futures_util::future::join_all(running.iter().map(|e| shared.backend.usage(&e.id)))
                .await;
        let counts = running
            .into_iter()
            .zip(read)
            .map(|(e, counted)| {
                let value = match counted {
                    Ok(u) => usage::json(&u, None),
                    Err(e) => serde_json::json!({ "error": e.to_string() }),
                };
                (e.id, value)
            })
            .collect();
        if out.send(counts).await.is_err() {
            return;
        }
        tokio::time::sleep(COUNT_EVERY).await;
    }
}

/// Ends a task when the stream that started it ends.
pub(crate) struct AbortOnDrop(pub(crate) tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// `GET /api/v1/containers/{id}/logs`: the last lines of a foreign container's logs, then each
/// it writes (§4). `id` is the container's id or its name.
pub(crate) async fn logs<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Path(id): Path<String>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let entry = match foreign_named(&shared.backend, &id).await {
        Ok(entry) => entry,
        Err(refused) => return refused.into_response(),
    };
    upgrade.on_upgrade(move |socket| send_logs(socket, shared, entry.id))
}

async fn send_logs<B: Backend>(mut socket: WebSocket, shared: Arc<Shared<B>>, id: String) {
    let mut parts = match shared.backend.tail_logs(&id, TAIL).await {
        Ok(parts) => parts,
        Err(e) => {
            let _ = send(&mut socket, serde_json::json!({ "error": e.to_string() })).await;
            return;
        }
    };
    loop {
        let message = tokio::select! {
            part = parts.next() => match part {
                Some(Ok(LogPart::Stdout(bytes))) => {
                    serde_json::json!({ "stdout": String::from_utf8_lossy(&bytes) })
                }
                Some(Ok(LogPart::Stderr(bytes))) => {
                    serde_json::json!({ "stderr": String::from_utf8_lossy(&bytes) })
                }
                Some(Err(e)) => serde_json::json!({ "error": e.to_string() }),
                // The container stopped.
                None => serde_json::json!({ "end": true }),
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                Some(Ok(_)) => continue,
            },
        };
        let last = message.get("stdout").is_none() && message.get("stderr").is_none();
        if send(&mut socket, message).await.is_err() || last {
            return;
        }
    }
}

/// What a change answers: the container it changed, or the engine's failure.
fn changed(entry: &ContainerEntry, done: Result<(), CoreError>) -> Response {
    match done {
        Ok(()) => {
            axum::Json(serde_json::json!({ "id": entry.id, "name": entry.name })).into_response()
        }
        Err(e) => error(StatusCode::BAD_GATEWAY, e),
    }
}

/// `POST /api/v1/containers/{id}/start`: starts a foreign container; one that runs stays as it is
/// (§5). `id` is the container's id or its name, here and below.
pub(crate) async fn start<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(id): Path<String>,
) -> Response {
    match foreign_named(&shared.backend, &id).await {
        Ok(entry) if entry.state == "running" => changed(&entry, Ok(())),
        Ok(entry) => changed(&entry, shared.backend.start(&entry.id).await),
        Err(refused) => refused.into_response(),
    }
}

/// Whether a stop goes on although the engine removes the container with it.
#[derive(Deserialize)]
pub(crate) struct Stop {
    remove: Option<bool>,
}

/// `POST /api/v1/containers/{id}/stop?remove=<bool>`: stops a foreign container; a stopped one
/// stays as it is (§5). Where the engine removes it once it stops and `remove` is not `true`, it
/// answers `409` and leaves it running (§7).
pub(crate) async fn stop<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(id): Path<String>,
    Query(stop): Query<Stop>,
) -> Response {
    let entry = match foreign_named(&shared.backend, &id).await {
        Ok(entry) => entry,
        Err(refused) => return refused.into_response(),
    };
    if !active(&entry.state) {
        return changed(&entry, Ok(()));
    }
    if stop.remove != Some(true) {
        match shared.backend.removed_once_stopped(&entry.id).await {
            Ok(false) => {}
            Ok(true) => {
                return (
                    StatusCode::CONFLICT,
                    axum::Json(serde_json::json!({
                        "error": format!(
                            "the engine removes {} once it stops; remove=true stops it all the same",
                            entry.name
                        ),
                        "removes": true,
                    })),
                )
                    .into_response();
            }
            Err(e) => return error(StatusCode::BAD_GATEWAY, e),
        }
    }
    changed(&entry, shared.backend.stop(&entry.id).await)
}

/// `DELETE /api/v1/containers/{id}`: removes a stopped foreign container and keeps its volumes
/// (§5). One that runs, is paused, or restarts is answered with `409` and stays (§6).
pub(crate) async fn remove<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(id): Path<String>,
) -> Response {
    match foreign_named(&shared.backend, &id).await {
        Ok(entry) if active(&entry.state) => error(
            StatusCode::CONFLICT,
            format!(
                "{} is {}; stop it before its removal",
                entry.name, entry.state
            ),
        ),
        Ok(entry) => changed(&entry, shared.backend.remove_stopped(&entry.id).await),
        Err(refused) => refused.into_response(),
    }
}

async fn send(socket: &mut WebSocket, message: serde_json::Value) -> Result<(), axum::Error> {
    socket.send(Message::Text(message.to_string().into())).await
}
