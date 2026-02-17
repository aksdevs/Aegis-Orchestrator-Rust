use std::sync::Arc;

use axum::{
    extract::State,
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::config::AegisConfig;
use crate::lib_app::OrchestratorApp;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AegisConfig>,
}

#[derive(Serialize)]
struct HealthResponse {
    status: String,
}

#[derive(Deserialize)]
pub struct AnalyzeRequest {
    pub repo_url: String,
}

#[derive(Serialize)]
struct AnalyzeResponse {
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    fixes_applied: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    vulnerabilities_found: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pull_request_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary_report: Option<String>,
}

pub fn create_router(config: AegisConfig) -> Router {
    let state = AppState {
        config: Arc::new(config),
    };

    Router::new()
        .route("/", get(home))
        .route("/health", get(health))
        .route("/analyze", post(analyze))
        .with_state(state)
}

async fn home() -> Html<&'static str> {
    Html("<h1>Aegis Orchestrator</h1><p>AI-powered security automation platform</p>")
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
    })
}

async fn analyze(
    State(state): State<AppState>,
    Json(payload): Json<AnalyzeRequest>,
) -> impl IntoResponse {
    if payload.repo_url.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(AnalyzeResponse {
                status: "error".to_string(),
                error: Some("repo_url is required".to_string()),
                fixes_applied: 0,
                vulnerabilities_found: None,
                pull_request_url: None,
                summary_report: None,
            }),
        );
    }

    let config = (*state.config).clone();
    let app = OrchestratorApp::new(config);

    match app.process_repository(&payload.repo_url).await {
        Ok(result) => (
            StatusCode::OK,
            Json(AnalyzeResponse {
                status: "success".to_string(),
                error: None,
                fixes_applied: result.reviewed_fixes.len(),
                vulnerabilities_found: Some(result.vulnerabilities.len()),
                pull_request_url: result.pull_request_url,
                summary_report: result.summary_report,
            }),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(AnalyzeResponse {
                status: "error".to_string(),
                error: Some(e.to_string()),
                fixes_applied: 0,
                vulnerabilities_found: None,
                pull_request_url: None,
                summary_report: None,
            }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::util::ServiceExt;

    fn test_router() -> Router {
        create_router(AegisConfig::from_env())
    }

    #[tokio::test]
    async fn test_home() {
        let app = test_router();
        let response = app
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_health() {
        let app = test_router();
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_analyze_missing_repo_url() {
        let app = test_router();
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/analyze")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"repo_url": ""}"#))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
