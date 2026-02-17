use std::sync::Arc;

use crate::error::Result;
use crate::ollama::{ChatMessage, LlmClient};

pub struct ResearcherAgent {
    llm: Arc<dyn LlmClient>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ResearchFindings {
    pub vulnerability_id: String,
    pub severity: String,
    pub impact: String,
    pub remediation_approaches: Vec<String>,
    pub references: Vec<String>,
    pub llm_analysis: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FixApproach {
    pub approach: String,
    pub complexity: String,
    pub risk_level: String,
    pub estimated_time: String,
    pub llm_details: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FixRecommendation {
    pub recommended_approach: FixApproach,
    pub justification: String,
    pub implementation_steps: Vec<String>,
    pub llm_recommendation: String,
}

impl ResearcherAgent {
    pub fn new(llm: Arc<dyn LlmClient>) -> Self {
        Self { llm }
    }

    pub async fn research_vulnerability(
        &self,
        vulnerability_details: &serde_json::Value,
    ) -> Result<ResearchFindings> {
        let vuln_id = vulnerability_details
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let vuln_type = vulnerability_details
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown");
        let severity = vulnerability_details
            .get("severity")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown");

        let messages = vec![
            ChatMessage::system("You are an expert cybersecurity researcher."),
            ChatMessage::user(format!(
                "Research this vulnerability and provide findings:\n\
                 ID: {vuln_id}\n\
                 Type: {vuln_type}\n\
                 Severity: {severity}\n\n\
                 Provide: severity assessment, impact analysis, remediation approaches, and references."
            )),
        ];

        let response = self.llm.chat(messages).await?;

        Ok(ResearchFindings {
            vulnerability_id: vuln_id.to_string(),
            severity: severity.to_string(),
            impact: "Potential remote code execution".to_string(),
            remediation_approaches: vec![],
            references: vec![],
            llm_analysis: response,
        })
    }

    pub async fn analyze_fix_approaches(
        &self,
        findings: &ResearchFindings,
    ) -> Result<Vec<FixApproach>> {
        let messages = vec![
            ChatMessage::system(
                "You are an expert cybersecurity researcher specializing in vulnerability remediation.",
            ),
            ChatMessage::user(format!(
                "Analyze fix approaches for vulnerability: {}\n\
                 Severity: {}\n\
                 Impact: {}\n\n\
                 Provide a list of fix approaches with complexity and risk levels.",
                findings.vulnerability_id, findings.severity, findings.impact
            )),
        ];

        let response = self.llm.chat(messages).await?;

        Ok(vec![FixApproach {
            approach: "patch".to_string(),
            complexity: "medium".to_string(),
            risk_level: "low".to_string(),
            estimated_time: "2 hours".to_string(),
            llm_details: response,
        }])
    }

    pub async fn generate_fix_recommendation(
        &self,
        findings: &ResearchFindings,
        approaches: &[FixApproach],
    ) -> Result<FixRecommendation> {
        let approaches_text: String = approaches
            .iter()
            .map(|a| {
                format!(
                    "- {} (complexity: {}, risk: {})",
                    a.approach, a.complexity, a.risk_level
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        let messages = vec![
            ChatMessage::system("You are an expert cybersecurity advisor."),
            ChatMessage::user(format!(
                "Recommend the best fix approach for vulnerability: {}\n\
                 Severity: {}\n\
                 Available approaches:\n{approaches_text}\n\n\
                 Provide a recommendation with justification and implementation steps.",
                findings.vulnerability_id, findings.severity
            )),
        ];

        let response = self.llm.chat(messages).await?;

        Ok(FixRecommendation {
            recommended_approach: approaches.first().cloned().unwrap_or_else(|| FixApproach {
                approach: "unknown".into(),
                complexity: "unknown".into(),
                risk_level: "unknown".into(),
                estimated_time: "unknown".into(),
                llm_details: String::new(),
            }),
            justification:
                "This approach provides the best balance of security and implementation complexity"
                    .to_string(),
            implementation_steps: vec![],
            llm_recommendation: response,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ollama::MockLlmClient;

    #[test]
    fn test_researcher_agent_creation() {
        let mock = MockLlmClient::new();
        let _agent = ResearcherAgent::new(Arc::new(mock));
    }

    #[tokio::test]
    async fn test_research_vulnerability() {
        let mut mock = MockLlmClient::new();
        mock.expect_chat()
            .returning(|_| Ok("Detailed analysis...".to_string()));

        let agent = ResearcherAgent::new(Arc::new(mock));
        let vuln = serde_json::json!({
            "id": "VULN-001",
            "type": "SQL Injection",
            "severity": "HIGH"
        });

        let result = agent.research_vulnerability(&vuln).await;
        assert!(result.is_ok());
        let findings = result.unwrap();
        assert_eq!(findings.vulnerability_id, "VULN-001");
        assert_eq!(findings.severity, "HIGH");
    }

    #[tokio::test]
    async fn test_analyze_fix_approaches() {
        let mut mock = MockLlmClient::new();
        mock.expect_chat()
            .returning(|_| Ok("Approach analysis...".to_string()));

        let agent = ResearcherAgent::new(Arc::new(mock));
        let findings = ResearchFindings {
            vulnerability_id: "VULN-001".into(),
            severity: "HIGH".into(),
            impact: "RCE".into(),
            remediation_approaches: vec![],
            references: vec![],
            llm_analysis: "test".into(),
        };

        let result = agent.analyze_fix_approaches(&findings).await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn test_generate_fix_recommendation() {
        let mut mock = MockLlmClient::new();
        mock.expect_chat()
            .returning(|_| Ok("Recommendation...".to_string()));

        let agent = ResearcherAgent::new(Arc::new(mock));
        let findings = ResearchFindings {
            vulnerability_id: "VULN-001".into(),
            severity: "HIGH".into(),
            impact: "RCE".into(),
            remediation_approaches: vec![],
            references: vec![],
            llm_analysis: "test".into(),
        };
        let approaches = vec![FixApproach {
            approach: "patch".into(),
            complexity: "medium".into(),
            risk_level: "low".into(),
            estimated_time: "2h".into(),
            llm_details: "details".into(),
        }];

        let result = agent
            .generate_fix_recommendation(&findings, &approaches)
            .await;
        assert!(result.is_ok());
        let rec = result.unwrap();
        assert_eq!(rec.recommended_approach.approach, "patch");
    }
}
