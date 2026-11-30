//! События движка: результат операции, который UI рендерит через `i18n`.

use super::journal::QuestStatus;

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
}
