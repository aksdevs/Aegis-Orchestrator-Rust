use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelType {
    VulnerabilityScanner,
    SecurityResearcher,
    CodeFixer,
    CodeReviewer,
}

#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub model_name: String,
    pub base_url: String,
    pub temperature: f32,
    pub max_tokens: u32,
}

#[derive(Debug, Clone)]
pub struct AegisConfig {
    pub ollama_base_url: String,
    pub ollama_model: String,
    pub workspace_dir: String,
    pub models: HashMap<ModelType, LlmConfig>,
}

impl AegisConfig {
    pub fn from_env() -> Self {
        let ollama_base_url =
            std::env::var("OLLAMA_BASE_URL").unwrap_or_else(|_| "http://localhost:11434".into());
        let ollama_model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| "llama3.1".into());
        let workspace_dir = std::env::var("WORKSPACE_DIR").unwrap_or_else(|_| "./workspace".into());

        let mut models = HashMap::new();

        models.insert(
            ModelType::VulnerabilityScanner,
            LlmConfig {
                model_name: ollama_model.clone(),
                base_url: ollama_base_url.clone(),
                temperature: 0.1,
                max_tokens: 2048,
            },
        );

        models.insert(
            ModelType::SecurityResearcher,
            LlmConfig {
                model_name: ollama_model.clone(),
                base_url: ollama_base_url.clone(),
                temperature: 0.2,
                max_tokens: 4096,
            },
        );

        models.insert(
            ModelType::CodeFixer,
            LlmConfig {
                model_name: ollama_model.clone(),
                base_url: ollama_base_url.clone(),
                temperature: 0.1,
                max_tokens: 4096,
            },
        );

        models.insert(
            ModelType::CodeReviewer,
            LlmConfig {
                model_name: ollama_model.clone(),
                base_url: ollama_base_url.clone(),
                temperature: 0.1,
                max_tokens: 2048,
            },
        );

        Self {
            ollama_base_url,
            ollama_model,
            workspace_dir,
            models,
        }
    }

    pub fn get_model_config(&self, model_type: ModelType) -> &LlmConfig {
        self.models
            .get(&model_type)
            .expect("All model types should be configured")
    }

    pub fn validate(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = AegisConfig::from_env();
        assert!(config.validate());
        assert_eq!(config.models.len(), 4);
    }

    #[test]
    fn test_model_configs() {
        let config = AegisConfig::from_env();

        let scanner = config.get_model_config(ModelType::VulnerabilityScanner);
        assert!((scanner.temperature - 0.1).abs() < f32::EPSILON);
        assert_eq!(scanner.max_tokens, 2048);

        let researcher = config.get_model_config(ModelType::SecurityResearcher);
        assert!((researcher.temperature - 0.2).abs() < f32::EPSILON);
        assert_eq!(researcher.max_tokens, 4096);

        let fixer = config.get_model_config(ModelType::CodeFixer);
        assert!((fixer.temperature - 0.1).abs() < f32::EPSILON);
        assert_eq!(fixer.max_tokens, 4096);

        let reviewer = config.get_model_config(ModelType::CodeReviewer);
        assert!((reviewer.temperature - 0.1).abs() < f32::EPSILON);
        assert_eq!(reviewer.max_tokens, 2048);
    }
}
