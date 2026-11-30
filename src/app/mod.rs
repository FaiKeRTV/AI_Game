//! Слой представления на egui/eframe.

// Имя файла зафиксировано структурой модулей в §3 плана: `app/app.rs`.
#[allow(clippy::module_inception)]
pub mod app;
pub mod autosave;
pub mod demo;
pub mod focus;
pub mod log;
pub mod markers;
pub mod panels;
pub mod session;
pub mod text;
pub mod theme;
pub mod toast;

pub use app::AiGameApp;
