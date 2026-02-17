use std::collections::HashMap;
use std::sync::Arc;

use crate::config::AegisConfig;
use crate::ollama::{ChatMessage, LlmClient};
use crate::services::git_handler::GitOps;
use crate::workflow::state::{
    AegisState, FixInfo, ResearchResult, VulnerabilityInfo, WorkflowState,
};

pub struct WorkflowNodes {
    vulnerability_scanner: Arc<dyn LlmClient>,
    security_researcher: Arc<dyn LlmClient>,
    code_fixer: Arc<dyn LlmClient>,
    code_reviewer: Arc<dyn LlmClient>,
    git_ops: Option<Box<dyn GitOps>>,
    config: AegisConfig,
}

impl WorkflowNodes {
    pub fn new(
        vulnerability_scanner: Arc<dyn LlmClient>,
        security_researcher: Arc<dyn LlmClient>,
        code_fixer: Arc<dyn LlmClient>,
        code_reviewer: Arc<dyn LlmClient>,
        git_ops: Option<Box<dyn GitOps>>,
        config: AegisConfig,
    ) -> Self {
        Self {
            vulnerability_scanner,
            security_researcher,
            code_fixer,
            code_reviewer,
            git_ops,
            config,
        }
    }

    pub async fn initialize_workspace(&self, mut state: AegisState) -> AegisState {
        tracing::info!("Initializing workspace for repository: {}", state.repo_url);

        match &self.git_ops {
            Some(git) => match git.clone_repository(&state.repo_url, "main").await {
                Ok(repo_path) => {
                    let branch_name =
                        format!("aegis-security-fixes-{}", state.repo_url.len() % 10000);
                    if let Err(e) = git.create_branch(&branch_name).await {
                        tracing::error!("Failed to create branch: {e}");
                        state.error_message = Some(format!("Branch creation failed: {e}"));
                        state.current_state = WorkflowState::Error;
                        return state;
                    }
                    state.repo_path = Some(repo_path.to_string_lossy().to_string());
                    state.branch_name = Some(branch_name);
                    state.current_state = WorkflowState::ScanVulnerabilities;
                }
                Err(e) => {
                    tracing::error!("Failed to clone repository: {e}");
                    state.error_message = Some(format!("Workspace initialization failed: {e}"));
                    state.current_state = WorkflowState::Error;
                }
            },
            None => {
                // No git ops — use workspace dir directly
                state.repo_path = Some(self.config.workspace_dir.clone());
                state.branch_name = Some(format!(
                    "aegis-security-fixes-{}",
                    state.repo_url.len() % 10000
                ));
                state.current_state = WorkflowState::ScanVulnerabilities;
                tracing::info!("No git ops configured, using workspace dir directly");
            }
        }

        state
    }

    pub async fn scan_vulnerabilities(&self, mut state: AegisState) -> AegisState {
        tracing::info!("Scanning for vulnerabilities...");

        let repo_path = state.repo_path.clone().unwrap_or_default();

        let scan_prompt = format!(
            "You are a security expert tasked with scanning a repository for vulnerabilities.\n\
             Analyze the code repository at: {repo_path}\n\n\
             Focus on common vulnerability patterns including:\n\
             - SQL Injection\n\
             - Cross-Site Scripting (XSS)\n\
             - Command Injection\n\
             - Path Traversal\n\
             - Insecure Deserialization\n\
             - Authentication/Authorization issues\n\
             - Cryptographic weaknesses\n\
             - Input validation issues\n\n\
             For each vulnerability found, provide:\n\
             1. Vulnerability ID (generate unique identifier)\n\
             2. Title (brief description)\n\
             3. Detailed description\n\
             4. Severity (CRITICAL, HIGH, MEDIUM, LOW)\n\
             5. CWE ID if applicable\n\
             6. File path and line number\n\
             7. Code snippet showing the vulnerability\n\
             8. Confidence level (0.0-1.0)\n\n\
             Return results in JSON format with array of vulnerabilities."
        );

        let messages = vec![
            ChatMessage::system("You are an expert security vulnerability scanner."),
            ChatMessage::user(scan_prompt),
        ];

        match self.vulnerability_scanner.chat(messages).await {
            Ok(response) => {
                let vulnerabilities = parse_vulnerability_response(&response);
                tracing::info!("Found {} vulnerabilities", vulnerabilities.len());
                state.vulnerabilities = vulnerabilities;
                state.current_state = WorkflowState::ResearchVulnerabilities;
            }
            Err(e) => {
                tracing::error!("Vulnerability scanning failed: {e}");
                state.error_message = Some(format!("Vulnerability scanning failed: {e}"));
                state.current_state = WorkflowState::Error;
            }
        }

        state
    }

