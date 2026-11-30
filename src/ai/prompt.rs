//! Промпты Мастера: роль, схема JSON, правила и контекст хода (§14).

use crate::i18n::Lang;

use super::master::{CheckOutcome, TurnContext, WorldRequest};

const SYSTEM_TEMPLATE: &str = r#"Ты — Мастер настольной ролевой игры. Отвечай только на __LANG__ языке.
Ты не бросаешь кубы и не считаешь числа: движок сам выполняет проверки, урон и экономику.
Опирайся только на переданные факты и не придумывай события, которых нет в контексте.
Нарратив — 2–5 предложений, без разметки ссылок и uuid.
NPC называются каноническими именами из кодекса; новые заводятся через add_npcs.

Ответ — ровно один JSON-объект по схеме:
{
  "narrative": "текст для игрока",
  "state_patch": {
    "hp_delta": 0,
    "gold_delta": 0,
    "xp_delta": 0,
    "time_advance_minutes": 0,
    "location": "необязательно",
    "add_items": [{"name": "Ключ", "qty": 1, "weight": 0.1}],
    "remove_items": [{"name": "Хлеб", "qty": 1}],
    "add_npcs": [{"name": "Марта", "role": "трактирщица", "attitude": "friendly"}],
    "quests_add": [{"title": "Найти ключ", "objectives": [{"text": "Обыскать подвал", "target": 1}]}],
    "quests_update": [{"title": "Найти ключ", "status": "completed", "objectives_update": [{"text": "Обыскать подвал", "current": 1}]}],
    "memory_add": [{"key": "ключ найден", "statement": "Ключ найден в подвале", "importance": 4}]
  },
  "diary_note": {"kind": "Находка", "title": "Ключ", "text": "Ключ найден."},
  "dice_requests": [{"reason": "Взлом замка", "ability": "dexterity", "dc": 13}],
  "start_combat": null,
  "suggested_actions": ["Осмотреть сундук"]
}

Правила:
- запись дневника — одна короткая на ход;
- событие, меняющее мир надолго, требует memory_add с машинным key;
- проверку проси через dice_requests, а не описывай её результат;
- и успех, и провал проверки обязаны иметь последствие в мире: отношение NPC, урон, награда, время или ресурсы;
- пустые поля можно опускать;
- никакого текста вне JSON."#;

const WORLD_TEMPLATE: &str = r#"Ты создаёшь НОВЫЙ МИР для кампании. Это не ход игры.
Не описывай действия игрока и НЕ возвращай поля narrative или state_patch.
Жанр: __GENRE__
Эпоха: __ERA__
Тон: __TONE__
Язык контента: __LANG__

Ответ — ровно один JSON-объект строго с этими полями (никаких других):
{
  "name": "название мира",
  "premise": "одна фраза о мире",
  "location": "стартовая локация",
  "hero_name": "имя героя",
  "stats": [14, 12, 13, 10, 15, 8],
  "max_hp": 45,
  "ac": 15,
  "gold": 12,
  "items": [{"name": "Дорожный плащ", "qty": 1, "weight": 1.0}],
  "npcs": [{"name": "Дорн", "role": "трактирщик", "attitude": "neutral"}],
  "quests": [{"title": "Найти ключ", "objectives": [{"text": "Обыскать таверну", "target": 3}]}],
  "facts": [{"key": "начало", "statement": "Кампания началась", "importance": 3}]
}
Все числа должны быть правдоподобными для D&D 5e: характеристики 1–20, HP больше нуля.
Проверь перед ответом: в объекте есть name, premise, location, hero_name, stats, max_hp, ac, gold, items, npcs, quests, facts."#;

const TURN_TEMPLATE: &str = r#"Ты ведёшь ход игры. Ответ — схема хода (narrative, state_patch, ...), а не схема мира.
Локация: __LOCATION__
Действие игрока: __ACTION__

Контекст кампании:
__CONTEXT__

Опиши последствия действия. Если нужна проверка — добавь dice_requests.
Если среди последних ходов есть результат проверки — обязательно отыграй его последствия.
Если событие меняет мир надолго — добавь memory_add. Ответ — только JSON."#;

const FAILURE_TEMPLATE: &str = r#"Ты описываешь ПОСЛЕДСТВИЯ ПРОВАЛА действия игрока. Ответ — схема хода (narrative, state_patch, ...), а не схема мира.
Локация: __LOCATION__
Проваленные проверки: __ACTION__

Контекст кампании:
__CONTEXT__

Опиши, что пошло не так и как отреагировал мир: ухудшение отношения NPC, урон, потеря времени или ресурсов, новая опасность.
Верни state_patch с конкретными последствиями (hp_delta, gold_delta, time_advance_minutes, memory_add).
Новых проверок (dice_requests) не запрашивай. Ответ — только JSON."#;

const SUCCESS_TEMPLATE: &str = r#"Ты описываешь ПОСЛЕДСТВИЯ УСПЕХА действия игрока. Ответ — схема хода (narrative, state_patch, ...), а не схема мира.
Локация: __LOCATION__
Успешные проверки: __ACTION__

