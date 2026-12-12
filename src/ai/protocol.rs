//! Протокол Мастера: DTO, извлечение JSON из ответа и ремонт обрезанных блоков.
//!
//! Модель отвечает JSON по схеме §2, но реальные ответы приходят в ```-блоках,
//! с прозой вокруг или обрезанными. Здесь всё это приводится к DTO, а движок
//! потом сам решает, что из этого применить.

use serde::Deserialize;

use crate::domain::patch::{
    CombatSetup, DiaryNoteSpec, EquipSpec, FactSpec, ItemSpec, NpcSpec, NpcUpdate, ObjectiveProgress,
    ObjectiveSpec, PowerSpec, QuestSpec, QuestUpdate, StatePatch,
};
use crate::domain::{ActionProposal, Attitude, DamageKind, DiaryKind, NpcStatus, QuestStatus};

use super::master::WorldDraft;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("в ответе нет JSON-объекта")]
    NoJson,
    #[error("JSON не разобран: {0}")]
    BadJson(String),
    #[error("пустой нарратив")]
    EmptyNarrative,
    #[error("пустой мир: нет названия")]
    EmptyWorld,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TurnReply {
    pub narrative: String,
    pub state_patch: Option<RawPatch>,
    pub diary_note: Option<RawDiaryNote>,
    pub dice_requests: Vec<RawDiceRequest>,
    pub suggested_actions: Vec<String>,
    pub start_combat: Option<CombatSetup>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawPatch {
    pub hp_delta: Option<i16>,
    pub gold_delta: Option<i64>,
    pub xp_delta: Option<u32>,
    pub time_advance_minutes: Option<u64>,
    pub location: Option<String>,
    pub add_items: Vec<ItemSpec>,
    pub remove_items: Vec<ItemSpec>,
    pub add_npcs: Vec<RawNpc>,
    pub npc_update: Vec<RawNpcUpdate>,
    pub quests_add: Vec<RawQuestAdd>,
    pub quests_update: Vec<RawQuestUpdate>,
    pub memory_add: Vec<FactSpec>,
    pub learn_power: Vec<RawPower>,
    pub start_combat: Option<CombatSetup>,
    pub combat_proposal: Option<ActionProposal>,
    pub add_equipment: Vec<EquipSpec>,
}

/// Новая сила героя из ответа Мастера.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawPower {
    pub name: String,
    pub damage_kind: Option<String>,
    pub description: String,
    #[serde(default)]
    pub mana_cost: u16,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawNpc {
    pub name: String,
    pub role: String,
    pub attitude: Option<String>,
    pub location: Option<String>,
}

/// Смена статуса NPC из ответа Мастера.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawNpcUpdate {
    pub name: String,
    pub status: Option<String>,
}

/// Внутренний тип для десериализации цели квеста: принимает строку или объект.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum RawObjectiveSpec {
    String(String),
    Object(ObjectiveSpec),
}