    pub async fn research_vulnerabilities(&self, mut state: AegisState) -> AegisState {
        tracing::info!("Researching vulnerabilities...");

        let mut research_results = HashMap::new();

        for vuln in &state.vulnerabilities {
            let research_prompt = format!(
                "You are a cybersecurity researcher. Analyze this vulnerability and provide detailed research:\n\n\
                 Vulnerability: {vuln_json}\n\n\
                 Provide comprehensive research including:\n\
                 1. Root cause analysis\n\
                 2. Attack vectors and exploitation methods\n\
                 3. Business impact assessment\n\
                 4. Industry-standard remediation approaches\n\
                 5. Best practices for prevention\n\
                 6. Relevant security frameworks (OWASP, NIST, etc.)\n\
                 7. Code examples of secure implementations\n\
                 8. Testing strategies to verify fixes\n\n\
                 Format as structured JSON with clear sections.",
                vuln_json = serde_json::to_string(vuln).unwrap_or_default()
            );

            let messages = vec![
                ChatMessage::system("You are an expert cybersecurity researcher."),
                ChatMessage::user(research_prompt),
            ];

            match self.security_researcher.chat(messages).await {
                Ok(analysis) => {
                    research_results.insert(
                        vuln.id.clone(),
                        ResearchResult {
                            analysis,
                            vulnerability: vuln.clone(),
                        },
                    );
                }
                Err(e) => {
                    tracing::error!("Research failed for vulnerability {}: {e}", vuln.id);
                    state.error_message = Some(format!("Vulnerability research failed: {e}"));
                    state.current_state = WorkflowState::Error;
                    return state;
                }
            }
        }

        tracing::info!(
            "Completed research for {} vulnerabilities",
            research_results.len()
        );
        state.research_results = research_results;
        state.current_state = WorkflowState::GenerateFixes;
        state
    }

    pub async fn generate_fixes(&self, mut state: AegisState) -> AegisState {
        tracing::info!("Generating fixes...");

        let mut fixes = Vec::new();

        for (vuln_id, research) in &state.research_results {
            let vuln = &research.vulnerability;

            let fix_prompt = format!(
                "You are an expert secure code developer. Generate a secure fix for this vulnerability:\n\n\
                 Vulnerability: {vuln_json}\n\
                 Research Analysis: {analysis}\n\
                 Original Code: {code_snippet}\n\n\
                 Provide:\n\
                 1. Complete fixed code that addresses the vulnerability\n\
                 2. Detailed explanation of changes made\n\
                 3. Why this fix is secure and follows best practices\n\
                 4. Any additional security considerations\n\
                 5. Confidence level in the fix (0.0-1.0)\n\n\
                 Ensure the fix:\n\
                 - Completely eliminates the vulnerability\n\
                 - Maintains code functionality\n\
                 - Follows secure coding standards\n\
                 - Is production-ready\n\
                 - Includes proper input validation/sanitization\n\
                 - Uses secure libraries and APIs\n\n\
                 Format as JSON with fixed_code, explanation, and confidence fields.",
                vuln_json = serde_json::to_string(vuln).unwrap_or_default(),
                analysis = research.analysis,
                code_snippet = vuln.code_snippet
            );

            let messages = vec![
                ChatMessage::system("You are an expert secure code developer."),
                ChatMessage::user(fix_prompt),
            ];

            match self.code_fixer.chat(messages).await {
                Ok(response) => {
                    let fix = parse_fix_response(&response, vuln);
                    fixes.push(fix);
                }
                Err(e) => {
                    tracing::error!("Fix generation failed for {vuln_id}: {e}");
                    state.error_message = Some(format!("Fix generation failed: {e}"));
                    state.current_state = WorkflowState::Error;
                    return state;
                }
            }
        }

        tracing::info!("Generated {} fixes", fixes.len());
        state.fixes = fixes;
        state.current_state = WorkflowState::ReviewFixes;
        state
    }

