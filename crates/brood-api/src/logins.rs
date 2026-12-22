//! `/api/v1/usual-logins`: the logins a start without a choice gives (SEC-logins-given-from-host
//! §2). Brood keeps no profiles, so no endpoint makes, lists, or removes one (§11).

use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::{Backend, settings};
use serde::Deserialize;
use serde_json::json;

use crate::{Shared, error};

/// The query of `GET /api/v1/usual-logins`.
#[derive(Deserialize)]
pub(crate) struct Usual {
    url: Option<String>,
}

/// `GET /api/v1/usual-logins?url=`: the logins a start without a choice gives a new Workspace of
/// the Git URL, or of a local folder without one, and the trusted source that gives them (§2).
pub(crate) async fn usual<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Query(Usual { url }): Query<Usual>,
) -> Response {
    let env = shared.env.clone();
    match tokio::task::spawn_blocking(move || settings::Kept::read(&|name| env(name))).await {
        Ok(Ok(kept)) => {
            let (logins, trusted) = kept.usual_logins(url.as_deref());
            Json(json!({ "logins": logins.to_string(), "trusted": trusted })).into_response()
        }
        Ok(Err(e)) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}