impl From<RawObjectiveSpec> for ObjectiveSpec {
    fn from(raw: RawObjectiveSpec) -> Self {
        match raw {
            RawObjectiveSpec::String(text) => ObjectiveSpec {
                text,
                target: 1,
            },
            RawObjectiveSpec::Object(obj) => obj,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawQuestAdd {
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_objectives")]
    pub objectives: Vec<ObjectiveSpec>,
}

fn deserialize_objectives<'de, D>(deserializer: D) -> Result<Vec<ObjectiveSpec>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: Vec<RawObjectiveSpec> = Vec::deserialize(deserializer)?;
    Ok(raw.into_iter().map(ObjectiveSpec::from).collect())
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawQuestUpdate {
    pub title: String,
    pub status: Option<String>,
    #[serde(alias = "objectives_update")]
    pub objectives: Vec<ObjectiveProgress>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawDiaryNote {
    pub kind: Option<String>,
    pub title: String,
    pub text: String,
    pub importance: Option<u8>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawDiceRequest {
    pub reason: String,
    pub ability: Option<String>,
    pub dc: Option<u8>,
    /// Требуется критический успех для этого действия.
    pub requires_crit: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawWorld {
    pub name: String,
    pub premise: String,
    pub location: String,
    pub hero_name: String,
    pub stats: Vec<u8>,
    pub max_hp: u16,
    pub ac: u8,
    pub gold: i64,
    pub items: Vec<ItemSpec>,
    pub npcs: Vec<RawNpc>,
    pub quests: Vec<RawQuestAdd>,
    pub facts: Vec<FactSpec>,
}

impl RawPatch {
    /// Приводит ответ модели к патчу движка; неизвестные операции отбрасываются.
    pub fn into_patch(self) -> StatePatch {
        StatePatch {
            hp_delta: self.hp_delta,
            gold_delta: self.gold_delta,
            xp_delta: self.xp_delta,
            time_advance_minutes: self.time_advance_minutes,
            location: self.location,
            add_items: self.add_items,
            remove_items: self.remove_items,
            add_npcs: self.add_npcs.into_iter().map(RawNpc::into_spec).collect(),
            npc_updates: self
                .npc_update
                .into_iter()
                .filter_map(|update| {
                    let name = update.name.trim().to_owned();
                    let status = update.status.as_deref().and_then(npc_status_from)?;
                    (!name.is_empty()).then_some(NpcUpdate { name, status })
                })
                .collect(),
            quests_add: self
                .quests_add
                .into_iter()
                .map(|quest| QuestSpec {
                    title: quest.title,
                    objectives: quest.objectives,
                })
                .collect(),
            quests_update: self
                .quests_update
                .into_iter()
                .filter_map(|update| {
                    let status = update.status.as_deref().and_then(quest_status_from);
                    if status.is_none() && update.objectives.is_empty() {
                        return None;
                    }
                    Some(QuestUpdate {
                        title: update.title,
                        status,
                        objectives: update.objectives,
                    })
                })
                .collect(),
            memory_add: self.memory_add,
            learn_power: self
                .learn_power
                .into_iter()
                .filter_map(|power| {
                    let name = power.name.trim().to_owned();
                    if name.is_empty() {
                        return None;
                    }
                    Some(PowerSpec {
                        name,
                        damage_kind: power.damage_kind.as_deref().and_then(damage_kind_from),
                        description: power.description,
                        mana_cost: power.mana_cost,
                    })
                })
                .collect(),
            diary_note: None,
            start_combat: self.start_combat,
            combat_proposal: self.combat_proposal,
            combat_auto: false,
            combat_force_end: false,
            add_equipment: self.add_equipment,
            ..StatePatch::default()
        }
    }
}

impl RawNpc {
    fn into_spec(self) -> NpcSpec {
        NpcSpec {
            name: self.name,
            role: self.role,
            attitude: self
                .attitude
                .as_deref()
                .map(attitude_from)
                .unwrap_or_default(),
            location: self.location,
        }
    }
}

impl RawDiaryNote {
    pub fn into_spec(self) -> DiaryNoteSpec {
        DiaryNoteSpec {
            kind: self
                .kind
                .as_deref()
                .map(diary_kind_from)
                .unwrap_or(DiaryKind::Сюжет),
            title: self.title,
            text: self.text,
            importance: self.importance.unwrap_or(3).clamp(1, 5),
        }
    }
}

impl RawWorld {
    pub fn into_draft(self) -> Result<WorldDraft, ProtocolError> {
        if self.name.trim().is_empty() {
            return Err(ProtocolError::EmptyWorld);
        }

        let mut stats = [12u8; 6];
        for (slot, value) in stats.iter_mut().zip(self.stats.iter()) {
            *slot = (*value).clamp(1, 20);
        }

        Ok(WorldDraft {
            name: self.name.trim().to_owned(),
            premise: self.premise.trim().to_owned(),
            location: if self.location.trim().is_empty() {
                "Перекрёсток".to_owned()
            } else {
                self.location.trim().to_owned()
            },
            hero_name: if self.hero_name.trim().is_empty() {
                "Странник".to_owned()
            } else {
                self.hero_name.trim().to_owned()
            },
            stats,
            max_hp: self.max_hp.max(1),
            ac: self.ac.max(1),
            gold: self.gold.max(0),
            items: self.items,
            npcs: self.npcs.into_iter().map(RawNpc::into_spec).collect(),
            quests: self
                .quests
                .into_iter()
                .map(|quest| QuestSpec {
                    title: quest.title,
                    objectives: quest.objectives,
                })
                .collect(),
            facts: self.facts,
        })
    }
}

pub fn npc_status_from(value: &str) -> Option<NpcStatus> {
    match value.trim().to_lowercase().as_str() {
        "жив" | "живой" | "alive" | "living" => Some(NpcStatus::Жив),
        "мёртв" | "мертв" | "убит" | "dead" | "killed" | "slain" => {
            Some(NpcStatus::Мёртв)
        }
        "пропал" | "исчез" | "missing" | "gone" | "vanished" => Some(NpcStatus::Пропал),
        _ => None,
    }
}

pub fn damage_kind_from(value: &str) -> Option<DamageKind> {
    match value.trim().to_lowercase().as_str() {
        "огонь" | "fire" | "flame" | "burn" => Some(DamageKind::Огонь),
        "холод" | "cold" | "ice" | "frost" => Some(DamageKind::Холод),
        "электричество" | "молния" | "lightning" | "electric" => {
            Some(DamageKind::Электричество)
        }
        "яд" | "poison" => Some(DamageKind::Яд),
        "свет" | "light" | "radiant" => Some(DamageKind::Свет),
        "тьма" | "dark" | "necrotic" => Some(DamageKind::Тьма),
        "дробящий" | "bludgeoning" => Some(DamageKind::Дробящий),
        "режущий" | "slashing" => Some(DamageKind::Режущий),
        "колющий" | "piercing" => Some(DamageKind::Колющий),
        _ => None,
    }
}

pub fn quest_status_from(value: &str) -> Option<QuestStatus> {
    match value.trim().to_lowercase().as_str() {
        "active" | "активен" | "в процессе" => Some(QuestStatus::Активен),
        "completed" | "complete" | "done" | "завершён" | "завершен" => {
            Some(QuestStatus::Завершён)
        }
        "failed" | "провален" => Some(QuestStatus::Провален),
        "abandoned" | "заброшен" => Some(QuestStatus::Заброшен),
        _ => None,
    }
}

pub fn attitude_from(value: &str) -> Attitude {
    match value.trim().to_lowercase().as_str() {
        "friendly" | "дружелюбен" | "дружелюбный" => Attitude::Friendly,
        "hostile" | "враждебен" | "враждебный" => Attitude::Hostile,
        _ => Attitude::Neutral,
    }
}

pub fn diary_kind_from(value: &str) -> DiaryKind {
    match value.trim().to_lowercase().as_str() {
        "бой" | "combat" => DiaryKind::Бой,
        "встреча" | "meeting" => DiaryKind::Встреча,
        "находка" | "find" => DiaryKind::Находка,
        "задание" | "quest" => DiaryKind::Задание,
        "путешествие" | "travel" => DiaryKind::Путешествие,
        "владение" | "holding" => DiaryKind::Владение,
        "война" | "war" => DiaryKind::Война,
        "заметка" | "note" => DiaryKind::Заметка,
        "системное" | "system" => DiaryKind::Системное,
        _ => DiaryKind::Сюжет,
    }
}

/// Достаёт JSON-объект из ответа: снимает ```-блоки, прозу и чинит обрыв.
pub fn extract_json(raw: &str) -> Option<String> {
    let start = raw.find('{')?;
    let body = &raw[start..];

    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    let mut end = None;

    for (index, ch) in body.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(index + ch.len_utf8());
                    break;
                }
            }
            _ => {}
        }
    }

    if let Some(end) = end {
        return Some(body[..end].to_owned());
    }

    // Обрыв: закрываем строку и все открытые объекты.
    let mut repaired = body.to_owned();
    if in_string {
        repaired.push('"');
    }
    for _ in 0..depth.max(0) {
        repaired.push('}');
    }
    Some(repaired)
}

pub fn parse_turn(raw: &str) -> Result<TurnReply, ProtocolError> {
    let json = extract_json(raw).ok_or(ProtocolError::NoJson)?;
    let reply: TurnReply =
        serde_json::from_str(&json).map_err(|error| ProtocolError::BadJson(error.to_string()))?;
    if reply.narrative.trim().is_empty() {
        return Err(ProtocolError::EmptyNarrative);
    }
    Ok(reply)
}

pub fn parse_world(raw: &str) -> Result<WorldDraft, ProtocolError> {
    let json = extract_json(raw).ok_or(ProtocolError::NoJson)?;
    let world: RawWorld =
        serde_json::from_str(&json).map_err(|error| ProtocolError::BadJson(error.to_string()))?;
    world.into_draft()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_fenced_and_prose_wrapped_json() {
        let fenced = "Вот ответ:\n```json\n{\"narrative\":\"Привет\"}\n```";
        assert_eq!(
            extract_json(fenced).as_deref(),
            Some("{\"narrative\":\"Привет\"}")
        );

        let prose = "Думаю... {\"narrative\":\"Текст\"} — и всё.";
        assert_eq!(
            extract_json(prose).as_deref(),
            Some("{\"narrative\":\"Текст\"}")
        );
    }

    #[test]
    fn repairs_truncated_json() {
        let raw = "```json\n{\"narrative\":\"Обрыв";
        let repaired = extract_json(raw).expect("JSON найден");
        let reply: TurnReply = serde_json::from_str(&repaired).expect("ремонт удался");
        assert_eq!(reply.narrative, "Обрыв");
    }

    #[test]
    fn missing_json_is_reported() {
        assert_eq!(
            parse_turn("просто текст").unwrap_err(),
            ProtocolError::NoJson
        );
    }

    #[test]
    fn empty_narrative_is_rejected() {
        assert_eq!(
            parse_turn("{\"narrative\":\"  \"}").unwrap_err(),
            ProtocolError::EmptyNarrative
        );
    }

    #[test]
    fn patch_accepts_english_statuses_and_attitudes() {
        let raw = r#"{
            "narrative": "Дорн кивает.",
            "state_patch": {
                "gold_delta": -2,
                "location": "Подвал",
                "add_npcs": [{"name": "Марта", "role": "трактирщица", "attitude": "friendly"}],
                "quests_add": [{"title": "Найти ключ", "objectives": [{"text": "Обыскать подвал", "target": 2}]}],
                "quests_update": [{"title": "Найти ключ", "status": "completed", "objectives_update": [{"text": "Обыскать подвал", "current": 2}]}],
                "memory_add": [{"key": "ключ найден", "statement": "Ключ найден в подвале", "importance": 4}]
            },
            "suggested_actions": ["Осмотреть сундук"]
        }"#;
        let reply = parse_turn(raw).expect("ответ разобран");
        let patch = reply.state_patch.expect("патч есть").into_patch();

        assert_eq!(patch.gold_delta, Some(-2));
        assert_eq!(patch.add_npcs[0].attitude, Attitude::Friendly);
        assert_eq!(patch.quests_add[0].objectives[0].target, 2);
        assert_eq!(patch.quests_update[0].status, Some(QuestStatus::Завершён));
        assert_eq!(patch.quests_update[0].objectives[0].current, 2);
        assert_eq!(patch.memory_add[0].importance, 4);
    }

    #[test]
    fn unknown_patch_fields_are_ignored() {
        let raw =
            r#"{"narrative":"Идём","state_patch":{"holdings_add":[{"name":"Тарн"}],"unknown":1}}"#;
        let patch = parse_turn(raw).expect("разобран").state_patch.unwrap();
        assert!(patch.into_patch().location.is_none());
    }

    #[test]
    fn diary_note_and_dice_requests_are_parsed() {
        let raw = r#"{
            "narrative": "Замок щёлкнул.",
            "diary_note": {"kind": "находка", "title": "Ключ", "text": "Ключ найден."},
            "dice_requests": [{"reason": "Взлом", "ability": "dexterity", "dc": 13}]
        }"#;
        let reply = parse_turn(raw).expect("разобран");
        let note = reply.diary_note.expect("запись есть").into_spec();
        assert_eq!(note.kind, DiaryKind::Находка);
        assert_eq!(reply.dice_requests[0].dc, Some(13));
    }

