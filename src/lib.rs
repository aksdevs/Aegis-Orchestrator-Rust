pub mod agents;
pub mod config;
pub mod error;
pub mod ollama;
pub mod server;
pub mod services;
pub mod workflow;

// Re-export the OrchestratorApp as a public module item
pub mod lib_app {
    use std::sync::Arc;

    use crate::config::{AegisConfig, ModelType};
    use crate::error::Result;
    use crate::ollama::OllamaClient;
    use crate::workflow::engine::WorkflowEngine;
    use crate::workflow::nodes::WorkflowNodes;
    use crate::workflow::state::AegisState;

    pub struct OrchestratorApp {
        config: AegisConfig,
    }

    impl OrchestratorApp {
        pub fn new(config: AegisConfig) -> Self {
            Self { config }
        }

        pub async fn process_repository(&self, repo_url: &str) -> Result<AegisState> {
            tracing::info!("Starting security analysis for repository: {repo_url}");

            let scanner_config = self
                .config
                .get_model_config(ModelType::VulnerabilityScanner);
            let researcher_config = self.config.get_model_config(ModelType::SecurityResearcher);
            let fixer_config = self.config.get_model_config(ModelType::CodeFixer);
            let reviewer_config = self.config.get_model_config(ModelType::CodeReviewer);

            let scanner: Arc<dyn crate::ollama::LlmClient> = Arc::new(OllamaClient::new(
                &scanner_config.base_url,
                &scanner_config.model_name,
                scanner_config.temperature,
                scanner_config.max_tokens,
            ));
            let researcher: Arc<dyn crate::ollama::LlmClient> = Arc::new(OllamaClient::new(
                &researcher_config.base_url,
                &researcher_config.model_name,
                researcher_config.temperature,
                researcher_config.max_tokens,
            ));
            let fixer: Arc<dyn crate::ollama::LlmClient> = Arc::new(OllamaClient::new(
                &fixer_config.base_url,
                &fixer_config.model_name,
                fixer_config.temperature,
                fixer_config.max_tokens,
            ));
            let reviewer: Arc<dyn crate::ollama::LlmClient> = Arc::new(OllamaClient::new(
                &reviewer_config.base_url,
                &reviewer_config.model_name,
                reviewer_config.temperature,
                reviewer_config.max_tokens,
            ));

            let nodes = WorkflowNodes::new(
                scanner,
                researcher,
                fixer,
                reviewer,
                None,
                self.config.clone(),
            );

            let engine = WorkflowEngine::new(nodes);
            let state = AegisState::new(repo_url);

            engine.run(state).await
        }

        pub fn list_supported_vulnerability_types(&self) -> SupportedVulnerabilities {
            SupportedVulnerabilities {
                supported_vulnerabilities: vec![
                    VulnType {
                        vuln_type: "SQL Injection".into(),
                        cwe_ids: vec!["CWE-89".into()],
                        description: "Improper neutralization of SQL commands".into(),
                    },
                    VulnType {
                        vuln_type: "Cross-Site Scripting (XSS)".into(),
                        cwe_ids: vec!["CWE-79".into(), "CWE-80".into()],
                        description: "Improper neutralization of script-related HTML tags".into(),
                    },
                    VulnType {
                        vuln_type: "Command Injection".into(),
                        cwe_ids: vec!["CWE-78".into()],
                        description: "OS command injection vulnerabilities".into(),
                    },
                    VulnType {
                        vuln_type: "Path Traversal".into(),
                        cwe_ids: vec!["CWE-22".into()],
                        description: "Path traversal and directory traversal".into(),
                    },
                    VulnType {
                        vuln_type: "Insecure Deserialization".into(),
                        cwe_ids: vec!["CWE-502".into()],
                        description: "Deserialization of untrusted data".into(),
                    },
                    VulnType {
                        vuln_type: "Authentication Issues".into(),
                        cwe_ids: vec!["CWE-287".into(), "CWE-306".into()],
                        description: "Authentication and authorization weaknesses".into(),
                    },
                    VulnType {
                        vuln_type: "Cryptographic Issues".into(),
                        cwe_ids: vec!["CWE-327".into(), "CWE-328".into()],
                        description: "Weak or broken cryptographic implementations".into(),
                    },
                ],
                ai_models: AiModels {
                    vulnerability_scanner: self
                        .config
                        .get_model_config(ModelType::VulnerabilityScanner)
                        .model_name
                        .clone(),
                    security_researcher: self
                        .config
                        .get_model_config(ModelType::SecurityResearcher)
                        .model_name
                        .clone(),
                    code_fixer: self
                        .config
                        .get_model_config(ModelType::CodeFixer)
                        .model_name
                        .clone(),
                    code_reviewer: self
                        .config
                        .get_model_config(ModelType::CodeReviewer)
                        .model_name
                        .clone(),
                },
                llm_provider: "Ollama".into(),
                ollama_base_url: self.config.ollama_base_url.clone(),
            }
        }
    }

    #[derive(Debug, serde::Serialize)]
    pub struct SupportedVulnerabilities {
        pub supported_vulnerabilities: Vec<VulnType>,
        pub ai_models: AiModels,
        pub llm_provider: String,
        pub ollama_base_url: String,
    }

    #[derive(Debug, serde::Serialize)]
    pub struct VulnType {
        #[serde(rename = "type")]
        pub vuln_type: String,
        pub cwe_ids: Vec<String>,
        pub description: String,
    }

    #[derive(Debug, serde::Serialize)]
    pub struct AiModels {
        pub vulnerability_scanner: String,
        pub security_researcher: String,
        pub code_fixer: String,
        pub code_reviewer: String,
    }
}
