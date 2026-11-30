//! Интерфейс Мастера и фейковая реализация для тестов и разработки без сети.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::i18n::Lang;

#[derive(Clone, Debug, Default)]
pub struct WorldRequest {
    pub genre: String,
    pub era: String,
    pub tone: String,
    pub content_lang: Lang,
}

#[derive(Clone, Debug, Default)]
pub struct WorldDraft {
    pub name: String,
    pub premise: String,
    pub location: String,
}

#[derive(Clone, Debug, Default)]
pub struct TurnContext {
    pub location: String,
    pub action: String,
    pub facts: Vec<String>,
    pub lang: Lang,
}

#[derive(Clone, Debug, Default)]
pub struct MasterReply {
    pub narrative: String,
    pub suggested_actions: Vec<String>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AiError {
    #[error("сеть недоступна: {0}")]
    Network(String),
    #[error("ответ не по схеме: {0}")]
    InvalidResponse(String),
    #[error("клиент не настроен")]
    NotConfigured,
}

pub trait GameMaster: Send + Sync {
    fn new_world(&self, request: &WorldRequest) -> Result<WorldDraft, AiError>;
    fn take_turn(&self, context: &TurnContext) -> Result<MasterReply, AiError>;
}

/// Детерминированный Мастер: отвечает по шаблону и считает ходы.
#[derive(Debug, Default)]
pub struct FakeMaster {
    turns: AtomicU32,
}

impl GameMaster for FakeMaster {
    fn new_world(&self, request: &WorldRequest) -> Result<WorldDraft, AiError> {
        if request.genre.trim().is_empty() {
            return Err(AiError::InvalidResponse("жанр не задан".to_owned()));
        }
        Ok(WorldDraft {
            name: format!("Мир {}", request.genre.trim()),
            premise: format!("{} · {}", request.tone.trim(), request.era.trim()),
            location: "Деревня у переправы".to_owned(),
        })
    }

    fn take_turn(&self, context: &TurnContext) -> Result<MasterReply, AiError> {
        let turn = self.turns.fetch_add(1, Ordering::Relaxed) + 1;
        let action = context.action.trim();
        let narrative = match context.lang {
            Lang::Ru => format!("Фейковый Мастер, ход {turn}. Вы: {action}."),
            Lang::En => format!("Fake Master, turn {turn}. You: {action}."),
        };
        Ok(MasterReply {
            narrative,
            suggested_actions: vec!["Осмотреть".to_owned(), "Идти дальше".to_owned()],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_master_counts_turns() {
        let master = FakeMaster::default();
        let context = TurnContext {
            action: "Открыть дверь".to_owned(),
            lang: Lang::Ru,
            ..TurnContext::default()
        };
        let first = master.take_turn(&context).expect("ответ есть");
        let second = master.take_turn(&context).expect("ответ есть");
        assert!(first.narrative.contains("ход 1"));
        assert!(second.narrative.contains("ход 2"));
        assert!(!first.suggested_actions.is_empty());
    }

    #[test]
    fn fake_master_answers_in_content_language() {
        let master = FakeMaster::default();
        let context = TurnContext {
            action: "Look around".to_owned(),
            lang: Lang::En,
            ..TurnContext::default()
        };
        let reply = master.take_turn(&context).expect("ответ есть");
        assert!(reply.narrative.starts_with("Fake Master"));
    }

    #[test]
    fn empty_genre_is_rejected() {
        let master = FakeMaster::default();
        let error = master
            .new_world(&WorldRequest::default())
            .expect_err("пустой жанр недопустим");
        assert!(matches!(error, AiError::InvalidResponse(_)));
    }
}
