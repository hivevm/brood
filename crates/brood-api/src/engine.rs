//! What the engine offers its containers, as it reports it (API-engine-capacity-shown).

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::Backend;

use crate::{Shared, error};

/// `GET /api/v1/engine`: the number of logical CPUs, or null where the engine reports none (§1).
pub(crate) async fn offers<B: Backend>(State(shared): State<Arc<Shared<B>>>) -> Response {
    match shared.backend.capacity().await {
        Ok(has) => {
            let cpus = Some(has.cpus).filter(|n| *n > 0);
            axum::Json(serde_json::json!({ "cpus": cpus })).into_response()
        }
        Err(e) => error(StatusCode::BAD_GATEWAY, e),
    }
}
