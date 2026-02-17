use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowState {
    Initialize,
    ScanVulnerabilities,
    ResearchVulnerabilities,
    GenerateFixes,
    ReviewFixes,
    CreatePr,
    Complete,
    Error,
}

impl std::fmt::Display for WorkflowState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Initialize => write!(f, "initialize"),
            Self::ScanVulnerabilities => write!(f, "scan_vulnerabilities"),
            Self::ResearchVulnerabilities => write!(f, "research_vulnerabilities"),
            Self::GenerateFixes => write!(f, "generate_fixes"),
            Self::ReviewFixes => write!(f, "review_fixes"),
            Self::CreatePr => write!(f, "create_pr"),
            Self::Complete => write!(f, "complete"),
            Self::Error => write!(f, "error"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VulnerabilityInfo {
    pub id: String,
    pub title: String,
    pub description: String,
    pub severity: String,
    #[serde(default)]
    pub cwe_id: Option<String>,
    pub file_path: String,
    pub line_number: u32,
    pub code_snippet: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixInfo {
    pub vulnerability_id: String,
    pub file_path: String,
    pub original_code: String,
    pub fixed_code: String,
    pub explanation: String,
    pub confidence: f64,
    pub review_status: String,
    #[serde(default)]
    pub review_comments: String,
    #[serde(default)]
    pub security_score: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchResult {
    pub analysis: String,
    pub vulnerability: VulnerabilityInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AegisState {
    pub repo_url: String,
    #[serde(default)]
    pub repo_path: Option<String>,
    #[serde(default)]
    pub branch_name: Option<String>,
    pub current_state: WorkflowState,
    #[serde(default)]
    pub error_message: Option<String>,
    #[serde(default)]
    pub vulnerabilities: Vec<VulnerabilityInfo>,
    #[serde(default)]
    pub research_results: HashMap<String, ResearchResult>,
    #[serde(default)]
    pub fixes: Vec<FixInfo>,
    #[serde(default)]
    pub reviewed_fixes: Vec<FixInfo>,
    #[serde(default)]
    pub pull_request_url: Option<String>,
    #[serde(default)]
    pub summary_report: Option<String>,
}

impl AegisState {
    pub fn new(repo_url: &str) -> Self {
        Self {
            repo_url: repo_url.to_string(),
            repo_path: None,
            branch_name: None,
            current_state: WorkflowState::Initialize,
            error_message: None,
            vulnerabilities: vec![],
            research_results: HashMap::new(),
            fixes: vec![],
            reviewed_fixes: vec![],
            pull_request_url: None,
            summary_report: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aegis_state_new() {
        let state = AegisState::new("https://github.com/test/repo");
        assert_eq!(state.repo_url, "https://github.com/test/repo");
        assert_eq!(state.current_state, WorkflowState::Initialize);
        assert!(state.vulnerabilities.is_empty());
    }

    #[test]
    fn test_workflow_state_display() {
        assert_eq!(WorkflowState::Initialize.to_string(), "initialize");
        assert_eq!(
            WorkflowState::ScanVulnerabilities.to_string(),
            "scan_vulnerabilities"
        );
        assert_eq!(WorkflowState::Complete.to_string(), "complete");
        assert_eq!(WorkflowState::Error.to_string(), "error");
    }

    #[test]
    fn test_state_serialization() {
        let state = AegisState::new("https://github.com/test/repo");
        let json = serde_json::to_string(&state).unwrap();
        let deserialized: AegisState = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.repo_url, state.repo_url);
        assert_eq!(deserialized.current_state, state.current_state);
    }
}
