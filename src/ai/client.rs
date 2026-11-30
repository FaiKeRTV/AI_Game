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
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|error| AiError::Network(error.to_string()))?;

        Ok(Self {
            config,
            runtime,
            http,
        })
    }

    pub fn endpoint(&self) -> String {
        format!(
            "{}/chat/completions",
            self.config.base_url.trim_end_matches('/')
        )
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
            .map_err(|error| AiError::Network(error.to_string()))?;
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

fn snippet(text: &str) -> String {
    text.chars().take(300).collect()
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
    fn endpoint_has_no_double_slash() {
        let config = AiConfig {
            base_url: "http://localhost:11434/v1/".to_owned(),
            ..AiConfig::default()
        };
        let client = OpenAiClient::new(config).expect("клиент создан");
        assert_eq!(
            client.endpoint(),
            "http://localhost:11434/v1/chat/completions"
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
