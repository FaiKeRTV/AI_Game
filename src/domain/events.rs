//! События движка: результат операции, который UI рендерит через `i18n`.

use uuid::Uuid;

use super::combat::encounter::Outcome;
use super::combat::grid::Pos;
use super::journal::QuestStatus;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CombatEvent {
    Attack {
        actor: Uuid,
        target: Uuid,
        roll: u8,
        ac: i16,
        hit: bool,
        crit: bool,
        damage: u16,
    },
    Moved {
        actor: Uuid,
        from: Pos,
        to: Pos,
    },
    Dodged {
        actor: Uuid,
    },
    TurnEnded {
        actor: Uuid,
    },
    Down {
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
    LevelUp { level: u8 },
    FactRecorded { key: String },
    DiaryEntry { title: String },
    CombatStarted { enemies: u8 },
    CombatEnded { rounds: u32, outcome: Outcome },
    CombatRejected { reason: String },
}
