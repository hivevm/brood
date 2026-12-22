//! `GET /api/v1/start/preview`: what a start of a source would take, as `brood-core` decides it, so
//! that a UI shows it and works out none of it (API-ui-through-local-http-api §1): whether the source
//! is a Git URL, and the folder the setting `start.cloneInto` clones it into
//! (ARC-workspace-paths-and-clone-targets §5).

use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::{Backend, git, settings};
use serde::Deserialize;
use serde_json::json;

use crate::{Shared, error};

/// The query of `GET /api/v1/start/preview`.
#[derive(Deserialize)]
pub(crate) struct Previewed {
    source: Option<String>,
}

/// `GET /api/v1/start/preview?source=`: whether `source` is a Git URL, and the folder a start that
/// names none clones it into, with whether a setting gave it.
pub(crate) async fn preview<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Query(Previewed { source }): Query<Previewed>,
) -> Response {
    let Some(source) = source else {
        return error(StatusCode::BAD_REQUEST, "the query must name the source");
    };
    let env = shared.env.clone();
    match tokio::task::spawn_blocking(move || settings::Kept::read(&|name| env(name))).await {
        Ok(Ok(kept)) => {
            let into = kept.clone_into(&source);
            Json(json!({
                "gitUrl": git::is_url(&source),
                "intoFromSetting": into.is_some(),
                "into": into,
            }))
            .into_response()
        }
        Ok(Err(e)) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}
