use crate::models::{PromptInput, RunRecord, Settings};
use crate::pipeline::{Pipeline, RunError};
use crate::prompt::parse_prompt;
use crate::scheduler::SchedulerControl;
use crate::validate::validate_settings;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::json;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pipeline: Arc<Pipeline>,
    pub control: Arc<SchedulerControl>,
}

pub struct AppError {
    status: StatusCode,
    message: String,
}

impl AppError {
    fn bad_request(message: impl Into<String>) -> Self {
        AppError { status: StatusCode::BAD_REQUEST, message: message.into() }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/state", get(app_state))
        .route("/api/settings", put(save_settings))
        .route("/api/run", post(run_now))
        .route("/api/prompt", post(prompt))
        .with_state(state)
}

async fn app_state(State(state): State<AppState>) -> Result<Json<serde_json::Value>, AppError> {
    let settings = state
        .pipeline
        .load_settings()
        .await
        .map_err(|e| AppError { status: StatusCode::INTERNAL_SERVER_ERROR, message: format!("БД: {e}") })?;
    let runs = state
        .pipeline
        .recent_runs(30)
        .await
        .map_err(|e| AppError { status: StatusCode::INTERNAL_SERVER_ERROR, message: format!("БД: {e}") })?;
    Ok(Json(json!({
        "settings": settings,
        "runs": runs,
        "next_run": state.control.next().map(|dt| dt.to_rfc3339()),
    })))
}

async fn save_settings(
    State(state): State<AppState>,
    Json(input): Json<Settings>,
) -> Result<Json<Settings>, AppError> {
    let settings = validate_settings(&input).map_err(AppError::bad_request)?;
    state
        .pipeline
        .save_settings(&settings)
        .await
        .map_err(|e| AppError { status: StatusCode::INTERNAL_SERVER_ERROR, message: format!("БД: {e}") })?;
    state.control.bump();
    Ok(Json(settings))
}

async fn run_now(State(state): State<AppState>) -> Result<Json<RunRecord>, AppError> {
    match state.pipeline.run_manual().await {
        Ok(record) => Ok(Json(record)),
        Err(RunError::Busy) => Err(AppError {
            status: StatusCode::CONFLICT,
            message: "Сбор уже выполняется. Дождитесь результата.".to_string(),
        }),
        Err(RunError::NoSettings) => Err(AppError::bad_request("Сначала сохраните настройки")),
    }
}

async fn prompt(
    State(_state): State<AppState>,
    Json(input): Json<PromptInput>,
) -> Result<Json<serde_json::Value>, AppError> {
    let tasks = parse_prompt(&input.prompt).map_err(AppError::bad_request)?;
    Ok(Json(json!({ "tasks": tasks })))
}