Контекст кампании:
__CONTEXT__

Опиши, что получилось и как изменился мир: найденное, улучшение отношения NPC, продвижение квеста, награда, новая зацепка.
Верни state_patch с конкретными последствиями (gold_delta, xp_delta, add_items, quests_update, memory_add, add_npcs).
Новых проверок (dice_requests) не запрашивай. Ответ — только JSON."#;

pub fn system_prompt(content_lang: Lang) -> String {
    SYSTEM_TEMPLATE.replace("__LANG__", language_name(content_lang))
}

pub fn world_prompt(request: &WorldRequest) -> String {
    WORLD_TEMPLATE
        .replace("__GENRE__", request.genre.trim())
        .replace("__ERA__", request.era.trim())
        .replace("__TONE__", request.tone.trim())
        .replace("__LANG__", language_name(request.content_lang))
}

pub fn turn_prompt(context: &TurnContext, budget: usize) -> String {
    let memory = if context.context.trim().is_empty() {
        context.facts.join("\n")
    } else {
        context.context.clone()
    };

    let template = match context.outcome {
        Some(CheckOutcome::Failure) => FAILURE_TEMPLATE,
        Some(CheckOutcome::Success) => SUCCESS_TEMPLATE,
        None => TURN_TEMPLATE,
    };
    template
        .replace("__LOCATION__", context.location.trim())
        .replace("__ACTION__", context.action.trim())
        .replace("__CONTEXT__", &truncate(&memory, budget))
}

/// Текст повторного запроса: один шанс исправить формат.
pub fn strict_json_suffix() -> &'static str {
    "Предыдущий ответ не был JSON. Ответь строго одним JSON-объектом по схеме, без пояснений и без ```."
}

fn language_name(lang: Lang) -> &'static str {
    match lang {
        Lang::Ru => "русском",
        Lang::En => "английском",
    }
}

fn truncate(text: &str, budget: usize) -> String {
    if text.chars().count() <= budget {
        return text.to_owned();
    }
    text.chars().take(budget).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_prompt_contains_schema_and_language() {
        let ru = system_prompt(Lang::Ru);
        let en = system_prompt(Lang::En);
        assert!(ru.contains("JSON"));
        assert!(ru.contains("state_patch"));
        assert!(ru.contains("русском"));
        assert!(en.contains("английском"));
        assert_ne!(ru, en);
    }

    #[test]
    fn world_prompt_carries_the_request() {
        let prompt = world_prompt(&WorldRequest {
            genre: "тёмное фэнтези".to_owned(),
            era: "средневековье".to_owned(),
            tone: "суровый".to_owned(),
            content_lang: Lang::Ru,
        });
        assert!(prompt.contains("тёмное фэнтези"));
        assert!(prompt.contains("суровый"));
        assert!(prompt.contains("русском"));
        assert!(!prompt.contains("__GENRE__"));
    }

    #[test]
    fn turn_prompt_uses_context_and_truncates() {
        let context = TurnContext {
            location: "Подвал".to_owned(),
            action: "Взломать замок".to_owned(),
            context: "а".repeat(500),
            lang: Lang::Ru,
            ..TurnContext::default()
        };
        let prompt = turn_prompt(&context, 100);
        assert!(prompt.contains("Подвал"));
        assert!(prompt.contains("Взломать замок"));
        assert!(!prompt.contains(&"а".repeat(101)));
    }

    #[test]
    fn turn_prompt_falls_back_to_facts() {
        let context = TurnContext {
            location: "Дорога".to_owned(),
            action: "Идти".to_owned(),
            facts: vec!["факт один".to_owned()],
            ..TurnContext::default()
        };
        assert!(turn_prompt(&context, 1000).contains("факт один"));
    }

    #[test]
    fn failure_prompt_forbids_new_checks() {
        let context = TurnContext {
            location: "Подвал".to_owned(),
            action: "Взлом замка · d20=3 -1 = 2 vs DC 15".to_owned(),
            outcome: Some(CheckOutcome::Failure),
            ..TurnContext::default()
        };
        let prompt = turn_prompt(&context, 1000);
        assert!(prompt.contains("ПОСЛЕДСТВИЯ ПРОВАЛА"));
        assert!(prompt.contains("Взлом замка"));
        assert!(prompt.contains("не запрашивай"));
        assert!(!prompt.contains("Действие игрока"));
    }

    #[test]
    fn success_prompt_demands_a_reward_and_no_new_checks() {
        let context = TurnContext {
            location: "Подвал".to_owned(),
            action: "Взлом замка · d20=18 +2 = 20 vs DC 15".to_owned(),
            outcome: Some(CheckOutcome::Success),
            ..TurnContext::default()
        };
        let prompt = turn_prompt(&context, 1000);
        assert!(prompt.contains("ПОСЛЕДСТВИЯ УСПЕХА"));
        assert!(prompt.contains("Взлом замка"));
        assert!(prompt.contains("gold_delta"));
        assert!(prompt.contains("не запрашивай"));
        assert!(!prompt.contains("Действие игрока"));
    }
}
