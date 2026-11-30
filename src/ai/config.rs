//! Конфиг OpenAI-совместимого клиента: Google Gemini по умолчанию,
//! OpenRouter, Ollama и LM Studio работают тем же кодом.

use std::path::Path;

/// OpenAI-совместимый шлюз Google Gemini.
pub const GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai";
/// Модель, на которой прогоняются тесты.
pub const GEMINI_MODEL: &str = "gemini-3.5-flash-lite";
/// Переменные окружения, откуда берётся ключ Gemini (в порядке приоритета).
pub const API_KEY_ENV_VARS: [&str; 3] = ["GEMINI_API_KEY", "GOOGLE_API_KEY", "AI_GAME_API_KEY"];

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
            base_url: GEMINI_BASE_URL.to_owned(),
            api_key: String::new(),
            model: GEMINI_MODEL.to_owned(),
            temperature: 0.8,
            context_budget_chars: 6000,
        }
    }
}

impl AiConfig {
    /// Пресет Google Gemini с ключом из окружения (`GEMINI_API_KEY`,
    /// `GOOGLE_API_KEY` или `AI_GAME_API_KEY`).
    pub fn google_gemini() -> Self {
        Self {
            api_key: Self::api_key_from_env().unwrap_or_default(),
            ..Self::default()
        }
    }

    /// Первый непустой ключ из переменных окружения.
    pub fn api_key_from_env() -> Option<String> {
        API_KEY_ENV_VARS
            .iter()
            .find_map(|name| std::env::var(name).ok())
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    }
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

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_owned())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }

    /// Читает конфиг с диска; битый или отсутствующий файл даёт значения по умолчанию.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::from_json(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, self.to_json())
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
    fn default_config_targets_google_gemini() {
        let config = AiConfig::default();
        assert_eq!(config.base_url, GEMINI_BASE_URL);
        assert_eq!(config.model, GEMINI_MODEL);
        assert!(
            config
                .base_url
                .contains("generativelanguage.googleapis.com"),
            "по умолчанию ходим в Google"
        );
    }

    #[test]
    fn gemini_preset_takes_key_from_environment() {
        // Изолируем тест от реальных переменных окружения пользователя.
        for name in API_KEY_ENV_VARS {
            // SAFETY: тест не читает окружение параллельно с этой записью
            // и не полагается на прежние значения.
            unsafe { std::env::remove_var(name) };
        }
        unsafe { std::env::set_var("GEMINI_API_KEY", "  gemini-test-key  ") };

        let config = AiConfig::google_gemini();
        assert_eq!(config.model, GEMINI_MODEL);
        assert_eq!(config.api_key, "gemini-test-key");
        assert!(config.is_ready());

        unsafe { std::env::remove_var("GEMINI_API_KEY") };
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

    #[test]
    fn json_roundtrip_keeps_all_fields() {
        let config = AiConfig {
            base_url: "http://localhost:11434/v1".to_owned(),
            api_key: "secret".to_owned(),
            model: "llama3".to_owned(),
            temperature: 0.4,
            context_budget_chars: 4096,
        };
        let restored = AiConfig::from_json(&config.to_json()).expect("json валиден");
        assert_eq!(restored, config);
    }

    #[test]
    fn broken_json_is_an_error_and_missing_file_is_default() {
        assert!(AiConfig::from_json("{").is_err());

        let path = std::env::temp_dir().join(format!(
            "ai_game_missing_config_{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        assert_eq!(AiConfig::load(&path), AiConfig::default());
    }

    #[test]
    fn config_saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("ai_game_config_test_{}", std::process::id()));
        let path = dir.join("ai.json");
        let config = AiConfig {
            api_key: "sk-test".to_owned(),
            temperature: 1.1,
            ..AiConfig::default()
        };
        config.save(&path).expect("конфиг сохранён");
        assert_eq!(AiConfig::load(&path), config);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
