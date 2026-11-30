//! Конфиг OpenAI-совместимого клиента: OpenRouter по умолчанию, Ollama и LM Studio тем же кодом.

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AiConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub temperature: f32,
    pub context_budget_chars: usize,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            base_url: "https://openrouter.ai/api/v1".to_owned(),
            api_key: String::new(),
            model: "openai/gpt-4o-mini".to_owned(),
            temperature: 0.8,
            context_budget_chars: 6000,
        }
    }
}

impl AiConfig {
    /// Локальные серверы (Ollama, LM Studio) не требуют ключа.
    pub fn is_local(&self) -> bool {
        let base = self.base_url.to_ascii_lowercase();
        base.contains("localhost") || base.contains("127.0.0.1") || base.contains("0.0.0.0")
    }

    pub fn is_ready(&self) -> bool {
        !self.model.trim().is_empty() && (self.is_local() || !self.api_key.trim().is_empty())
    }

    pub fn clamped_temperature(&self) -> f32 {
        self.temperature.clamp(0.0, 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_not_ready() {
        let config = AiConfig::default();
        assert!(!config.is_ready());
        assert!(!config.is_local());
    }

    #[test]
    fn local_endpoint_needs_no_key() {
        let config = AiConfig {
            base_url: "http://localhost:11434/v1".to_owned(),
            ..AiConfig::default()
        };
        assert!(config.is_local());
        assert!(config.is_ready());
    }

    #[test]
    fn key_makes_remote_ready() {
        let config = AiConfig {
            api_key: "sk-test".to_owned(),
            ..AiConfig::default()
        };
        assert!(config.is_ready());
    }

    #[test]
    fn empty_model_is_never_ready() {
        let config = AiConfig {
            api_key: "sk-test".to_owned(),
            model: "  ".to_owned(),
            ..AiConfig::default()
        };
        assert!(!config.is_ready());
    }

    #[test]
    fn temperature_is_clamped() {
        let config = AiConfig {
            temperature: 5.0,
            ..AiConfig::default()
        };
        assert!((config.clamped_temperature() - 2.0).abs() < f32::EPSILON);
    }
}
