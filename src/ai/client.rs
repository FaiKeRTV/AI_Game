//! OpenAI-совместимый HTTP-клиент: OpenRouter по умолчанию, Ollama и LM Studio тем же кодом.
//!
//! `reqwest` живёт внутри отдельного tokio-runtime; трейт `ChatClient`
//! синхронный, поэтому UI-поток вызывает его из фонового потока `Session`.

use std::time::Duration;

use super::config::AiConfig;
use super::master::AiError;

#[derive(Clone, Debug, PartialEq)]
pub struct ChatRequest {
    pub system: String,
    pub user: String,
    pub temperature: f32,
}

pub trait ChatClient: Send + Sync {
    fn complete(&self, request: &ChatRequest) -> Result<String, AiError>;
}

pub struct OpenAiClient {
    config: AiConfig,
    runtime: tokio::runtime::Runtime,
    http: reqwest::Client,
}

impl OpenAiClient {
    pub fn new(config: AiConfig) -> Result<Self, AiError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(|error| AiError::Network(format!("runtime: {error}")))?;

        let http = reqwest::Client::builder()
            // Локальные модели с рассуждениями отвечают долго; соединение
            // при этом должно отваливаться быстро, если сервер не слушает.
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(240))
            .build()
            .map_err(|error| AiError::Network(error.to_string()))?;

        Ok(Self {
            config,
            runtime,
            http,
        })
    }

    pub fn endpoint(&self) -> String {
        let base = self.config.base_url.trim_end_matches('/');
        // `localhost` может резолвиться в IPv6, а локальные серверы часто
        // слушают только IPv4: для локальных адресов идём напрямую.
        let base = if self.config.is_local() {
            base.replace("//localhost", "//127.0.0.1")
        } else {
            base.to_owned()
        };
        format!("{}/chat/completions", gemini_openai_base(&base))
    }

    async fn send(&self, request: &ChatRequest) -> Result<String, AiError> {
        let body = serde_json::json!({
            "model": self.config.model,
            "temperature": request.temperature,
            "messages": [
                { "role": "system", "content": request.system },
                { "role": "user", "content": request.user },
            ],
        });

        let mut builder = self.http.post(self.endpoint()).json(&body);
        if !self.config.api_key.trim().is_empty() {
            builder = builder.bearer_auth(self.config.api_key.trim());
        }

        let response = builder
            .send()
            .await
            .map_err(|error| AiError::Network(describe(&error)))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|error| AiError::Network(error.to_string()))?;

        if !status.is_success() {
            return Err(AiError::Network(format!(
                "HTTP {status}: {}",
                snippet(&text)
            )));
        }

        // Диагностика формата ответа: включается переменной окружения.
        if std::env::var_os("AI_GAME_RAW").is_some() {
            eprintln!("[ai] raw: {text}");
        }

        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| AiError::InvalidResponse(error.to_string()))?;

        value
            .get("choices")
            .and_then(|choices| choices.get(0))
            .and_then(|choice| choice.get("message"))
            .and_then(|message| message.get("content"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| {
                AiError::InvalidResponse("в ответе нет choices[0].message.content".to_owned())
            })
    }
}

impl ChatClient for OpenAiClient {
    fn complete(&self, request: &ChatRequest) -> Result<String, AiError> {
        if !self.config.is_ready() {
            return Err(AiError::NotConfigured);
        }
        self.runtime.block_on(self.send(request))
    }
}

/// Gemini отдаёт OpenAI-совместимый API по пути `/v1beta/openai`.
/// Если в настройках указан только `/v1beta`, дописываем `/openai`.
fn gemini_openai_base(base: &str) -> String {
    let lower = base.to_ascii_lowercase();
    if lower.contains("generativelanguage.googleapis.com") && !lower.ends_with("/openai") {
        return format!("{base}/openai");
    }
    base.to_owned()
}

fn snippet(text: &str) -> String {
    text.chars().take(300).collect()
}

/// Полная цепочка причин: без неё «error sending request» ничего не говорит.
fn describe(error: &reqwest::Error) -> String {
    let mut text = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> ChatRequest {
        ChatRequest {
            system: "system".to_owned(),
            user: "user".to_owned(),
            temperature: 0.8,
        }
    }

    #[test]
    fn endpoint_has_no_double_slash_and_uses_ipv4_for_localhost() {
        let config = AiConfig {
            base_url: "http://localhost:11434/v1/".to_owned(),
            ..AiConfig::default()
        };
        let client = OpenAiClient::new(config).expect("клиент создан");
        assert_eq!(
            client.endpoint(),
            "http://127.0.0.1:11434/v1/chat/completions"
        );
    }

    #[test]
    fn default_endpoint_is_google_gemini() {
        let client = OpenAiClient::new(AiConfig::default()).expect("клиент создан");
        assert_eq!(
            client.endpoint(),
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
    }

    #[test]
    fn bare_gemini_version_path_gets_openai_suffix() {
        let config = AiConfig {
            base_url: "https://generativelanguage.googleapis.com/v1beta/".to_owned(),
            ..AiConfig::default()
        };
        let client = OpenAiClient::new(config).expect("клиент создан");
        assert_eq!(
            client.endpoint(),
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
    }

    #[test]
    fn other_remote_endpoints_are_kept_as_is() {
        let config = AiConfig {
            base_url: "https://openrouter.ai/api/v1".to_owned(),
            ..AiConfig::default()
        };
        let client = OpenAiClient::new(config).expect("клиент создан");
        assert_eq!(
            client.endpoint(),
            "https://openrouter.ai/api/v1/chat/completions"
        );
    }

    #[test]
    fn unconfigured_client_fails_without_network() {
        let client = OpenAiClient::new(AiConfig::default()).expect("клиент создан");
        assert_eq!(
            client.complete(&request()),
            Err(AiError::NotConfigured),
            "без ключа запрос не уходит"
        );
    }
}
