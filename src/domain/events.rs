//! События движка: результат операции, который UI рендерит через `i18n`.

use uuid::Uuid;

use super::combat::check::Grade;
use super::combat::encounter::Outcome;
use super::combat::scene::Range;
use super::combat::tags::{Condition, DamageKind};
use super::journal::{NpcStatus, QuestStatus};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CombatEvent {
    /// Проверка действия: всё, что нужно показать игроку и пересказать ИИ.
    Check {
        actor: Uuid,
        target: Option<Uuid>,
        roll: u8,
        ability_mod: i8,
        total_mod: i8,
        total: i16,
        dc: u8,
        grade: Grade,
    },
    Damage {
        actor: Uuid,
        target: Uuid,
        amount: u16,
        kind: Option<DamageKind>,
    },
    Condition {
        target: Uuid,
        condition: Condition,
        applied: bool,
    },
    RangeChanged {
        actor: Uuid,
        range: Range,
    },
    ResourceSpent {
        actor: Uuid,
        what: String,
    },
    TurnEnded {
        actor: Uuid,
    },
    Down {
        actor: Uuid,
    },
    Fled {
        actor: Uuid,
    },
    Finished {
        outcome: Outcome,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    TimeAdvanced { minutes: u64 },
    MovedTo { location: String },
    GoldChanged { delta: i64 },
    ItemAdded { name: String, qty: u32 },
    ItemRemoved { name: String, qty: u32 },
    QuestAccepted { title: String },
    QuestUpdated { title: String, status: QuestStatus },
    NpcMet { name: String },
    NpcStatusChanged { name: String, status: NpcStatus },
    LevelUp { level: u8 },
    FactRecorded { key: String },
    PowerLearned { name: String },
    DiaryEntry { title: String },
    CombatStarted { enemies: u8 },
    CombatEnded { rounds: u32, outcome: Outcome },
    CombatRejected { reason: String },
}
