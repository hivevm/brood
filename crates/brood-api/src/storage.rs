//! What one container holds on the disk, measured only when a client asks: the engine reads every
//! file the container wrote (API-container-storage-measured-on-demand).

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::Backend;

use crate::{Refusal, Shared, containers, error, found};

/// `GET /api/v1/workspaces/{name}/storage`: the storage of a Workspace, a stopped one included
/// (§2).
pub(crate) async fn workspace<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
) -> Response {
    match found(&shared, &name).await {
        Ok(workspace) => measured(&shared.backend, &workspace.container).await,
        Err(refused) => refused.into_response(),
    }
}

/// `GET /api/v1/containers/{id}/storage`: the storage of a foreign container, a stopped one
/// included (§2). `id` is the container's id or its name.
pub(crate) async fn container<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(id): Path<String>,
) -> Response {
    match containers::foreign_named(&shared.backend, &id).await {
        Ok(entry) => measured(&shared.backend, &entry.id).await,
        Err(refused) => refused.into_response(),
    }
}

async fn measured<B: Backend>(backend: &B, container: &str) -> Response {
    match backend.storage(container).await {
        Ok(Some(storage)) => axum::Json(serde_json::json!({
            "writable": storage.writable,
            "total": storage.total,
        }))
        .into_response(),
        // It was removed after it was found.
        Ok(None) => Refusal(StatusCode::NOT_FOUND, "the container is gone".into()).into_response(),
        Err(e) => error(StatusCode::BAD_GATEWAY, e),
    }
}
