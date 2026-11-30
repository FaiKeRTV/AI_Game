//! Правила боя: инициатива, атака, движение, легальность и фолбэк.

pub mod ai_fallback;
pub mod attack;
pub mod initiative;
pub mod legality;
pub mod movement;

pub use attack::{AttackResult, resolve as resolve_attack};
pub use movement::{line_of_sight, reachable};
