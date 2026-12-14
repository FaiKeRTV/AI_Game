//! Интерфейс Мастера, фейковая реализация и настоящий Мастер поверх клиента.
//!
//! Модель предлагает нарратив и патч, движок всё проверяет. Один повтор
//! «строго JSON», затем текстовый фолбэк — игра не ломается из-за формата.

use std::sync::Arc;

use crate::domain::Ability;
use crate::domain::patch::{DiaryNoteSpec, FactSpec, ItemSpec, NpcSpec, QuestSpec, StatePatch};
use crate::i18n::Lang;

use super::client::{ChatClient, ChatRequest};
use super::config::AiConfig;
use super::prompt;
use super::protocol;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldRequest {
    pub genre: String,
    pub era: String,
    pub tone: String,
    pub content_lang: Lang,
}

/// Черновик мира от Мастера; движок сам создаёт `GameState` и проверяет числа.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldDraft {
    pub name: String,
    pub premise: String,
    pub location: String,
    pub hero_name: String,
    pub stats: [u8; 6],
    pub max_hp: u16,
    pub ac: u8,
    pub gold: i64,
    pub items: Vec<ItemSpec>,
    pub npcs: Vec<NpcSpec>,
    pub quests: Vec<QuestSpec>,
    pub facts: Vec<FactSpec>,
}

impl Default for WorldDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            premise: String::new(),
            location: String::new(),
            hero_name: "Странник".to_owned(),
            stats: [12; 6],
            max_hp: 30,
            ac: 12,
            gold: 10,
            items: Vec::new(),
            npcs: Vec::new(),
            quests: Vec::new(),
            facts: Vec::new(),
        }
    }
}

/// Итог проверки, который Мастер обязан отыграть отдельным ходом.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    Success,
    Failure,
}

#[derive(Clone, Debug, Default)]
pub struct TurnContext {
    pub location: String,
    pub action: String,
    pub facts: Vec<String>,
    /// Что реально лежит у героя: Мастер не вправе добавлять снаряжение.
    pub inventory: Vec<String>,
    /// Факты боя: если заданы, Мастер только описывает сцену, без бросков.
    pub combat: Option<String>,
    /// Готовый контекст из `ai::retrieval`; если пуст, берутся `facts`.
    pub context: String,
    pub lang: Lang,
    /// `Some` — это второй запрос: Мастер отыгрывает последствия проверки,
    /// новых бросков не заказывает.
    pub outcome: Option<CheckOutcome>,
    /// Жанр кампании (фэнтези, киберпанк, пост-апокалипсис и т.д.).
    /// Мастер ОБЯЗАН соблюдать этот жанр и не выводить персонажей/события
    /// из других сеттингов (нет космических станций в фэнтези, нет магии в хард-сайфай).
    pub genre: String,
    /// Сколько раз подряд игрок повторял это же действие (0 = впервые).
    /// Мастер использует это для повышения DC и наказаний за провалы.
    pub repeated_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiceRequest {
    pub reason: String,
    pub ability: Ability,
    pub dc: u8,
    /// Если true — действие настолько сложное (воскрешение, убийство гораздо сильнего врага
    /// незаметно и т.п.), что оно может сработать ТОЛЬКО при критическом успехе (20 на кубе
    /// или разница total - DC >= 10). Обычный успех считается провалом.
    pub requires_crit: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MasterReply {
    pub narrative: String,
    pub suggested_actions: Vec<String>,
    /// Патч состояния, который движок проверит и применит.
    pub patch: Option<StatePatch>,
    /// Проверки, которые движок бросит сам.
    pub dice_requests: Vec<DiceRequest>,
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
    turns: std::sync::atomic::AtomicU32,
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
            hero_name: "Кейл из Тарна".to_owned(),
            stats: [14, 12, 13, 10, 15, 8],
            max_hp: 45,
            ac: 15,
            gold: 12,
            items: vec![ItemSpec {
                name: "Дорожный плащ".to_owned(),
                qty: 1,
                weight: 1.0,
                description: "Тёплый плащ путника.".to_owned(),
            }],
            npcs: vec![
                NpcSpec {
                    name: "Дорн".to_owned(),
                    role: "трактирщик".to_owned(),
                    ..NpcSpec::default()
                },
                NpcSpec {
                    name: "Марта".to_owned(),
                    role: "знахарка".to_owned(),
                    ..NpcSpec::default()
                },
                NpcSpec {
                    name: "Старый Тиб".to_owned(),
                    role: "перевозчик".to_owned(),
                    ..NpcSpec::default()
                },
            ],
            quests: vec![
                QuestSpec {
                    title: "Найти ключ".to_owned(),
                    objectives: vec![crate::domain::patch::ObjectiveSpec {
                        text: "Обыскать таверну".to_owned(),
                        target: 3,
                    }],
                },
                QuestSpec {
                    title: "Проводить Марту".to_owned(),
                    objectives: Vec::new(),
                },
            ],
            facts: vec![FactSpec {
                key: "мир создан".to_owned(),
                statement: "Кампания началась у переправы".to_owned(),
                importance: 3,
            }],
        })
    }

    fn take_turn(&self, context: &TurnContext) -> Result<MasterReply, AiError> {
        let turn = self
            .turns
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        let action = context.action.trim();
        let narrative = if let Some(facts) = context.combat.as_deref() {
            match context.lang {
                Lang::Ru => format!("Фейковый Мастер. Бой: {facts}"),
                Lang::En => format!("Fake Master. Combat: {facts}"),
            }
        } else {
            match context.lang {
                Lang::Ru => format!("Фейковый Мастер, ход {turn}. Вы: {action}."),
                Lang::En => format!("Fake Master, turn {turn}. You: {action}."),
            }
        };
        Ok(MasterReply {
            narrative,
            suggested_actions: vec!["Осмотреть".to_owned(), "Идти дальше".to_owned()],
            ..MasterReply::default()
        })
    }
}

