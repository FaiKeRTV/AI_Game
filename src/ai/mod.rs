//! Слой ИИ: конфиг и интерфейс Мастера.
//!
//! Фаза 0 даёт только контракт и фейковую реализацию, чтобы UI и тесты
//! работали без сети. HTTP-клиент, промпты и парсинг JSON — фаза 4.

pub mod config;
pub mod master;

pub use config::AiConfig;
pub use master::{
    AiError, FakeMaster, GameMaster, MasterReply, TurnContext, WorldDraft, WorldRequest,
};
