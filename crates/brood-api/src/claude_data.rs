//! `GET /api/v1/claude-data` and `DELETE /api/v1/claude-data/{name}`: the folders of Claude Code's
//! data of the Workspaces, and those their removal left (OPS-claude-data-kept-per-workspace §11).

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::settings::Kept;
use brood_core::{Backend, CoreError, workspace};
use serde::Deserialize;
use serde_json::json;

use crate::{Shared, error};

/// Whether the list measures each folder's size.
#[derive(Deserialize, Default)]
pub(crate) struct Listing {
    size: Option<bool>,
}

/// Why a request was refused: its status and message.
type Refused = (StatusCode, String);

/// The data folder the settings name, or why there is none.
fn data_folder<B: Backend>(shared: &Shared<B>) -> Result<std::path::PathBuf, Refused> {
    let env = |name: &str| (shared.env)(name);
    let kept = Kept::read(&env).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    kept.claude_data_folder(&env)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

/// The Workspaces, by their labels, or why the engine did not say.
async fn workspaces<B: Backend>(shared: &Shared<B>) -> Result<Vec<workspace::Workspace>, Refused> {
    workspace::list(&shared.backend)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))
}

/// `GET /api/v1/claude-data`: each folder, with its name, source, and Workspace or none; its size
/// only with `size=true`, since a measure reads the whole folder.
pub(crate) async fn list<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Query(listing): Query<Listing>,
) -> Response {
    let data = match data_folder(&shared) {
        Ok(data) => data,
        Err((status, message)) => return error(status, message),
    };
    let workspaces = match workspaces(&shared).await {
        Ok(workspaces) => workspaces,
        Err((status, message)) => return error(status, message),
    };
    // A volume of a Workspace without Claude Code's login counts with its folder, and one whose
    // folder is gone is listed by its label (§8, §11).
    let volumes = match shared.backend.volumes().await {
        Ok(volumes) => volumes,
        Err(e) => return error(StatusCode::BAD_GATEWAY, e.to_string()),
    };
    let sizes = match listing.size.unwrap_or(false) {
        true => match shared.backend.volume_sizes().await {
            Ok(sizes) => Some(sizes),
            Err(e) => return error(StatusCode::BAD_GATEWAY, e.to_string()),
        },
        false => None,
    };
    let listed = tokio::task::spawn_blocking(move || {
        brood_core::claude_data::list(&data, &workspaces, &volumes, sizes.as_ref())
            .map(|kept| (data, kept))
    })
    .await;
    match listed {
        Ok(Ok((data, kept))) => {
            let folders: Vec<_> = kept
                .into_iter()
                .map(|k| {
                    json!({
                        "name": k.name,
                        "folder": k.folder.map(|f| f.display().to_string()),
                        "source": k.source,
                        "workspace": k.workspace,
                        "size": k.size,
                        "volume": k.volume,
                    })
                })
                .collect();
            axum::Json(json!({ "dataFolder": data.display().to_string(), "folders": folders }))
                .into_response()
        }
        Ok(Err(e)) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// `DELETE /api/v1/claude-data/{name}`: removes a folder whose Workspace is gone, with its record
/// and its volume (§8); one whose Workspace exists is refused with `409`.
pub(crate) async fn remove<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
) -> Response {
    let data = match data_folder(&shared) {
        Ok(data) => data,
        Err((status, message)) => return error(status, message),
    };
    let workspaces = match workspaces(&shared).await {
        Ok(workspaces) => workspaces,
        Err((status, message)) => return error(status, message),
    };
    let volume = brood_core::own_volume::Kind::ClaudeData.volume(&name);
    let has_volume = match shared.backend.volumes().await {
        Ok(volumes) => brood_core::own_volume::Kind::ClaudeData.has_own(&volumes, &name),
        Err(e) => return error(StatusCode::BAD_GATEWAY, e.to_string()),
    };
    // Both judge the same list of Workspaces, so a refusal for a held folder is told apart.
    let held = brood_core::claude_data::held_by(&data, &name, &workspaces).is_some();
    let asked = name.clone();
    let removed = tokio::task::spawn_blocking(move || {
        brood_core::claude_data::remove_kept(&data, &asked, &workspaces, has_volume)
    })
    .await;
    match removed {
        Ok(Ok(gone)) => {
            if has_volume && let Err(e) = shared.backend.remove_volume(&volume).await {
                return error(StatusCode::BAD_GATEWAY, e.to_string());
            }
            let folder = gone.map(|g| g.display().to_string());
            let volume = has_volume.then_some(volume);
            axum::Json(json!({ "removed": name, "folder": folder, "volume": volume }))
                .into_response()
        }
        Ok(Err(CoreError::Io(e))) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Ok(Err(e)) if held => error(StatusCode::CONFLICT, e.to_string()),
        Ok(Err(e)) => error(StatusCode::NOT_FOUND, e.to_string()),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}
