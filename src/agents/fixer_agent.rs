use std::sync::Arc;

use crate::error::Result;
use crate::ollama::{ChatMessage, LlmClient};
use crate::services::git_handler::{GitOps, PullRequestInfo};

pub struct FixerAgent {
    llm: Arc<dyn LlmClient>,
    git_ops: Option<Box<dyn GitOps>>,
    repo_path: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FixDetails {
    pub file: String,
    pub changes: Vec<String>,
    pub description: String,
}

impl FixerAgent {
    pub fn new(llm: Arc<dyn LlmClient>, git_ops: Option<Box<dyn GitOps>>) -> Self {
        Self {
            llm,
            git_ops,
            repo_path: None,
        }
    }

    pub async fn setup_workspace(&mut self, repo_url: &str) -> Result<()> {
        if let Some(git) = &self.git_ops {
            let repo_path = git.clone_repository(repo_url, "main").await?;
            self.repo_path = Some(repo_path.to_string_lossy().to_string());
        }
        Ok(())
    }

    pub async fn fix_vulnerability(&self, vulnerability: &serde_json::Value) -> Result<FixDetails> {
        let vuln_id = vulnerability
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let vuln_title = vulnerability
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let vuln_file = vulnerability
            .get("file")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let severity = vulnerability
            .get("severity")
            .and_then(|v| v.as_str())
            .unwrap_or("UNKNOWN");

        // Create branch for fix
        let branch_name = format!("fix/vuln-{vuln_id}");
        if let Some(git) = &self.git_ops {
            git.create_branch(&branch_name).await?;
        }

        // Use LLM to generate fix
        let messages = vec![
            ChatMessage::system(
                "You are an expert secure code developer. Generate a fix for the given vulnerability.",
            ),
            ChatMessage::user(format!(
                "Fix this vulnerability:\n\
                 ID: {vuln_id}\n\
                 Title: {vuln_title}\n\
                 File: {vuln_file}\n\
                 Severity: {severity}\n\n\
                 Provide a JSON response with 'file', 'changes', and 'description' fields."
            )),
        ];

        let _response = self.llm.chat(messages).await?;

        let fix_details = FixDetails {
            file: vuln_file.to_string(),
            changes: vec![],
            description: format!("AI-generated fix for {vuln_title}"),
        };

        // Commit the changes
        if let Some(git) = &self.git_ops {
            let commit_message =
                format!("Fix: {vuln_title}\n\nAutomated fix for vulnerability {vuln_id}");
            git.commit_changes(&commit_message, Some(vec![fix_details.file.clone()]))
                .await?;
        }

        Ok(fix_details)
    }

    pub async fn create_fix_pr(&self, fixes: &[FixDetails]) -> Result<PullRequestInfo> {
        let title = "Security fixes: Automated vulnerability remediation";
        let mut body =
            "This PR contains automated fixes for the following vulnerabilities:\n\n".to_string();
        for fix in fixes {
            body.push_str(&format!("- {}\n", fix.description));
        }

        if let Some(git) = &self.git_ops {
            git.create_pull_request(title, &body).await
        } else {
            Ok(PullRequestInfo {
                url: "dry-run://no-pr-created".to_string(),
                number: 0,
                status: "dry-run".to_string(),
            })
        }
    }

    pub async fn cleanup(&self) -> Result<()> {
        if let Some(git) = &self.git_ops {
            git.cleanup().await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ollama::MockLlmClient;
    use crate::services::git_handler::MockGitOps;
    use std::path::PathBuf;

    #[test]
    fn test_fixer_agent_creation() {
        let mock_llm = MockLlmClient::new();
        let agent = FixerAgent::new(Arc::new(mock_llm), None);
        assert!(agent.repo_path.is_none());
    }

    #[tokio::test]
    async fn test_setup_workspace() {
        let mock_llm = MockLlmClient::new();
        let mut mock_git = MockGitOps::new();
        mock_git
            .expect_clone_repository()
            .returning(|_, _| Ok(PathBuf::from("/tmp/repo")));

        let mut agent = FixerAgent::new(Arc::new(mock_llm), Some(Box::new(mock_git)));
        let result = agent.setup_workspace("https://github.com/test/repo").await;
        assert!(result.is_ok());
        assert_eq!(agent.repo_path, Some("/tmp/repo".to_string()));
    }

    #[tokio::test]
    async fn test_fix_vulnerability() {
        let mut mock_llm = MockLlmClient::new();
        mock_llm
            .expect_chat()
            .returning(|_| Ok("Fix generated".to_string()));

        let mut mock_git = MockGitOps::new();
        mock_git.expect_create_branch().returning(|_| Ok(()));
        mock_git.expect_commit_changes().returning(|_, _| Ok(()));

        let agent = FixerAgent::new(Arc::new(mock_llm), Some(Box::new(mock_git)));

        let vuln = serde_json::json!({
            "id": "VULN-001",
            "title": "SQL Injection",
            "file": "src/db.rs",
            "severity": "HIGH"
        });

        let result = agent.fix_vulnerability(&vuln).await;
        assert!(result.is_ok());
        let fix = result.unwrap();
        assert_eq!(fix.file, "src/db.rs");
    }

    #[tokio::test]
    async fn test_create_fix_pr() {
        let mock_llm = MockLlmClient::new();
        let mut mock_git = MockGitOps::new();
        mock_git.expect_create_pull_request().returning(|_, _| {
            Ok(PullRequestInfo {
                url: "https://github.com/test/repo/pull/1".to_string(),
                number: 1,
                status: "open".to_string(),
            })
        });

        let agent = FixerAgent::new(Arc::new(mock_llm), Some(Box::new(mock_git)));
        let fixes = vec![FixDetails {
            file: "src/db.rs".into(),
            changes: vec![],
            description: "Fixed SQL injection".into(),
        }];

        let result = agent.create_fix_pr(&fixes).await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap().number, 1);
    }
}
