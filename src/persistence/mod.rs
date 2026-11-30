//! Сохранения и каталоги приложения.

pub mod paths;
pub mod repository;
pub mod save;

pub use paths::AppPaths;
pub use repository::{InMemorySaveRepository, SaveError, SaveRepository, SlotId};
pub use save::{FsSaveRepository, from_save_str};
