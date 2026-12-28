//! Whether this host has a display to give a Workspace, so that a UI can tell before it creates a
//! container anew for it (SEC-host-display-only-where-asked §6). It reads, and changes nothing.

use std::sync::Arc;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use brood_core::{Backend, display};

use crate::Shared;

/// `GET /api/v1/host/display`: whether a start with `display` would find one, and why not.
pub(crate) async fn offered<B: Backend>(State(shared): State<Arc<Shared<B>>>) -> Response {
    let reason = display::offered(&|name| (shared.env)(name)).err();
    axum::Json(serde_json::json!({ "available": reason.is_none(), "reason": reason }))
        .into_response()
}