    pub async fn review_fixes(&self, mut state: AegisState) -> AegisState {
        tracing::info!("Reviewing fixes...");

        let mut reviewed_fixes = Vec::new();

        for fix in &state.fixes {
            let review_prompt = format!(
                "You are a senior security code reviewer. Review this security fix:\n\n\
                 Original Vulnerable Code: {original_code}\n\
                 Proposed Fix: {fixed_code}\n\
                 Vulnerability Details: {vuln_id}\n\n\
                 Evaluate:\n\
                 1. Does the fix completely eliminate the vulnerability?\n\
                 2. Are there any new security issues introduced?\n\
                 3. Does it maintain code functionality?\n\
                 4. Is it following security best practices?\n\
                 5. Are there any edge cases not handled?\n\
                 6. Code quality and maintainability\n\
                 7. Performance implications\n\n\
                 Provide:\n\
                 - Review status: APPROVED, NEEDS_REVISION, or REJECTED\n\
                 - Detailed review comments\n\
                 - Specific recommendations if changes needed\n\
                 - Security assessment score (0-100)\n\n\
                 Format as JSON with status, comments, recommendations, and score fields.",
                original_code = fix.original_code,
                fixed_code = fix.fixed_code,
                vuln_id = fix.vulnerability_id
            );

            let messages = vec![
                ChatMessage::system("You are a senior security code reviewer."),
                ChatMessage::user(review_prompt),
            ];

            match self.code_reviewer.chat(messages).await {
                Ok(response) => {
                    let review_data = parse_review_response(&response);
                    let mut reviewed_fix = fix.clone();
                    reviewed_fix.review_status = review_data.status;
                    reviewed_fix.review_comments = review_data.comments;
                    reviewed_fix.security_score = review_data.score;

                    if reviewed_fix.review_status == "APPROVED" {
                        reviewed_fixes.push(reviewed_fix);
                    }
                }
                Err(e) => {
                    tracing::error!("Fix review failed: {e}");
                    state.error_message = Some(format!("Fix review failed: {e}"));
                    state.current_state = WorkflowState::Error;
                    return state;
                }
            }
        }

        tracing::info!(
            "Approved {} fixes out of {}",
            reviewed_fixes.len(),
            state.fixes.len()
        );
        state.reviewed_fixes = reviewed_fixes;
        state.current_state = WorkflowState::CreatePr;
        state
    }

    pub async fn create_pull_request(&self, mut state: AegisState) -> AegisState {
        tracing::info!("Creating pull request...");

        if let Some(git) = &self.git_ops {
            // Commit changes
            let commit_message = format!(
                "Security fixes: Resolved {} vulnerabilities",
                state.reviewed_fixes.len()
            );
            if let Err(e) = git.commit_changes(&commit_message, None).await {
                tracing::error!("Failed to commit changes: {e}");
                state.error_message = Some(format!("Commit failed: {e}"));
                state.current_state = WorkflowState::Error;
                return state;
            }

            // Generate PR description
            let pr_description = generate_pr_description(&state);

            match git
                .create_pull_request("Automated Security Vulnerability Fixes", &pr_description)
                .await
            {
                Ok(pr_info) => {
                    state.pull_request_url = Some(pr_info.url);
                }
                Err(e) => {
                    tracing::error!("Failed to create PR: {e}");
                    state.error_message = Some(format!("PR creation failed: {e}"));
                    state.current_state = WorkflowState::Error;
                    return state;
                }
            }
        } else {
            state.pull_request_url = Some("dry-run://no-pr-created".to_string());
        }

        state.summary_report = Some(generate_summary_report(&state));
        state.current_state = WorkflowState::Complete;

        tracing::info!(
            "Pull request created: {}",
            state.pull_request_url.as_deref().unwrap_or("N/A")
        );
        state
    }
}

