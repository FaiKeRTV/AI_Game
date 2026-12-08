//! Конфиг OpenAI-совместимого клиента: Google Gemini по умолчанию,
//! OpenRouter, Ollama и LM Studio работают тем же кодом.

use std::path::{Path, PathBuf};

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
    /// Локальные серверы (Ollama, LM Studio) не требуют ключа: сюда попадают
    /// петля (`localhost`, `127.0.0.0/8`, `::1`) и приватные сети
    /// (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `*.local`).
    pub fn is_local(&self) -> bool {
        match host_of(&self.base_url) {
            Some(host) => is_loopback_or_private(host),
            None => false,
        }
    }

    /// Путь к переносимому конфигу рядом с исполняемым файлом.
    /// Позволяет отдать другу EXE вместе с уже настроенным `ai.json`.
    pub fn portable_path() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.join("ai.json"))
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

/// Хост из `base_url` без схемы, userinfo, порта и пути.
fn host_of(base: &str) -> Option<&str> {
    let after_scheme = base.split_once("://").map(|(_, rest)| rest).unwrap_or(base);
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(authority);
    if authority.is_empty() {
        return None;
    }
    if let Some(rest) = authority.strip_prefix('[') {
        // Литерал IPv6 в квадратных скобках.
        return rest.split(']').next().filter(|host| !host.is_empty());
    }
    authority.split(':').next().filter(|host| !host.is_empty())
}

/// Петля или приватный адрес — сервер по такому адресу ключа не требует.
fn is_loopback_or_private(host: &str) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    if host == "localhost" || host.ends_with(".local") || host == "::1" {
        return true;
    }
    let octets: Vec<&str> = host.split('.').collect();
    if octets.len() == 4 {
        let parsed: Vec<u8> = octets
            .iter()
            .filter_map(|octet| octet.parse().ok())
            .collect();
        if parsed.len() == 4 {
            let (a, b) = (parsed[0], parsed[1]);
            return a == 0
                || a == 127
                || a == 10
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && b == 168);
        }
    }
    false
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

    #[test]
    fn private_lan_addresses_are_local() {
        for url in [
            "http://192.168.1.5:11434/v1",
            "http://10.0.0.7:1234/v1",
            "http://172.16.5.9:8000/v1",
            "http://172.31.0.1/v1",
            "http://[::1]:11434/v1",
            "http://ollama.local:11434/v1",
        ] {
            let config = AiConfig {
                base_url: url.to_owned(),
                ..AiConfig::default()
            };
            assert!(config.is_local(), "{url} должен считаться локальным");
            assert!(config.is_ready(), "{url} не должен требовать ключ");
        }
    }

    #[test]
    fn public_and_adjacent_addresses_stay_remote() {
        for url in [
            "https://generativelanguage.googleapis.com/v1beta/openai",
            "http://172.32.0.1:8000/v1",
            "http://11.0.0.1/v1",
            "http://8.8.8.8/v1",
        ] {
            let config = AiConfig {
                base_url: url.to_owned(),
                ..AiConfig::default()
            };
            assert!(!config.is_local(), "{url} не должен считаться локальным");
            assert!(!config.is_ready(), "{url} без ключа не готов");
        }
    }

    #[test]
    fn portable_path_points_next_to_the_executable() {
        let path = AiConfig::portable_path().expect("у тестового бинаря есть путь");
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("ai.json")
        );
    }
}
