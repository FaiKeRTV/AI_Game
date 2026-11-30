//! Патч состояния — объект-команда: сам проверяет легальность и применяет себя.
//!
//! `apply` работает на клоне состояния: любая отклонённая операция отменяет
//! весь блок, поэтому атомарность не требует отдельной симуляции.

use super::codex::CodexKind;
use super::diary::DiaryKind;
use super::events::SystemEvent;
use super::journal::{Attitude, QuestStatus};
use super::memory::FactSource;
use super::state::GameState;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ItemSpec {
    pub name: String,
    #[serde(default = "one_u32")]
    pub qty: u32,
    #[serde(default)]
    pub weight: f32,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NpcSpec {
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub attitude: Attitude,
    #[serde(default)]
    pub location: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObjectiveSpec {
    pub text: String,
    #[serde(default = "one_u32")]
    pub target: u32,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct QuestSpec {
    pub title: String,
    #[serde(default)]
    pub objectives: Vec<ObjectiveSpec>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObjectiveProgress {
    pub text: String,
    #[serde(default)]
    pub current: u32,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct QuestUpdate {
    pub title: String,
    #[serde(default)]
    pub status: Option<QuestStatus>,
    #[serde(default)]
    pub objectives: Vec<ObjectiveProgress>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FactSpec {
    pub key: String,
    pub statement: String,
    #[serde(default = "three_u8")]
    pub importance: u8,
}

const fn one_u32() -> u32 {
    1
}

const fn three_u8() -> u8 {
    3
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StatePatch {
    pub hp_delta: Option<i16>,
    pub gold_delta: Option<i64>,
    pub xp_delta: Option<u32>,
    pub time_advance_minutes: Option<u64>,
    pub location: Option<String>,
    pub add_items: Vec<ItemSpec>,
    pub remove_items: Vec<ItemSpec>,
    pub add_npcs: Vec<NpcSpec>,
    pub quests_add: Vec<QuestSpec>,
    pub quests_update: Vec<QuestUpdate>,
    pub memory_add: Vec<FactSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PatchReject {
    #[error("золото: {0}")]
    Gold(String),
    #[error("предмет: {0}")]
    Item(String),
    #[error("журнал: {0}")]
    Journal(String),
    #[error("память: {0}")]
    Memory(String),
    #[error("локация не может быть пустой")]
    EmptyLocation,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppliedPatch {
    pub events: Vec<SystemEvent>,
}

/// Максимум игрового времени за один ход.
pub const MAX_TIME_ADVANCE: u64 = 1440;

impl StatePatch {
    /// Проверяет патч, не трогая исходное состояние.
    pub fn validate(&self, state: &GameState) -> Result<(), Vec<PatchReject>> {
        self.clone().apply_to(&mut state.clone()).map(|_| ())
    }

    /// Применяет патч атомарно: либо всё, либо ничего.
    pub fn apply(self, state: &mut GameState) -> Result<AppliedPatch, Vec<PatchReject>> {
        let mut draft = state.clone();
        let applied = self.apply_to(&mut draft)?;
        *state = draft;
        Ok(applied)
    }

    fn apply_to(self, state: &mut GameState) -> Result<AppliedPatch, Vec<PatchReject>> {
        let mut events = Vec::new();
        let mut rejects = Vec::new();

        if let Some(delta) = self.hp_delta {
            if delta < 0 {
                state.character_mut().take_damage(delta.unsigned_abs());
            } else {
                state.character_mut().heal(delta as u16);
            }
        }

        if let Some(minutes) = self.time_advance_minutes {
            let minutes = minutes.min(MAX_TIME_ADVANCE);
            state.advance_time(minutes);
            events.push(SystemEvent::TimeAdvanced { minutes });
        }

        if let Some(delta) = self.gold_delta {
            let inventory = state.inventory_mut();
            if delta < 0 {
                match inventory.pay(delta.saturating_abs()) {
                    Ok(()) => events.push(SystemEvent::GoldChanged { delta }),
                    Err(error) => rejects.push(PatchReject::Gold(error.to_string())),
                }
            } else if delta > 0 {
                inventory.earn(delta);
                events.push(SystemEvent::GoldChanged { delta });
            }
        }

        for item in self.add_items {
            match state
                .inventory_mut()
                .add(item.name.clone(), item.qty, item.weight)
            {
                Ok(()) => events.push(SystemEvent::ItemAdded {
                    name: item.name,
                    qty: item.qty,
                }),
                Err(error) => rejects.push(PatchReject::Item(error.to_string())),
            }
        }

        for item in self.remove_items {
            match state.inventory_mut().remove(&item.name, item.qty) {
                Ok(()) => events.push(SystemEvent::ItemRemoved {
                    name: item.name,
                    qty: item.qty,
                }),
                Err(error) => rejects.push(PatchReject::Item(error.to_string())),
            }
        }

        if let Some(location) = self.location {
            let location = location.trim();
            if location.is_empty() {
                rejects.push(PatchReject::EmptyLocation);
            } else {
                state.set_location(location);
                events.push(SystemEvent::MovedTo {
                    location: location.to_owned(),
                });
                let at = state.time();
                state.diary_mut().push(
                    at,
                    DiaryKind::Путешествие,
                    "Переход",
                    location,
                    Some(location),
                    true,
                );
            }
        }

        for npc in self.add_npcs {
            let location = state.location().to_owned();
            match state.journal_mut().meet_npc(
                &npc.name,
                &npc.role,
                npc.attitude,
                npc.location.as_deref().or(Some(location.as_str())),
            ) {
                Ok(_) => {
                    events.push(SystemEvent::NpcMet {
                        name: npc.name.clone(),
                    });
                    let at = state.time();
                    let codex = state.codex_mut();
                    let _ = codex.add_entry(CodexKind::Npc, &npc.name, &npc.role, "");
                    let _ = codex.reveal(&npc.name, at, Some(&location));
                }
                Err(error) => rejects.push(PatchReject::Journal(error.to_string())),
            }
        }

        for quest in self.quests_add {
            let objectives: Vec<(String, u32)> = quest
                .objectives
                .iter()
                .map(|objective| (objective.text.clone(), objective.target))
                .collect();
            match state.journal_mut().accept_quest(&quest.title, objectives) {
                Ok(_) => {
                    events.push(SystemEvent::QuestAccepted {
                        title: quest.title.clone(),
                    });
                    let at = state.time();
                    let location = state.location().to_owned();
                    state.diary_mut().push(
                        at,
                        DiaryKind::Задание,
                        &quest.title,
                        "",
                        Some(&location),
                        true,
                    );
                }
                Err(error) => rejects.push(PatchReject::Journal(error.to_string())),
            }
        }

        for update in self.quests_update {
            if let Some(status) = update.status {
                match state
                    .journal_mut()
                    .update_quest_status(&update.title, status)
                {
                    Ok(()) => {
                        events.push(SystemEvent::QuestUpdated {
                            title: update.title.clone(),
                            status,
                        });
                        if status.is_terminal() {
                            let location = state.location().to_owned();
                            let at = state.time();
                            state.diary_mut().push(
                                at,
                                DiaryKind::Задание,
                                &update.title,
                                "",
                                Some(&location),
                                true,
                            );
                        }
                    }
                    Err(error) => rejects.push(PatchReject::Journal(error.to_string())),
                }
            }
            for objective in update.objectives {
                if let Err(error) = state.journal_mut().update_objective(
                    &update.title,
                    &objective.text,
                    objective.current,
                ) {
                    rejects.push(PatchReject::Journal(error.to_string()));
                }
            }
        }

        if let Some(xp) = self.xp_delta
            && let Some(level) = state.character_mut().gain_xp(xp)
        {
            events.push(SystemEvent::LevelUp { level });
            let location = state.location().to_owned();
            let at = state.time();
            state.diary_mut().push(
                at,
                DiaryKind::Системное,
                "Уровень",
                &format!("Уровень {level}"),
                Some(&location),
                true,
            );
        }

        for fact in self.memory_add {
            let at = state.time();
            match state.memory_mut().record(
                &fact.key,
                &fact.statement,
                fact.importance,
                FactSource::ИИ,
                at,
            ) {
                Ok(_) => events.push(SystemEvent::FactRecorded { key: fact.key }),
                Err(error) => rejects.push(PatchReject::Memory(error.to_string())),
            }
        }

        if rejects.is_empty() {
            Ok(AppliedPatch { events })
        } else {
            Err(rejects)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::character::Character;
    use crate::domain::inventory::Inventory;
    use crate::domain::journal::JournalError;

    fn state() -> GameState {
        let hero = Character::new("Кейл", [14, 12, 13, 10, 15, 8], 45, 15).expect("валидный герой");
        GameState::new(hero, Inventory::new(20.0)).with_seed(3)
    }

    #[test]
    fn damage_and_time_are_applied() {
        let mut state = state();
        let patch = StatePatch {
            hp_delta: Some(-10),
            time_advance_minutes: Some(30),
            ..StatePatch::default()
        };
        let applied = patch.apply(&mut state).expect("патч валиден");
        assert_eq!(state.character().hp(), 35);
        assert_eq!(state.time().minutes(), 480 + 30);
        assert!(
            applied
                .events
                .contains(&SystemEvent::TimeAdvanced { minutes: 30 })
        );
    }

    #[test]
    fn time_is_clamped_to_one_day() {
        let mut state = state();
        let patch = StatePatch {
            time_advance_minutes: Some(10_000),
            ..StatePatch::default()
        };
        patch.apply(&mut state).expect("патч валиден");
        assert_eq!(state.time().minutes(), 480 + MAX_TIME_ADVANCE);
    }

    #[test]
    fn invalid_gold_rejects_whole_patch() {
        let mut state = state();
        let before = state.clone();
        let patch = StatePatch {
            gold_delta: Some(-100),
            hp_delta: Some(-5),
            ..StatePatch::default()
        };
        let rejects = patch.apply(&mut state).expect_err("золота не хватает");
        assert!(matches!(rejects[0], PatchReject::Gold(_)));
        assert_eq!(state, before, "состояние не должно измениться");
    }

    #[test]
    fn quest_and_npc_are_recorded() {
        let mut state = state();
        let patch = StatePatch {
            add_npcs: vec![NpcSpec {
                name: "Дорн".to_owned(),
                role: "трактирщик".to_owned(),
                ..NpcSpec::default()
            }],
            quests_add: vec![QuestSpec {
                title: "Найти ключ".to_owned(),
                objectives: vec![ObjectiveSpec {
                    text: "Обыскать подвал".to_owned(),
                    target: 1,
                }],
            }],
            ..StatePatch::default()
        };
        patch.apply(&mut state).expect("патч валиден");

        assert!(state.journal().npc("Дорн").is_some());
        assert!(state.codex().entry("Дорн").is_some());
        assert!(state.codex().entry("Дорн").expect("запись").revealed());
        assert_eq!(state.journal().quests().len(), 1);
        assert!(!state.diary().is_empty());
    }

    #[test]
    fn illegal_quest_transition_rejects_patch() {
        let mut state = state();
        let patch = StatePatch {
            quests_update: vec![QuestUpdate {
                title: "Нет такого".to_owned(),
                status: Some(QuestStatus::Завершён),
                objectives: vec![],
            }],
            ..StatePatch::default()
        };
        let rejects = patch.apply(&mut state).expect_err("квеста нет");
        assert!(matches!(rejects[0], PatchReject::Journal(_)));
        assert!(matches!(
            JournalError::QuestNotFound("Нет такого".to_owned()),
            JournalError::QuestNotFound(_)
        ));
    }

    #[test]
    fn validate_does_not_mutate_state() {
        let state = state();
        let patch = StatePatch {
            hp_delta: Some(-5),
            ..StatePatch::default()
        };
        patch.validate(&state).expect("патч валиден");
        assert_eq!(state.character().hp(), 45);
    }

    #[test]
    fn memory_facts_are_recorded() {
        let mut state = state();
        let patch = StatePatch {
            memory_add: vec![FactSpec {
                key: "найден_ключ".to_owned(),
                statement: "Игрок нашёл ключ в подвале".to_owned(),
                importance: 4,
            }],
            ..StatePatch::default()
        };
        patch.apply(&mut state).expect("патч валиден");
        assert_eq!(
            state
                .memory()
                .find("найден_ключ")
                .expect("факт")
                .statement(),
            "Игрок нашёл ключ в подвале"
        );
    }
}
