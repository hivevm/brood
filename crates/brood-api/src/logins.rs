//! `/api/v1/usual-logins`: the logins a start without a choice gives
//! (SEC-logins-host-or-none-chosen §2). Brood keeps no profiles, so no endpoint makes, lists, or
//! removes one (§11).

use std::path::Path;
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
    folder: Option<String>,
}

/// `GET /api/v1/usual-logins?url=` or `?folder=`: the logins a start without a choice gives a new
/// Workspace of the Git URL, or of the local folder, and what gives them: the trusted source, or,
/// where `logins.gh` is `auto`, the folder's GitHub remote or that it has none (§2, §18).
pub(crate) async fn usual<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Query(Usual { url, folder }): Query<Usual>,
) -> Response {
    let env = shared.env.clone();
    let told = tokio::task::spawn_blocking(move || {
        let kept = settings::Kept::read(&|name| env(name))?;
        Ok::<_, settings::SettingsError>(kept.usual_logins(
            url.as_deref(),
            folder.as_deref().map(Path::new).filter(|f| f.is_absolute()),
        ))
    });
    match told.await {
        Ok(Ok(usual)) => Json(json!({
            "logins": usual.logins.to_string(),
            "trusted": usual.trusted,
            "byRemote": usual.by_remote,
        }))
        .into_response(),
        Ok(Err(e)) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}
