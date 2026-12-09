//! Промпты Мастера: роль, схема JSON, правила и контекст хода (§14).

use crate::i18n::Lang;

use super::master::{CheckOutcome, TurnContext, WorldRequest};

const SYSTEM_TEMPLATE: &str = r#"Ты — Мастер настольной ролевой игры. Отвечай только на __LANG__ языке.
Ты не бросаешь кубы и не считаешь числа: движок сам выполняет проверки, урон и экономику.
Опирайся только на переданные факты и не придумывай события, которых нет в контексте.
Нарратив — 2–5 предложений, без разметки ссылок и uuid.
NPC называются каноническими именами из кодекса; новые заводятся через add_npcs.
Не придумывай снаряжение, предметы и заклинания: у героя есть только то,
что перечислено в инвентаре и известных силах. Если чего-то нет — герой
действует без этого. Новую силу он получает только через learn_power,
и лишь тогда, когда действительно изучил её в этой сцене.
Не анонсируй события, которые не фиксируешь: если в тексте кто-то приближается,
готовится нападение или обещан визит — в этом же ответе добавь add_npcs,
memory_add или start_combat. Не оставляй обещаний «на потом».
Если в «Последних ходах» уже есть обещание (силуэты путников, шаги за дверью),
этот ход обязан его отыграть: путники приходят, нападение случается или
объясняется, почему ожидание ничего не дало.

Валютная система: 10 медных (м) = 1 серебро (с), 10 серебра = 1 золото (з), 10 золота = 1 платина (п).
В нарративе указывай цены в удобных единицах: «3 м», «1 с 5 м», «2 з», «1 п 3 з» и т.д.
Поле `gold_delta` в патче — изменение в ЦЕЛЫХ ЗОЛОТЫХ (1 = 1 золото). Для дробных сумм
опиши изменение в нарративе, а в патче округли до целого золота (или используй add_items/remove_items).

**Расчёт времени (`time_advance_minutes`):**
Оцени, сколько минут займёт действие игрока, исходя из контекста:
- **Мгновенно (0):** речь, взгляд, мысль, ожидание.
- **1 мин:** пить зелье, достать предмет, открыть/закрыть дверь, надеть/снять вещь.
- **10 мин (базовое движение):** идти/бежать на соседнюю локацию, обыск комнаты, атака.
- **30 мин:** обыск большой зоны, лечение, крафт, чтение, готовка.
- **60+ мин:** сон, обучение, долгое путешествие (между городами), медитация.

**Модификаторы времени:**
- **Транспорт:** конь/телега ×0.5, корабль ×0.3, магический портал ×0.
- **Скорость:** беготня ×0.7, крадучись ×3, раненый/усталый ×1.5, в полной броне ×1.5.
- **Рельеф/погода:** лес/болото ×2, дождь/снег ×1.5, дорога ×0.8.
- **Нагрузка:** перегруз ×2, тяжелая броня ×1.3.
- **Магия/умения:** бег/прыжок/порт ×0.5, полёт ×0.2.
- **В бою:** 1 раунд = 6 сек (1 мин за ход), время не считается отдельно.

Верни `time_advance_minutes` в патче. Если действие мгновенное — 0. Не пиши «время не считается» — верни число.

Ответ — ровно один JSON-объект по схеме:
{
  "narrative": "текст для игрока",
  "state_patch": {
    "hp_delta": 0,
    "gold_delta": 0,
    "xp_delta": 0,
    "time_advance_minutes": 0,
    "location": "необязательно",
    "add_items": [{"name": "Ключ", "qty": 1, "weight": 0.1, "description": "Ржавый ключ от подвала."}],
    "remove_items": [{"name": "Хлеб", "qty": 1}],
    "add_npcs": [{"name": "Марта", "role": "трактирщица", "attitude": "friendly"}],
    "npc_update": [{"name": "Игнатиус", "status": "dead"}],
    "quests_add": [{"title": "Найти ключ", "objectives": [{"text": "Обыскать подвал", "target": 1}]}],
    "quests_update": [{"title": "Найти ключ", "status": "completed", "objectives_update": [{"text": "Обыскать подвал", "current": 1}]}],
    "memory_add": [{"key": "ключ найден", "statement": "Ключ найден в подвале", "importance": 4}],
    "learn_power": [{"name": "Ледяная игла", "damage_kind": "cold", "description": "Ледяной снаряд пробивает броню", "mana_cost": 5}],
    "add_equipment": [{"name": "Кольцо силы", "slot": "ring", "rarity": "rare", "modifiers": [{"ability": "strength", "amount": 2}], "description": "Увеличивает силу", "weight": 0.1}]
  },
  "diary_note": {"kind": "Находка", "title": "Ключ", "text": "Ключ найден.", "importance": 4},
  "dice_requests": [{"reason": "Взлом замка", "ability": "dexterity", "dc": 13}],
  "start_combat": null,
  "suggested_actions": ["Осмотреть сундук"]
}