    #[test]
    fn npc_status_is_parsed_from_the_reply() {
        let raw = r#"{
            "narrative": "Маг падает на дорогу.",
            "state_patch": {"npc_update": [{"name": "Игнатиус", "status": "dead"}]}
        }"#;
        let patch = parse_turn(raw)
            .expect("разобран")
            .state_patch
            .expect("патч есть")
            .into_patch();
        assert_eq!(patch.npc_updates.len(), 1);
        assert_eq!(patch.npc_updates[0].name, "Игнатиус");
        assert_eq!(patch.npc_updates[0].status, NpcStatus::Мёртв);
    }

    #[test]
    fn learn_power_is_parsed_with_damage_kind() {
        let raw = r#"{
            "narrative": "Холод сгущается в ладони.",
            "state_patch": {"learn_power": [{"name": "Ледяная игла", "damage_kind": "cold", "description": "Ледяной снаряд"}]}
        }"#;
        let patch = parse_turn(raw)
            .expect("разобран")
            .state_patch
            .expect("патч есть")
            .into_patch();
        assert_eq!(patch.learn_power.len(), 1);
        assert_eq!(patch.learn_power[0].name, "Ледяная игла");
        assert_eq!(patch.learn_power[0].damage_kind, Some(DamageKind::Холод));
        assert_eq!(patch.learn_power[0].description, "Ледяной снаряд");
    }

    #[test]
    fn world_draft_is_clamped() {
        let raw = r#"{
            "name": "Пепел Тарна",
            "premise": "Суровое тёмное фэнтези",
            "location": "",
            "hero_name": "",
            "stats": [30, 0, 12],
            "max_hp": 0,
            "ac": 0,
            "gold": -5
        }"#;
        let world = parse_world(raw).expect("мир разобран");
        assert_eq!(world.name, "Пепел Тарна");
        assert_eq!(world.location, "Перекрёсток");
        assert_eq!(world.hero_name, "Странник");
        assert_eq!(world.stats, [20, 1, 12, 12, 12, 12]);
        assert_eq!(world.max_hp, 1);
        assert_eq!(world.ac, 1);
        assert_eq!(world.gold, 0);
    }

    #[test]
    fn world_without_name_is_rejected() {
        assert_eq!(
            parse_world("{\"premise\":\"x\"}").unwrap_err(),
            ProtocolError::EmptyWorld
        );
    }

    #[test]
    fn quest_objectives_accept_string_format() {
        // AI может вернуть цели как строки вместо объектов
        let raw = r#"{
            "narrative": "Принят квест.",
            "state_patch": {
                "quests_add": [{
                    "title": "Найти следы",
                    "objectives": ["Обыскать перевал", "Допросить путников"]
                }]
            }
        }"#;
        let reply = parse_turn(raw).expect("ответ разобран");
        let patch = reply.state_patch.expect("патч есть").into_patch();
        assert_eq!(patch.quests_add.len(), 1);
        assert_eq!(patch.quests_add[0].objectives.len(), 2);
        assert_eq!(patch.quests_add[0].objectives[0].text, "Обыскать перевал");
        assert_eq!(patch.quests_add[0].objectives[0].target, 1);
        assert_eq!(patch.quests_add[0].objectives[1].text, "Допросить путников");
        assert_eq!(patch.quests_add[0].objectives[1].target, 1);
    }

    #[test]
    fn quest_objectives_accept_mixed_format() {
        // Смешанный формат: строки и объекты
        let raw = r#"{
            "narrative": "Принят квест.",
            "state_patch": {
                "quests_add": [{
                    "title": "Смешанный",
                    "objectives": ["Простая цель", {"text": "Сложная цель", "target": 3}]
                }]
            }
        }"#;
        let reply = parse_turn(raw).expect("ответ разобран");
        let patch = reply.state_patch.expect("патч есть").into_patch();
        assert_eq!(patch.quests_add[0].objectives.len(), 2);
        assert_eq!(patch.quests_add[0].objectives[0].text, "Простая цель");
        assert_eq!(patch.quests_add[0].objectives[0].target, 1);
        assert_eq!(patch.quests_add[0].objectives[1].text, "Сложная цель");
        assert_eq!(patch.quests_add[0].objectives[1].target, 3);
    }
}
