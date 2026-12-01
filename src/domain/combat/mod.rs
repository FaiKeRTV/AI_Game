//! Бой: сцена, участники, намерения, проверки и агрегат `Encounter`.

pub mod action;
pub mod check;
pub mod combatant;
pub mod encounter;
pub mod resources;
pub mod scene;
pub mod tags;

pub use action::{ActionKind, ActionProposal, IntentReject, ResourceRef, Zone};
pub use check::{ActionResult, CheckSpec, Grade, Modifier, ModifierSource};
pub use combatant::{Combatant, Side};
pub use encounter::{CombatError, Encounter, Outcome, Phase};
pub use resources::{AvailableResources, ResourceItem, ResourcePower};
pub use scene::{Lighting, Range, SceneFacts, SceneObject, TerrainKind};
pub use tags::{Condition, DamageKind, Material, Tag};
