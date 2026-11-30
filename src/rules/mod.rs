//! Правила движка: чистые вычисления и сидированный RNG.

pub mod codex_match;
pub mod combat;
pub mod dice;
pub mod rng;

pub use codex_match::{AliasRef, MatchOptions, TextSpan, find_spans};
pub use dice::{Dice, DiceError};
pub use rng::{FixedRng, Rng, SeededRng};
