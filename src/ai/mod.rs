//! Слой ИИ: конфиг, клиент, протокол, промпты, контекст и Мастер.
//!
//! Модель предлагает нарратив и патч, движок проверяет и применяет.
//! Тесты не ходят в сеть: клиент подменяется скриптованным.

pub mod client;
pub mod config;
pub mod master;
pub mod prompt;
pub mod protocol;
pub mod retrieval;

pub use client::{ChatClient, ChatRequest, OpenAiClient};
pub use config::{AiConfig, GEMINI_BASE_URL, GEMINI_MODEL};
pub use master::{
    AiError, CheckOutcome, DiceRequest, FakeMaster, GameMaster, MasterReply, OpenAiMaster,
    TurnContext, WorldDraft, WorldRequest,
};
pub use retrieval::{BuiltContext, DEFAULT_BUDGET, build as build_context};
