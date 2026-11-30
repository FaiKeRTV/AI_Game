//! Правила движка: чистые вычисления и сидированный RNG.

pub mod codex_match;
pub mod rng;

pub use codex_match::{AliasRef, MatchOptions, TextSpan, find_spans};
pub use rng::{FixedRng, Rng, SeededRng};