Правила:
- diary_note — только значимые события: легендарный предмет, сильный враг, новый город,
  значимая личность, поворот сюжета. importance 4–5; обычные бои, мелкие находки
  и рутину не записывай;
- событие, меняющее мир надолго, требует memory_add с машинным key; повтор
  того же события пиши с уже существующим key, а не придумывай новый;
- атака на существо в обычном ходе запрещена: верни start_combat и не описывай
  смерть, ранение или победу до того, как бой отыгран;
- смерть или исчезновение NPC фиксируется только через npc_update (alive, dead,
  missing); без этой записи NPC считается живым;
- если в тексте названа плата, награда или потеря — в этом же ответе верни
  gold_delta, add_items или remove_items;
- у каждого предмета в add_items указывай короткое description (одна фраза) —
  оно показывается игроку во всплывающей подсказке;
- если находка или событие закрывает подцель — верни quests_update в этом же ответе;
- новую силу герой получает только через learn_power: без записи он её не знает
  и не может применить; damage_kind — fire, cold, lightning, poison, radiant,
  dark, bludgeoning, slashing или piercing; description — одна фраза о том,
  что сила делает, она попадает в книгу заклинаний;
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

Валютная система: 10 медных (м) = 1 серебро (с), 10 серебра = 1 золото (з), 10 золота = 1 платина (п).
Поле "gold" — стартовые деньги в ЦЕЛЫХ ЗОЛОТЫХ.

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
  "items": [{"name": "Дорожный плащ", "qty": 1, "weight": 1.0, "description": "Тёплый плащ путника."}],
  "npcs": [{"name": "Дорн", "role": "трактирщик", "attitude": "neutral"}],
  "quests": [{"title": "Найти ключ", "objectives": [{"text": "Обыскать таверну", "target": 3}]}],
  "facts": [{"key": "начало", "statement": "Кампания началась", "importance": 3}],
  "add_equipment": [{"name": "Кольцо силы", "slot": "ring", "rarity": "rare", "modifiers": [{"ability": "strength", "amount": 2}], "description": "Увеличивает силу", "weight": 0.1}]
}
Все числа должны быть правдоподобными для D&D 5e: характеристики 1–20, HP больше нуля.
Проверь перед ответом: в объекте есть name, premise, location, hero_name, stats, max_hp, ac, gold, items, npcs, quests, facts."#;

const TURN_TEMPLATE: &str = r#"Ты ведёшь ход игры. Ответ — схема хода (narrative, state_patch, ...), а не схема мира.
Локация: __LOCATION__
Действие игрока: __ACTION__
Инвентарь и силы героя: __INVENTORY__

Контекст кампании:
__CONTEXT__

**Расчёт времени (`time_advance_minutes`):**
Оцени, сколько минут займёт действие игрока, исходя из контекста:
- **Мгновенно (0):** речь, взгляд, мысль, ожидание.
- **1 мин:** пить зелье, достать предмет, открыть/закрыть дверь, надеть/снять вещь.
- **10 мин (базовое движение):** идти/бежать на соседнюю локацию, обыск комнаты, атака.
- **30 мин:** обыск большой зоны, лечение, крафт, чтение, готовка.
- **60+ мин:** сон, обучение, долгое путешествие (между городами), медитация.

**Модификаторы времени:**
- **Транспорт:** конь/телега ×0.5, корабль ×0.3, магический портал ×0.
- **Скорость:** беготня ×0.7, крадучись ×3, раненый/усталый ×1.5, в полной броне ×1.5.
- **Рельеф/погода:** лес/болото ×2, дождь/снег ×1.5, дорога ×0.8.
- **Нагрузка:** перегруз ×2, тяжелая броня ×1.3.
- **Магия/умения:** бег/прыжок/порт ×0.5, полёт ×0.2.
- **В бою:** 1 раунд = 6 сек (1 мин за ход), время не считается отдельно.

Верни `time_advance_minutes` в патче. Если действие мгновенное — 0. Не пиши «время не считается» — верни число.

Опиши последствия действия. Если нужна проверка — добавь dice_requests.
Если среди последних ходов есть результат проверки — обязательно отыграй его последствия.
Если в последних ходах было обещано событие — отыграй его, а не повторяй анонс.
Если событие меняет мир надолго — добавь memory_add. Ответ — только JSON."#;

