//! `GET /api/v1/start/preview`: what a start of a source would take, as `brood-core` decides it, so
//! that a UI shows it and works out none of it (API-ui-through-local-http-api §1): whether the source
//! is a Git URL, the folder it clones into, and the name and the folder of the Workspace
//! (ARC-workspace-paths-and-clone-targets §2, §5).

use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::{Backend, git, settings, workspace};
use serde::Deserialize;
use serde_json::json;

use crate::{Shared, error};

/// The query of `GET /api/v1/start/preview`.
#[derive(Deserialize)]
pub(crate) struct Previewed {
    source: Option<String>,
    into: Option<String>,
}

/// `GET /api/v1/start/preview?source=&into=`: whether `source` is a Git URL, the folder a start
/// with `into` clones it into, whether the setting gave that folder, and the Workspace's name and
/// the folder of its clone.
pub(crate) async fn preview<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Query(Previewed { source, into }): Query<Previewed>,
) -> Response {
    let Some(source) = source else {
        return error(StatusCode::BAD_REQUEST, "the query must name the source");
    };
    let env = shared.env.clone();
    let kept = match tokio::task::spawn_blocking(move || settings::Kept::read(&|n| env(n))).await {
        Ok(Ok(kept)) => kept,
        Ok(Err(e)) => return error(StatusCode::INTERNAL_SERVER_ERROR, e),
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let git_url = git::is_url(&source);
    let (into, from_setting, name) = if git_url {
        let (into, from_setting) =
            kept.clone_into(&source, into.as_deref().map(std::ffi::OsStr::new));
        (into, from_setting, git::repo_name(&source).ok())
    } else {
        let name = workspace::name_of_folder(Path::new(&source)).ok();
        (None, false, name)
    };
    let clones_to = into.as_ref().zip(name.as_ref()).map(|(i, n)| i.join(n));
    Json(json!({
        "gitUrl": git_url,
        "into": into,
        "intoFromSetting": from_setting,
        "name": name,
        "clonesTo": clones_to,
    }))
    .into_response()
}
