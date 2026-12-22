//! `GET` and `PATCH /api/v1/settings`: the user's settings, which the CLI reads too
//! (API-settings-file-with-program-keys §8).

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use brood_core::settings::{self, Kept, Named, SettingsError};
use brood_core::{Backend, git_config};
use serde_json::{Map, Value, json};

use crate::{Body, Shared, error};

/// `GET /api/v1/settings`: each setting, with its value and where that comes from.
pub(crate) async fn list<B: Backend + 'static>(State(shared): State<Arc<Shared<B>>>) -> Response {
    answer(shared, |env| Kept::read(env)).await
}

/// `PATCH /api/v1/settings`: changes the settings the body names, all or none; `null` takes one
/// back to its built-in value. It answers as `GET` does.
pub(crate) async fn change<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Body(body): Body,
) -> Response {
    let Ok(changes) = serde_json::from_slice::<Map<String, Value>>(&body) else {
        return error(
            StatusCode::BAD_REQUEST,
            "the body must be a JSON object of settings",
        );
    };
    let changes: Vec<_> = changes
        .into_iter()
        .map(|(key, value)| (key, Some(value).filter(|v| !v.is_null())))
        .collect();
    // A git profile a container names stays (SEC-git-config-given-read-only §12). The change is
    // made without the engine first; where it removes a git profile, the engine is asked, and it
    // is made again, which decides anew under the lock.
    let env = shared.env.clone();
    let first = changes.clone();
    let tried = tokio::task::spawn_blocking(move || {
        settings::change_naming(&|name: &str| env(name), &first, Named::NotAsked)
    })
    .await
    .unwrap_or_else(|e| Err(SettingsError::File(e.to_string())));
    if !matches!(tried, Err(SettingsError::AsksEngine(_))) {
        return answer(shared, move |_| tried).await;
    }
    let named = match git_config::profiles_named(&shared.backend).await {
        Ok(named) => Named::Asked(named),
        Err(e) => Named::Failed(e.to_string()),
    };
    answer(shared, move |env| {
        settings::change_naming(env, &changes, named)
    })
    .await
}

/// `GET /api/v1/telemetry`: whether `brood serve` exports, what named the collector, and what became
/// of the last exports of each signal (OPS-one-collector-shown-per-signal §13, §14).
pub(crate) async fn telemetry<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
) -> Response {
    let is_on = shared.telemetry.interval().is_some();
    let from = if !is_on {
        None
    } else if shared.otlp.is_some() {
        Some("--otlp".to_string())
    } else {
        // A file that cannot be read now named the collector before.
        let env = shared.env.clone();
        let named = tokio::task::spawn_blocking(move || {
            let env = |name: &str| env(name);
            let listed = Kept::read(&env).unwrap_or_default().list(&env);
            let one = listed
                .into_iter()
                .find(|s| s.key == settings::TELEMETRY_OTLP);
            one.map(|s| s.from).filter(|from| from != "built-in")
        });
        Some(named.await.ok().flatten().unwrap_or("file".into()))
    };
    Json(json!({ "isOn": is_on, "from": from, "signals": shared.telemetry.status() }))
        .into_response()
}

/// The settings `read` gives, as the answer. It runs on a thread of its own, since it waits for the
/// disk and the lock.
async fn answer<B: Backend + 'static>(
    shared: Arc<Shared<B>>,
    read: impl FnOnce(&dyn Fn(&str) -> Option<String>) -> Result<Kept, SettingsError> + Send + 'static,
) -> Response {
    let env = shared.env.clone();
    let otlp = shared.otlp.clone();
    let done = tokio::task::spawn_blocking(move || {
        let env = |name: &str| env(name);
        read(&env).map(|kept| {
            let settings: Vec<Value> = kept
                .list(&env)
                .into_iter()
                .map(|s| json!({ "key": s.key, "value": s.value, "from": s.from, "topic": s.topic.name() }))
                .collect();
            json!({
                "settings": settings,
                "unknown": kept.unknown,
                // A start gives a container the variables of the telemetry only then
                // (OPS-one-collector-shown-per-signal §8).
                "telemetryIsOn": kept.telemetry(otlp.as_deref(), &env).is_ok_and(|t| t.is_some()),
            })
        })
    })
    .await;
    match done {
        Ok(Ok(settings)) => Json(settings).into_response(),
        Ok(Err(e @ SettingsError::Refused(_))) => error(StatusCode::BAD_REQUEST, e),
        Ok(Err(e @ SettingsError::InUse(_))) => error(StatusCode::CONFLICT, e),
        Ok(Err(e @ SettingsError::Unasked(_))) => error(StatusCode::BAD_GATEWAY, e),
        Ok(Err(e)) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}