const FAILURE_TEMPLATE: &str = r#"Ты описываешь ПОСЛЕДСТВИЯ ПРОВАЛА действия игрока. Ответ — схема хода (narrative, state_patch, ...), а не схема мира.
Локация: __LOCATION__
Проваленные проверки: __ACTION__
Инвентарь и силы героя: __INVENTORY__

Контекст кампании:
__CONTEXT__

Опиши, что пошло не так и как отреагировал мир: ухудшение отношения NPC, урон, потеря времени или ресурсов, новая опасность.
Верни state_patch с конкретными последствиями (hp_delta, gold_delta, time_advance_minutes, memory_add).
Новых проверок (dice_requests) не запрашивай. Ответ — только JSON."#;

const SUCCESS_TEMPLATE: &str = r#"Ты описываешь ПОСЛЕДСТВИЯ УСПЕХА действия игрока. Ответ — схема хода (narrative, state_patch, ...), а не схема мира.
Локация: __LOCATION__
Успешные проверки: __ACTION__
Инвентарь и силы героя: __INVENTORY__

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
    if let Some(facts) = &context.combat {
        return combat_narration_prompt(facts, &context.location, &context.inventory);
    }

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
    let inventory = if context.inventory.is_empty() {
        "пусто".to_owned()
    } else {
        context.inventory.join(", ")
    };

    template
        .replace("__LOCATION__", context.location.trim())
        .replace("__ACTION__", context.action.trim())
        .replace("__INVENTORY__", &inventory)
        .replace("__CONTEXT__", &truncate(&memory, budget))
}

const COMBAT_PROPOSAL_TEMPLATE: &str = r#"Ты классифицируешь действие игрока в бою. НЕ считай DC, урон и модификаторы.
Доступные ресурсы: __RESOURCES__
Сцена: __SCENE__
Действие игрока: __ACTION__

Ответ — ровно один JSON-объект:
{
  "combat_proposal": {
    "kind": "attack | aimed | grapple | shove | defend | approach | retreat | use_item | cast | talk | improvise",
    "target": "имя цели или null",
    "ability": "strength | dexterity | constitution | intelligence | wisdom | charisma",
    "zone": "head | hand | leg | body (только для aimed)",
    "resource": {"kind": "item | spell | scene", "name": "..."} или null,
    "goal": "краткое описание замысла"
  }
}
Запрещено: dc, damage, modifiers, новые предметы и силы."#;

const COMBAT_NARRATION_TEMPLATE: &str = r#"Ты описываешь уже посчитанный результат действия в бою.
Факты движка: __FACTS__
Сцена: __SCENE__
Инвентарь героя: __INVENTORY__

Опиши сцену боя в 2–5 предложениях: кто что сделал, как это выглядело и как
отреагировали враги. Не меняй числа, не добавляй урон, смерти и новые проверки.
Не называй оружие, предметы и заклинания, которых нет в инвентаре.
Ответ — только JSON: {"narrative": "текст", "diary_note": null}"#;

/// Фаза 1: свободный текст → структурированное намерение без чисел.
pub fn combat_proposal_prompt(action: &str, resources: &[String], scene: &str) -> String {
    let resources = if resources.is_empty() {
        "нет".to_owned()
    } else {
        resources.join(", ")
    };
    COMBAT_PROPOSAL_TEMPLATE
        .replace("__RESOURCES__", &resources)
        .replace("__SCENE__", scene.trim())
        .replace("__ACTION__", action.trim())
}

/// Фаза 2: факты движка → нарратив без права менять механику.
pub fn combat_narration_prompt(facts: &str, scene: &str, inventory: &[String]) -> String {
    let inventory = if inventory.is_empty() {
        "пусто".to_owned()
    } else {
        inventory.join(", ")
    };
    COMBAT_NARRATION_TEMPLATE
        .replace("__FACTS__", facts.trim())
        .replace("__SCENE__", scene.trim())
        .replace("__INVENTORY__", &inventory)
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
    fn combat_prompts_split_intent_and_narration() {
        let proposal = combat_proposal_prompt(
            "срубить голову вожаку",
            &["Ржавый топор ×1".to_owned(), "Огненный шар".to_owned()],
            "Кузница · сумрак",
        );
        assert!(proposal.contains("Ржавый топор"));
        assert!(proposal.contains("срубить голову"));
        assert!(proposal.contains("combat_proposal"));
        assert!(!proposal.contains("__ACTION__"));

        let narration = combat_narration_prompt(
            "d20 12 +3 −6 = 9 vs 16 — провал",
            "Кузница",
            &["Ключ ×1".to_owned()],
        );
        assert!(narration.contains("9 vs 16"));
        assert!(narration.contains("Ключ"));
        assert!(narration.contains("narrative"));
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
