//! `GET /api/v1/start/preview`: what a start of a source would take, as `brood-core` decides it, so
//! that a UI shows it and works out none of it (API-ui-through-local-http-api §1): whether the source
//! is a Git URL, the folder it clones into, and the name and the folder of the Workspace
//! (ARC-workspace-paths-and-clone-targets §2, §5).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::{Backend, bounded, git, settings, workspace};
use serde::Deserialize;
use serde_json::json;

use crate::{Shared, error};

/// How the preview refuses: its status and what it says.
type Refused = (StatusCode, String);

/// The query of `GET /api/v1/start/preview`.
#[derive(Deserialize)]
pub(crate) struct Previewed {
    source: Option<String>,
    into: Option<String>,
}

/// `GET /api/v1/start/preview?source=&into=`: whether `source` is a Git URL, the folder a start
/// with `into` clones it into, whether the setting gave that folder, and the Workspace's name and
/// the folder of its clone, or of a local folder.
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
    let answer = if git::is_url(&source) {
        of_url(&source, &kept, into).await
    } else {
        of_folder(&source).await
    };
    match answer {
        Ok(answer) => Json(answer).into_response(),
        Err((status, refused)) => error(status, refused),
    }
}

/// The preview of a start of the Git URL `url`: the folder it clones into, as a start records it,
/// also one the start makes first, given up as a start gives it up.
async fn of_url(
    url: &str,
    kept: &settings::Kept,
    into: Option<String>,
) -> Result<serde_json::Value, Refused> {
    let (into, from_setting) = kept.clone_into(url, into.as_deref().map(std::ffi::OsStr::new));
    let into = match into {
        None => None,
        Some(into) => Some(read(&into, |into| Ok(git::host_parent(into))).await?),
    };
    let name = git::repo_name(url).ok();
    let clones_to = into.as_ref().zip(name.as_ref()).map(|(i, n)| i.join(n));
    Ok(json!({
        "gitUrl": true,
        "into": into,
        "intoFromSetting": from_setting,
        "name": name,
        "clonesTo": clones_to,
        "folder": null,
    }))
}

/// The preview of a start of the local folder `source`: the folder as a start records it, where a
/// start takes it, given up as a start gives it up. A start takes no relative one.
async fn of_folder(source: &str) -> Result<serde_json::Value, Refused> {
    let asked = Some(PathBuf::from(source)).filter(|named| named.is_absolute());
    let folder = match asked {
        None => None,
        Some(asked) => read(&asked, |asked| Ok(workspace::source_folder(asked).ok())).await?,
    };
    // The name of the folder a link leads to, as the start names it.
    let name = workspace::name_of_folder(folder.as_deref().unwrap_or(Path::new(source))).ok();
    Ok(json!({
        "gitUrl": false,
        "into": null,
        "intoFromSetting": false,
        "name": name,
        "clonesTo": null,
        "folder": folder,
    }))
}

/// What `read` of `folder` gives, bounded as a start bounds it: `504` where the folder does not
/// answer in time, such as one on a network mount that hangs (API-host-folders-listed-by-name §5),
/// or where so many bounded reads have not answered yet that Brood does not read it.
async fn read<T: Send + 'static>(
    folder: &Path,
    read: impl FnOnce(&Path) -> std::io::Result<T> + Send + 'static,
) -> Result<T, Refused> {
    match bounded::within_folder(folder, bounded::PATIENCE, read).await {
        Ok(Ok(read)) => Ok(read),
        Ok(Err(e)) => Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
        Err(late) => Err((StatusCode::GATEWAY_TIMEOUT, late)),
    }
}
