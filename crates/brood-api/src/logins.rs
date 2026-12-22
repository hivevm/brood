//! `/api/v1/logins`: the login profiles of the host, which a start chooses by name
//! (SEC-logins-one-source-per-program §11). No answer carries a login, only whether there is one
//! (§10).

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::{Backend, CoreError, profiles, settings};
use serde::Deserialize;
use serde_json::json;

use crate::{Body, Shared, error};

/// `GET /api/v1/logins`: each profile, and which of its logins it holds.
pub(crate) async fn list<B: Backend + 'static>(State(shared): State<Arc<Shared<B>>>) -> Response {
    let env = shared.env.clone();
    match tokio::task::spawn_blocking(move || profiles::list(&|name| env(name))).await {
        Ok(Ok(profiles)) => {
            let profiles: Vec<_> = profiles
                .into_iter()
                .map(|p| json!({ "name": p.name, "claude": p.claude, "gh": p.gh }))
                .collect();
            Json(json!({ "profiles": profiles })).into_response()
        }
        Ok(Err(e)) => refused(e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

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

/// The request of `POST /api/v1/logins`.
#[derive(Deserialize)]
pub(crate) struct Made {
    name: String,
}

/// `POST /api/v1/logins`: makes an empty profile, and answers as `GET` does.
pub(crate) async fn make<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Body(body): Body,
) -> Response {
    let Ok(Made { name }) = serde_json::from_slice(&body) else {
        return error(StatusCode::BAD_REQUEST, "the body must name the profile");
    };
    let env = shared.env.clone();
    match tokio::task::spawn_blocking(move || profiles::make(&|n| env(n), &name)).await {
        Ok(Ok(())) => list(State(shared)).await,
        Ok(Err(e)) => refused(e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// `DELETE /api/v1/logins/{name}`: removes a profile with its logins, and answers as `GET` does.
pub(crate) async fn remove<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
) -> Response {
    let env = shared.env.clone();
    match profiles::remove(&shared.backend, &|n| env(n), &name).await {
        Ok(()) => list(State(shared)).await,
        Err(e) => refused(e),
    }
}

/// A refusal by Brood's rules is the client's to mend; anything else failed here.
fn refused(e: CoreError) -> Response {
    let status = match e {
        CoreError::Workspace(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    error(status, e)
}
