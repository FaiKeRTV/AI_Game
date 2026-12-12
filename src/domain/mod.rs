//! Домен: данные и поведение вместе, поля приватные, инварианты в конструкторах.
//!
//! Фаза 1 содержит ядро без GUI: персонаж, инвентарь, время, журнал, дневник,
//! память, кодекс, патч состояния и корень агрегата `GameState`.

pub mod character;
pub mod chronicle;
pub mod class;
pub mod codex;
pub mod combat;
pub mod diary;
pub mod equipment;
pub mod events;
pub mod history;
pub mod inventory;
pub mod journal;
pub mod memory;
pub mod patch;
pub mod powers;
pub mod state;
pub mod time;

pub use character::{Ability, Character, CharacterError};
pub use chronicle::{Chapter, Chronicle};
pub use class::{CharacterBuild, Class};
pub use codex::{Codex, CodexEntry, CodexError, CodexKind};
pub use combat::{
    ActionKind, ActionProposal, AvailableResources, CombatError, Combatant, Condition, DamageKind,
    Encounter, Grade, IntentReject, Outcome, Phase, Range, SceneFacts, Side, Tag, Zone,
};
pub use diary::{Diary, DiaryEntry, DiaryKind};
pub use equipment::{
    EquipItem, Equipment, EquipmentError, Rarity, Slot, StatModifier, slot_from_name,
};
pub use events::SystemEvent;
pub use history::{History, TurnRecord, TurnRole};
pub use inventory::{Inventory, InventoryError, Item};
pub use journal::{Attitude, Journal, JournalError, Npc, NpcStatus, Objective, Quest, QuestStatus};
pub use memory::{FactSource, Memory, MemoryError, MemoryFact};
pub use patch::{AppliedPatch, PatchReject, StatePatch, settle_encounter};
pub use powers::{Power, PowerError, Powers};
pub use state::{DEFAULT_LOCATION, GameState, SCHEMA_VERSION};
pub use time::{GameTime, TimeOfDay};
