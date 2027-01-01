//! The same pages and API for the local app and the public version.

use crate::{
    gemini::Gemini,
    triage::{self, Estimate, HardStop, Level},
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::Html,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_TEXT: usize = 4_000;

#[derive(Deserialize)]
struct Ask {
    task: String,
    action: String,
}

#[derive(Serialize)]
struct Triaged {
    level: Level,
    /// Why the code stopped it. Then there is no estimate: Gemini never saw it.
    stop: Option<HardStop>,
    estimate: Option<Estimate>,
}

pub fn router(gemini: Option<Gemini>) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route("/api/health", get(health))
        .route("/api/triage", post(triage_one))
        .with_state(gemini)
}

async fn health(State(gemini): State<Option<Gemini>>) -> Json<Value> {
    Json(json!({"ok": true, "gemini_key": gemini.is_some()}))
}

async fn triage_one(
    State(gemini): State<Option<Gemini>>,
    Json(ask): Json<Ask>,
) -> Result<Json<Triaged>, (StatusCode, Json<Value>)> {
    let fail = |status, message: String| (status, Json(json!({"error": message})));
    if ask.action.trim().is_empty() || ask.task.len() + ask.action.len() > MAX_TEXT {
        return Err(fail(
            StatusCode::BAD_REQUEST,
            format!("Send an action, up to {MAX_TEXT} bytes in total."),
        ));
    }
    let stop = triage::hard_stop("", &ask.action);
    if stop.is_some() {
        return Ok(Json(Triaged {
            level: triage::level(stop, None),
            stop,
            estimate: None,
        }));
    }
    let gemini = gemini.ok_or_else(|| {
        fail(
            StatusCode::SERVICE_UNAVAILABLE,
            "GEMINI_API_KEY is not set.".into(),
        )
    })?;
    let estimate = gemini
        .estimate(&ask.task, &ask.action)
        .await
        .map_err(|e| fail(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(Triaged {
        level: triage::level(stop, Some(&estimate)),
        stop,
        estimate: Some(estimate),
    }))
}