/// Настоящий Мастер: клиент + промпты + разбор ответа с ремонтом.
pub struct OpenAiMaster {
    client: Arc<dyn ChatClient>,
    config: AiConfig,
}

impl OpenAiMaster {
    pub fn new(client: Arc<dyn ChatClient>, config: AiConfig) -> Self {
        Self { client, config }
    }

    fn ask(&self, system: &str, user: &str) -> Result<String, AiError> {
        self.client.complete(&ChatRequest {
            system: system.to_owned(),
            user: user.to_owned(),
            temperature: self.config.clamped_temperature(),
        })
    }

    fn ask_strict(&self, system: &str, user: &str) -> Result<String, AiError> {
        let strict = format!("{system}\n{}", prompt::strict_json_suffix());
        self.ask(&strict, user)
    }
}

impl GameMaster for OpenAiMaster {
    fn new_world(&self, request: &WorldRequest) -> Result<WorldDraft, AiError> {
        let system = prompt::system_prompt(request.content_lang, &request.genre);
        let user = prompt::world_prompt(request);
        let first = self.ask(&system, &user)?;

        match protocol::parse_world(&first) {
            Ok(world) => Ok(world),
            Err(_) => {
                let second = self.ask_strict(&system, &user)?;
                protocol::parse_world(&second)
                    .map_err(|error| AiError::InvalidResponse(error.to_string()))
            }
        }
    }

    fn take_turn(&self, context: &TurnContext) -> Result<MasterReply, AiError> {
        let system = prompt::system_prompt(context.lang, &context.genre);
        let user = prompt::turn_prompt(context, self.config.context_budget_chars);
        let first = self.ask(&system, &user)?;

        let reply = match protocol::parse_turn(&first) {
            Ok(reply) => reply,
            Err(_) => {
                let second = self.ask_strict(&system, &user)?;
                match protocol::parse_turn(&second) {
                    Ok(reply) => reply,
                    // Модель так и не дала JSON: показываем текст как нарратив.
                    Err(_) => return text_fallback(&second),
                }
            }
        };

        Ok(into_master_reply(reply))
    }
}

fn text_fallback(raw: &str) -> Result<MasterReply, AiError> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(AiError::InvalidResponse("пустой ответ".to_owned()));
    }
    let narrative: String = text.chars().take(2000).collect();
    Ok(MasterReply {
        narrative,
        ..MasterReply::default()
    })
}

fn into_master_reply(reply: protocol::TurnReply) -> MasterReply {
    let mut patch = reply
        .state_patch
        .map(protocol::RawPatch::into_patch)
        .unwrap_or_default();

    if let Some(setup) = reply.start_combat {
        patch.start_combat = Some(setup);
    }
    if let Some(note) = reply.diary_note {
        patch.diary_note = Some(note.into_spec());
    }

    let patch = if patch == StatePatch::default() {
        None
    } else {
        Some(patch)
    };

    MasterReply {
        narrative: reply.narrative.trim().to_owned(),
        suggested_actions: reply.suggested_actions,
        patch,
        dice_requests: reply
            .dice_requests
            .into_iter()
            .map(|raw| DiceRequest {
                reason: if raw.reason.trim().is_empty() {
                    "проверка".to_owned()
                } else {
                    raw.reason.trim().to_owned()
                },
                ability: raw
                    .ability
                    .as_deref()
                    .and_then(crate::rules::ability_from)
                    .unwrap_or(Ability::Wisdom),
                dc: raw.dc.unwrap_or(12).clamp(1, 30),
                requires_crit: raw.requires_crit,
            })
            .collect(),
    }
}