fn parse_vulnerability_response(response: &str) -> Vec<VulnerabilityInfo> {
    // Try to parse JSON from the response
    if let Ok(data) = serde_json::from_str::<serde_json::Value>(response) {
        if let Some(vulns) = data.get("vulnerabilities").and_then(|v| v.as_array()) {
            return vulns
                .iter()
                .filter_map(|item| {
                    Some(VulnerabilityInfo {
                        id: item.get("id")?.as_str()?.to_string(),
                        title: item.get("title")?.as_str()?.to_string(),
                        description: item
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        severity: item
                            .get("severity")
                            .and_then(|v| v.as_str())
                            .unwrap_or("MEDIUM")
                            .to_string(),
                        cwe_id: item
                            .get("cwe_id")
                            .and_then(|v| v.as_str())
                            .map(String::from),
                        file_path: item
                            .get("file_path")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        line_number: item
                            .get("line_number")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32,
                        code_snippet: item
                            .get("code_snippet")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        confidence: item
                            .get("confidence")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.8),
                    })
                })
                .collect();
        }
    }

    tracing::warn!("Could not parse vulnerability response as JSON");
    vec![]
}

fn parse_fix_response(response: &str, vuln: &VulnerabilityInfo) -> FixInfo {
    if let Ok(data) = serde_json::from_str::<serde_json::Value>(response) {
        return FixInfo {
            vulnerability_id: vuln.id.clone(),
            file_path: vuln.file_path.clone(),
            original_code: vuln.code_snippet.clone(),
            fixed_code: data
                .get("fixed_code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            explanation: data
                .get("explanation")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            confidence: data
                .get("confidence")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.8),
            review_status: "PENDING".to_string(),
            review_comments: String::new(),
            security_score: 0,
        };
    }

    // Fallback
    FixInfo {
        vulnerability_id: vuln.id.clone(),
        file_path: vuln.file_path.clone(),
        original_code: vuln.code_snippet.clone(),
        fixed_code: "// Fix could not be parsed".to_string(),
        explanation: "Failed to parse fix response".to_string(),
        confidence: 0.0,
        review_status: "NEEDS_REVISION".to_string(),
        review_comments: String::new(),
        security_score: 0,
    }
}

struct ReviewData {
    status: String,
    comments: String,
    score: u32,
}

fn parse_review_response(response: &str) -> ReviewData {
    if let Ok(data) = serde_json::from_str::<serde_json::Value>(response) {
        return ReviewData {
            status: data
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("NEEDS_REVISION")
                .to_string(),
            comments: data
                .get("comments")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            score: data.get("score").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        };
    }

    ReviewData {
        status: "NEEDS_REVISION".to_string(),
        comments: "Could not parse review".to_string(),
        score: 0,
    }
}

fn generate_pr_description(state: &AegisState) -> String {
    let mut description = String::from("## Automated Security Vulnerability Fixes\n\n");
    description.push_str(&format!(
        "This PR addresses {} security vulnerabilities found in the codebase.\n\n",
        state.reviewed_fixes.len()
    ));

    description.push_str("### Vulnerabilities Fixed:\n");
    for fix in &state.reviewed_fixes {
        let explanation_preview: String = fix.explanation.chars().take(100).collect();
        description.push_str(&format!(
            "- **{}**: {}...\n",
            fix.vulnerability_id, explanation_preview
        ));
    }

    description.push_str("\n### Security Review:\n");
    description.push_str(
        "All fixes have been reviewed by AI security experts and approved for deployment.\n\n",
    );

    description.push_str("### Testing:\n");
    description.push_str(
        "Please verify that all functionality remains intact after applying these security fixes.\n",
    );

    description
}

