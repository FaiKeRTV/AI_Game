//! Бой: сетка, участники, намерения и агрегат `Encounter`.

pub mod combatant;
pub mod encounter;
pub mod grid;
pub mod intent;

pub use combatant::{Combatant, DEFAULT_SPEED, Side};
pub use encounter::{CombatError, Encounter, Outcome, Phase};
pub use grid::{CELL_FEET, Grid, GridError, Pos, Terrain};
pub use intent::{ActionKind, CombatIntent, IntentReject};