/// Запись дневника из ответа Мастера (реэкспорт для удобства тестов).
pub type MasterDiaryNote = DiaryNoteSpec;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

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
        assert!(first.patch.is_none());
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

    #[test]
    fn fake_world_has_npcs_quests_and_facts() {
        let master = FakeMaster::default();
        let draft = master
            .new_world(&WorldRequest {
                genre: "тёмное фэнтези".to_owned(),
                era: "средневековье".to_owned(),
                tone: "суровый".to_owned(),
                content_lang: Lang::Ru,
            })
            .expect("мир создан");
        assert_eq!(draft.npcs.len(), 3);
        assert_eq!(draft.quests.len(), 2);
        assert!(!draft.facts.is_empty());
        assert_eq!(draft.stats.len(), 6);
    }

    struct ScriptedClient {
        responses: Mutex<VecDeque<Result<String, AiError>>>,
        calls: AtomicUsize,
    }

    impl ScriptedClient {
        fn new(responses: Vec<Result<String, AiError>>) -> Arc<Self> {
            Arc::new(Self {
                responses: Mutex::new(responses.into()),
                calls: AtomicUsize::new(0),
            })
        }
    }

    impl ChatClient for ScriptedClient {
        fn complete(&self, _request: &ChatRequest) -> Result<String, AiError> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            self.responses
                .lock()
                .expect("очередь ответов")
                .pop_front()
                .unwrap_or_else(|| Err(AiError::InvalidResponse("нет ответа".to_owned())))
        }
    }

    fn master_with(client: Arc<ScriptedClient>) -> OpenAiMaster {
        OpenAiMaster::new(client, AiConfig::default())
    }

    fn context() -> TurnContext {
        TurnContext {
            location: "Таверна".to_owned(),
            action: "Осмотреть подвал".to_owned(),
            lang: Lang::Ru,
            ..TurnContext::default()
        }
    }

    #[test]
    fn valid_reply_becomes_patch_and_dice() {
        let client = ScriptedClient::new(vec![Ok(r#"{
            "narrative": "Вы находите ключ.",
            "state_patch": {"gold_delta": -1, "add_items": [{"name": "Ключ", "qty": 1, "weight": 0.1}]},
            "dice_requests": [{"reason": "Взлом", "ability": "dexterity", "dc": 13}],
            "suggested_actions": ["Выйти"]
        }"#
        .to_owned())]);
        let reply = master_with(Arc::clone(&client))
            .take_turn(&context())
            .expect("ответ есть");

        assert_eq!(reply.narrative, "Вы находите ключ.");
        let patch = reply.patch.expect("патч есть");
        assert_eq!(patch.gold_delta, Some(-1));
        assert_eq!(patch.add_items.len(), 1);
        assert_eq!(reply.dice_requests.len(), 1);
        assert_eq!(reply.dice_requests[0].ability, Ability::Dexterity);
        assert_eq!(reply.dice_requests[0].dc, 13);
        assert_eq!(client.calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn broken_json_is_retried_once() {
        let client = ScriptedClient::new(vec![
            Ok("не json".to_owned()),
            Ok("```json\n{\"narrative\":\"Со второго раза\"}\n```".to_owned()),
        ]);
        let reply = master_with(Arc::clone(&client))
            .take_turn(&context())
            .expect("ответ есть");
        assert_eq!(reply.narrative, "Со второго раза");
        assert_eq!(client.calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn text_fallback_keeps_playable_narrative() {
        let client = ScriptedClient::new(vec![
            Ok("не json".to_owned()),
            Ok("Мастер рассказывает историю прозой.".to_owned()),
        ]);
        let reply = master_with(Arc::clone(&client))
            .take_turn(&context())
            .expect("фолбэк работает");
        assert_eq!(reply.narrative, "Мастер рассказывает историю прозой.");
        assert!(reply.patch.is_none());
    }

    #[test]
    fn network_error_is_reported() {
        let client = ScriptedClient::new(vec![Err(AiError::Network("нет сети".to_owned()))]);
        let error = master_with(client)
            .take_turn(&context())
            .expect_err("сеть недоступна");
        assert!(matches!(error, AiError::Network(_)));
    }

    #[test]
    fn world_is_retried_and_parsed() {
        let client = ScriptedClient::new(vec![
            Ok("не json".to_owned()),
            Ok(r#"{"name":"Пепел Тарна","premise":"суровое фэнтези","location":"Тарн","npcs":[{"name":"Дорн","role":"трактирщик"}]}"#.to_owned()),
        ]);
        let draft = master_with(Arc::clone(&client))
            .new_world(&WorldRequest {
                genre: "тёмное фэнтези".to_owned(),
                ..WorldRequest::default()
            })
            .expect("мир создан");
        assert_eq!(draft.name, "Пепел Тарна");
        assert_eq!(draft.npcs[0].name, "Дорн");
        assert_eq!(client.calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn broken_world_twice_is_an_error() {
        let client = ScriptedClient::new(vec![
            Ok("не json".to_owned()),
            Ok("снова не json".to_owned()),
        ]);
        let error = master_with(client)
            .new_world(&WorldRequest {
                genre: "фэнтези".to_owned(),
                ..WorldRequest::default()
            })
            .expect_err("мир не создан");
        assert!(matches!(error, AiError::InvalidResponse(_)));
    }
}
