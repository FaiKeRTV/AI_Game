//! Правила движка: чистые вычисления и сидированный RNG.

pub mod action_time;
pub mod checks;
pub mod chronicle_rules;
pub mod codex_match;
pub mod combat;
pub mod dice;
pub mod rng;
pub mod xp;

pub use checks::{CheckResult, ability_from, roll_check};
pub use chronicle_rules::{close_chapter, tags_from};
pub use codex_match::{AliasRef, MatchOptions, TextSpan, find_spans};
pub use dice::{Dice, DiceError};
pub use rng::{FixedRng, Rng, SeededRng};
pub use xp::{xp_for_cr, xp_for_kill, Cr};
pub use action_time::{ActionTime, estimate_action_time};
