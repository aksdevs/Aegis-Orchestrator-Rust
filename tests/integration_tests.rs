use std::sync::Arc;

use aegis_orchestrator::config::AegisConfig;
use aegis_orchestrator::error::Result;
use aegis_orchestrator::ollama::{ChatMessage, LlmClient};
use aegis_orchestrator::workflow::engine::WorkflowEngine;
use aegis_orchestrator::workflow::nodes::WorkflowNodes;
use aegis_orchestrator::workflow::state::{AegisState, WorkflowState};
use async_trait::async_trait;

/// Simple mock LLM client for integration tests
struct MockLlm {
    response: String,
}

impl MockLlm {
    fn new(response: &str) -> Self {
        Self {
            response: response.to_string(),
        }
    }
}

#[async_trait]
impl LlmClient for MockLlm {
    async fn chat(&self, _messages: Vec<ChatMessage>) -> Result<String> {
        Ok(self.response.clone())
    }
}

fn make_mock_nodes(
    scanner_response: &str,
    researcher_response: &str,
    fixer_response: &str,
    reviewer_response: &str,
) -> WorkflowNodes {
    WorkflowNodes::new(
        Arc::new(MockLlm::new(scanner_response)),
        Arc::new(MockLlm::new(researcher_response)),
        Arc::new(MockLlm::new(fixer_response)),
        Arc::new(MockLlm::new(reviewer_response)),
        None,
        AegisConfig::from_env(),
    )
}

#[tokio::test]
async fn test_full_workflow_no_vulnerabilities() {
    let nodes = make_mock_nodes(r#"{"vulnerabilities": []}"#, "{}", "{}", "{}");
    let engine = WorkflowEngine::new(nodes);
    let state = AegisState::new("https://github.com/test/safe-repo");

    let result = engine.run(state).await.unwrap();
    assert_eq!(result.current_state, WorkflowState::Complete);
    assert!(result.vulnerabilities.is_empty());
    assert!(result.reviewed_fixes.is_empty());
}

#[tokio::test]
async fn test_full_workflow_with_vulnerabilities() {
    let scanner_response = r#"{
        "vulnerabilities": [
            {
                "id": "VULN-001",
                "title": "SQL Injection in user query",
                "description": "User input is directly interpolated into SQL query",
                "severity": "CRITICAL",
                "cwe_id": "CWE-89",
                "file_path": "src/db/queries.rs",
                "line_number": 42,
                "code_snippet": "let query = format!(\"SELECT * FROM users WHERE id = {}\", user_input);",
                "confidence": 0.95
            },
            {
                "id": "VULN-002",
                "title": "XSS in template rendering",
                "description": "Unescaped user input in HTML template",
                "severity": "HIGH",
                "file_path": "src/web/templates.rs",
                "line_number": 15,
                "code_snippet": "format!(\"<div>{}</div>\", user_name)",
                "confidence": 0.88
            }
        ]
    }"#;

    let fixer_response = r#"{"fixed_code": "let query = sqlx::query(\"SELECT * FROM users WHERE id = $1\").bind(user_input);", "explanation": "Used parameterized query with sqlx to prevent SQL injection", "confidence": 0.95}"#;

    let reviewer_response = r#"{"status": "APPROVED", "comments": "Fix correctly uses parameterized queries", "score": 92}"#;

    let nodes = make_mock_nodes(
        scanner_response,
        r#"{"analysis": "SQL injection via string interpolation"}"#,
        fixer_response,
        reviewer_response,
    );

    let engine = WorkflowEngine::new(nodes);
    let state = AegisState::new("https://github.com/test/vulnerable-repo");

    let result = engine.run(state).await.unwrap();
    assert_eq!(result.current_state, WorkflowState::Complete);
    assert_eq!(result.vulnerabilities.len(), 2);
    assert_eq!(result.reviewed_fixes.len(), 2);
    assert!(result.summary_report.is_some());
    assert!(result.pull_request_url.is_some());
}

#[tokio::test]
async fn test_workflow_state_serialization_roundtrip() {
    let state = AegisState::new("https://github.com/test/repo");
    let json = serde_json::to_string(&state).unwrap();
    let deserialized: AegisState = serde_json::from_str(&json).unwrap();
    assert_eq!(deserialized.repo_url, "https://github.com/test/repo");
    assert_eq!(deserialized.current_state, WorkflowState::Initialize);
}

#[tokio::test]
async fn test_config_model_configurations() {
    let config = AegisConfig::from_env();
    assert_eq!(config.models.len(), 4);

    use aegis_orchestrator::config::ModelType;
    let scanner = config.get_model_config(ModelType::VulnerabilityScanner);
    assert!((scanner.temperature - 0.1).abs() < f32::EPSILON);

    let researcher = config.get_model_config(ModelType::SecurityResearcher);
    assert!((researcher.temperature - 0.2).abs() < f32::EPSILON);
}
