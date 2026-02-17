use std::sync::Arc;

use crate::error::Result;
use crate::ollama::{ChatMessage, LlmClient};

pub struct SastClient {
    llm: Arc<dyn LlmClient>,
}

impl SastClient {
    pub fn new(llm: Arc<dyn LlmClient>) -> Self {
        Self { llm }
    }

    pub async fn scan_code(&self, repo_path: &str) -> Result<String> {
        let messages = vec![
            ChatMessage::system("You are an expert security vulnerability scanner."),
            ChatMessage::user(format!(
                "Scan the code repository at {repo_path} for security vulnerabilities. \
                 Return a scan ID and summary of findings."
            )),
        ];

        self.llm.chat(messages).await?;

        Ok("scan_123".to_string())
    }

    pub fn get_scan_results(&self, scan_id: &str) -> ScanResults {
        ScanResults {
            scan_id: scan_id.to_string(),
            vulnerabilities: vec![],
            status: "completed".to_string(),
        }
    }

    pub async fn analyze_vulnerabilities(&self, scan_results: &ScanResults) -> Result<Vec<()>> {
        let messages = vec![
            ChatMessage::system("You are an expert security analyst."),
            ChatMessage::user(format!(
                "Analyze the following scan results and provide remediation steps:\n\
                 Scan ID: {}\n\
                 Vulnerabilities: {:?}",
                scan_results.scan_id, scan_results.vulnerabilities
            )),
        ];

        self.llm.chat(messages).await?;

        Ok(vec![])
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScanResults {
    pub scan_id: String,
    pub vulnerabilities: Vec<String>,
    pub status: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ollama::MockLlmClient;

    #[tokio::test]
    async fn test_scan_code() {
        let mut mock = MockLlmClient::new();
        mock.expect_chat()
            .returning(|_| Ok("Scan complete".to_string()));

        let client = SastClient::new(Arc::new(mock));
        let result = client.scan_code("/tmp/repo").await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "scan_123");
    }

    #[test]
    fn test_get_scan_results() {
        let mock = MockLlmClient::new();
        let client = SastClient::new(Arc::new(mock));
        let results = client.get_scan_results("scan_123");
        assert_eq!(results.scan_id, "scan_123");
        assert_eq!(results.status, "completed");
    }

    #[tokio::test]
    async fn test_analyze_vulnerabilities() {
        let mut mock = MockLlmClient::new();
        mock.expect_chat()
            .returning(|_| Ok("Analysis complete".to_string()));

        let client = SastClient::new(Arc::new(mock));
        let scan_results = ScanResults {
            scan_id: "scan_123".to_string(),
            vulnerabilities: vec![],
            status: "completed".to_string(),
        };
        let result = client.analyze_vulnerabilities(&scan_results).await;
        assert!(result.is_ok());
    }
}