fn generate_summary_report(state: &AegisState) -> String {
    let mut report = String::from("# Security Remediation Summary\n\n");
    report.push_str(&format!("**Repository**: {}\n", state.repo_url));
    report.push_str(&format!(
        "**Vulnerabilities Found**: {}\n",
        state.vulnerabilities.len()
    ));
    report.push_str(&format!(
        "**Fixes Applied**: {}\n",
        state.reviewed_fixes.len()
    ));
    report.push_str(&format!(
        "**Pull Request**: {}\n\n",
        state.pull_request_url.as_deref().unwrap_or("N/A")
    ));

    if let Some(err) = &state.error_message {
        report.push_str(&format!("**Errors**: {err}\n"));
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_vulnerability_response_valid_json() {
        let response = r#"{
            "vulnerabilities": [
                {
                    "id": "VULN-001",
                    "title": "SQL Injection",
                    "description": "Unsanitized input in query",
                    "severity": "HIGH",
                    "cwe_id": "CWE-89",
                    "file_path": "src/db.rs",
                    "line_number": 42,
                    "code_snippet": "query(input)",
                    "confidence": 0.95
                }
            ]
        }"#;

        let vulns = parse_vulnerability_response(response);
        assert_eq!(vulns.len(), 1);
        assert_eq!(vulns[0].id, "VULN-001");
        assert_eq!(vulns[0].severity, "HIGH");
    }

    #[test]
    fn test_parse_vulnerability_response_invalid_json() {
        let vulns = parse_vulnerability_response("not json at all");
        assert!(vulns.is_empty());
    }

    #[test]
    fn test_parse_fix_response_valid() {
        let response = r#"{"fixed_code": "safe_query(param)", "explanation": "Used parameterized query", "confidence": 0.9}"#;
        let vuln = VulnerabilityInfo {
            id: "VULN-001".into(),
            title: "SQL Injection".into(),
            description: "test".into(),
            severity: "HIGH".into(),
            cwe_id: None,
            file_path: "src/db.rs".into(),
            line_number: 42,
            code_snippet: "query(input)".into(),
            confidence: 0.95,
        };

        let fix = parse_fix_response(response, &vuln);
        assert_eq!(fix.fixed_code, "safe_query(param)");
        assert_eq!(fix.review_status, "PENDING");
    }

    #[test]
    fn test_parse_fix_response_fallback() {
        let vuln = VulnerabilityInfo {
            id: "VULN-001".into(),
            title: "test".into(),
            description: "test".into(),
            severity: "HIGH".into(),
            cwe_id: None,
            file_path: "test.rs".into(),
            line_number: 1,
            code_snippet: "bad()".into(),
            confidence: 0.5,
        };

        let fix = parse_fix_response("not valid json", &vuln);
        assert_eq!(fix.review_status, "NEEDS_REVISION");
        assert!((fix.confidence - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_parse_review_response() {
        let response = r#"{"status": "APPROVED", "comments": "Looks good", "score": 95}"#;
        let review = parse_review_response(response);
        assert_eq!(review.status, "APPROVED");
        assert_eq!(review.score, 95);
    }

    #[test]
    fn test_generate_summary_report() {
        let state = AegisState::new("https://github.com/test/repo");
        let report = generate_summary_report(&state);
        assert!(report.contains("https://github.com/test/repo"));
        assert!(report.contains("Vulnerabilities Found"));
    }

    #[test]
    fn test_generate_pr_description() {
        let mut state = AegisState::new("https://github.com/test/repo");
        state.reviewed_fixes.push(FixInfo {
            vulnerability_id: "VULN-001".into(),
            file_path: "src/db.rs".into(),
            original_code: "bad()".into(),
            fixed_code: "good()".into(),
            explanation: "Fixed the vulnerability by using parameterized queries".into(),
            confidence: 0.9,
            review_status: "APPROVED".into(),
            review_comments: "Looks good".into(),
            security_score: 95,
        });

        let description = generate_pr_description(&state);
        assert!(description.contains("VULN-001"));
        assert!(description.contains("Security Review"));
    }
}
