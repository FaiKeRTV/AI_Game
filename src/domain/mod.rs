//! Домен: данные и поведение вместе, поля приватные, инварианты в конструкторах.
//!
//! Фаза 1 содержит ядро без GUI: персонаж, инвентарь, время, журнал, дневник,
//! память, кодекс, патч состояния и корень агрегата `GameState`.

pub mod character;
pub mod codex;
pub mod combat;
pub mod diary;
pub mod events;
pub mod inventory;
pub mod journal;
pub mod memory;
pub mod patch;
pub mod state;
pub mod time;

pub use character::{Ability, Character, CharacterError};
pub use codex::{Codex, CodexEntry, CodexError, CodexKind};
pub use combat::{
    ActionKind, CombatError, CombatIntent, Combatant, Encounter, Grid, Outcome, Phase, Pos, Side,
    Terrain,
};
pub use diary::{Diary, DiaryEntry, DiaryKind};
pub use events::SystemEvent;
pub use inventory::{Inventory, InventoryError, Item};
pub use journal::{Attitude, Journal, JournalError, Npc, Objective, Quest, QuestStatus};
pub use memory::{FactSource, Memory, MemoryError, MemoryFact};
pub use patch::{AppliedPatch, PatchReject, StatePatch};
pub use state::{DEFAULT_LOCATION, GameState, SCHEMA_VERSION};
pub use time::{GameTime, TimeOfDay};
