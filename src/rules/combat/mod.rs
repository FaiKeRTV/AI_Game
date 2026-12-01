//! Правила боя: модификаторы, бросок, легальность, тактика врагов и разбор
//! свободного действия игрока.

pub mod enemy;
pub mod modifiers;
pub mod parse;
pub mod resolve;
pub mod validate;

pub use modifiers::build_check;
pub use resolve::resolve;
