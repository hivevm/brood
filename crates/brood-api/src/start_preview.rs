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
    let git_url = git::is_url(&source);
    let kept = match tokio::task::spawn_blocking(move || settings::Kept::read(&|n| env(n))).await {
        Ok(Ok(kept)) => kept,
        Ok(Err(e)) => return error(StatusCode::INTERNAL_SERVER_ERROR, e),
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let (into, from_setting) = if git_url {
        kept.clone_into(&source, into.as_deref().map(std::ffi::OsStr::new))
    } else {
        (None, false)
    };
    // The folder as a start records it: the one a Git URL clones into, also one the start makes
    // first, or the local folder, where a start takes it; it starts no relative one. It is given
    // up as a start gives it up.
    let asked = if git_url {
        into
    } else {
        Some(PathBuf::from(&source)).filter(|named| named.is_absolute())
    };
    let resolved = match asked {
        None => None,
        Some(asked) => {
            let read = bounded::within(bounded::PATIENCE, {
                let asked = asked.clone();
                move || {
                    Ok(if git_url {
                        Some(git::host_parent(&asked))
                    } else {
                        workspace::source_folder(&asked).ok()
                    })
                }
            });
            match read.await {
                Some(Ok(resolved)) => resolved,
                Some(Err(e)) => return error(StatusCode::INTERNAL_SERVER_ERROR, e),
                None => {
                    return error(
                        StatusCode::GATEWAY_TIMEOUT,
                        bounded::late(&asked, bounded::PATIENCE),
                    );
                }
            }
        }
    };
    let (into, folder) = if git_url {
        (resolved, None)
    } else {
        (None, resolved)
    };
    let name = if git_url {
        git::repo_name(&source).ok()
    } else {
        // The name of the folder a link leads to, as the start names it.
        workspace::name_of_folder(folder.as_deref().unwrap_or(Path::new(&source))).ok()
    };
    let clones_to = into.as_ref().zip(name.as_ref()).map(|(i, n)| i.join(n));
    Json(json!({
        "gitUrl": git_url,
        "into": into,
        "intoFromSetting": from_setting,
        "name": name,
        "clonesTo": clones_to,
        "folder": folder,
    }))
    .into_response()
}
