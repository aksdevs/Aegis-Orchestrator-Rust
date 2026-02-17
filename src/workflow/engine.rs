use crate::error::{AegisError, Result};
use crate::workflow::nodes::WorkflowNodes;
use crate::workflow::state::{AegisState, WorkflowState};

pub struct WorkflowEngine {
    nodes: WorkflowNodes,
}

impl WorkflowEngine {
    pub fn new(nodes: WorkflowNodes) -> Self {
        Self { nodes }
    }

    pub async fn run(&self, mut state: AegisState) -> Result<AegisState> {
        tracing::info!("Starting workflow engine for: {}", state.repo_url);

        loop {
            tracing::info!("Current state: {}", state.current_state);

            match state.current_state {
                WorkflowState::Initialize => {
                    state = self.nodes.initialize_workspace(state).await;
                }
                WorkflowState::ScanVulnerabilities => {
                    state = self.nodes.scan_vulnerabilities(state).await;
                    // If no vulnerabilities found, complete early
                    if state.current_state == WorkflowState::ResearchVulnerabilities
                        && state.vulnerabilities.is_empty()
                    {
                        tracing::info!("No vulnerabilities found, completing workflow");
                        state.current_state = WorkflowState::Complete;
                    }
                }
                WorkflowState::ResearchVulnerabilities => {
                    state = self.nodes.research_vulnerabilities(state).await;
                }
                WorkflowState::GenerateFixes => {
                    state = self.nodes.generate_fixes(state).await;
                }
                WorkflowState::ReviewFixes => {
                    state = self.nodes.review_fixes(state).await;
                }
                WorkflowState::CreatePr => {
                    state = self.nodes.create_pull_request(state).await;
                }
                WorkflowState::Complete => {
                    tracing::info!("Workflow completed successfully");
                    break;
                }
                WorkflowState::Error => {
                    let msg = state
                        .error_message
                        .clone()
                        .unwrap_or_else(|| "Unknown error".into());
                    tracing::error!("Workflow ended with error: {msg}");
                    return Err(AegisError::Workflow(msg));
                }
            }
        }

        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AegisConfig;
    use crate::ollama::MockLlmClient;
    use std::sync::Arc;

    fn create_mock_nodes(scanner_response: &str) -> WorkflowNodes {
        let mut scanner = MockLlmClient::new();
        let response = scanner_response.to_string();
        scanner
            .expect_chat()
            .returning(move |_| Ok(response.clone()));

        let mut researcher = MockLlmClient::new();
        researcher.expect_chat().returning(|_| Ok("{}".to_string()));

        let mut fixer = MockLlmClient::new();
        fixer.expect_chat().returning(|_| Ok("{}".to_string()));

        let mut reviewer = MockLlmClient::new();
        reviewer.expect_chat().returning(|_| Ok("{}".to_string()));

        WorkflowNodes::new(
            Arc::new(scanner),
            Arc::new(researcher),
            Arc::new(fixer),
            Arc::new(reviewer),
            None,
            AegisConfig::from_env(),
        )
    }

    #[tokio::test]
    async fn test_workflow_no_vulnerabilities() {
        let nodes = create_mock_nodes(r#"{"vulnerabilities": []}"#);
        let engine = WorkflowEngine::new(nodes);
        let state = AegisState::new("https://github.com/test/repo");

        let result = engine.run(state).await;
        assert!(result.is_ok());

        let final_state = result.unwrap();
        assert_eq!(final_state.current_state, WorkflowState::Complete);
        assert!(final_state.vulnerabilities.is_empty());
    }

    #[tokio::test]
    async fn test_workflow_with_vulnerabilities() {
        let scanner_response = r#"{
            "vulnerabilities": [
                {
                    "id": "VULN-001",
                    "title": "SQL Injection",
                    "description": "test",
                    "severity": "HIGH",
                    "file_path": "src/db.rs",
                    "line_number": 42,
                    "code_snippet": "query(input)",
                    "confidence": 0.95
                }
            ]
        }"#;

        let mut scanner = MockLlmClient::new();
        let resp = scanner_response.to_string();
        scanner.expect_chat().returning(move |_| Ok(resp.clone()));

        let mut researcher = MockLlmClient::new();
        researcher
            .expect_chat()
            .returning(|_| Ok(r#"{"analysis": "Root cause is unsanitized input"}"#.to_string()));

        let mut fixer = MockLlmClient::new();
        fixer.expect_chat().returning(|_| {
            Ok(
                r#"{"fixed_code": "safe_query(param)", "explanation": "Used parameterized query", "confidence": 0.9}"#
                    .to_string(),
            )
        });

        let mut reviewer = MockLlmClient::new();
        reviewer.expect_chat().returning(|_| {
            Ok(r#"{"status": "APPROVED", "comments": "Looks good", "score": 95}"#.to_string())
        });

        let nodes = WorkflowNodes::new(
            Arc::new(scanner),
            Arc::new(researcher),
            Arc::new(fixer),
            Arc::new(reviewer),
            None,
            AegisConfig::from_env(),
        );

        let engine = WorkflowEngine::new(nodes);
        let state = AegisState::new("https://github.com/test/repo");

        let result = engine.run(state).await;
        assert!(result.is_ok());

        let final_state = result.unwrap();
        assert_eq!(final_state.current_state, WorkflowState::Complete);
        assert_eq!(final_state.vulnerabilities.len(), 1);
        assert_eq!(final_state.reviewed_fixes.len(), 1);
        assert!(final_state.summary_report.is_some());
    }
}
