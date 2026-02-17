use crate::error::Result;
use crate::services::git_handler::GitOps;
use crate::services::testing_harness::{TestReport, TestingHarness};

pub struct TesterAgent {
    harness: TestingHarness,
    git_ops: Option<Box<dyn GitOps>>,
    workspace_dir: String,
}

impl TesterAgent {
    pub fn new(workspace_dir: &str, git_ops: Option<Box<dyn GitOps>>) -> Self {
        Self {
            harness: TestingHarness::new(workspace_dir),
            git_ops,
            workspace_dir: workspace_dir.to_string(),
        }
    }

    pub async fn setup_workspace(&self, repo_url: &str) -> Result<String> {
        if let Some(git) = &self.git_ops {
            let path = git.clone_repository(repo_url, "main").await?;
            Ok(path.to_string_lossy().to_string())
        } else {
            Ok(self.workspace_dir.clone())
        }
    }

    pub async fn run_tests(&self) -> Result<TestReport> {
        self.harness.run_tests().await
    }

    pub fn generate_report(&self, report: &TestReport) -> String {
        self.harness.generate_report(report)
    }

    pub fn validate_results(&self, report: &TestReport) -> bool {
        self.harness.validate_results(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_tester_agent_run_tests() {
        let agent = TesterAgent::new("/tmp/workspace", None);
        let report = agent.run_tests().await.unwrap();
        assert_eq!(report.status, "completed");
    }

    #[test]
    fn test_tester_agent_generate_report() {
        let agent = TesterAgent::new("/tmp/workspace", None);
        let report = TestReport {
            total_tests: 10,
            passed: 10,
            failed: 0,
            status: "completed".to_string(),
        };
        let text = agent.generate_report(&report);
        assert!(text.contains("10/10 passed"));
    }

    #[test]
    fn test_tester_agent_validate() {
        let agent = TesterAgent::new("/tmp/workspace", None);
        let passing = TestReport {
            total_tests: 5,
            passed: 5,
            failed: 0,
            status: "completed".to_string(),
        };
        assert!(agent.validate_results(&passing));
    }
}
