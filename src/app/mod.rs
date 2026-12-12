//! Слой представления на egui/eframe.
//
// мя файла зафиксировано структурой модулей в §3 плана: pp/app.rs.
#[allow(clippy::module_inception)]
pub mod app;
pub mod autosave;
pub mod demo;
pub mod focus;
pub mod log;
pub mod markers;
pub mod panels;
pub mod services;
pub mod session;
pub mod text;
pub mod theme;
pub mod toast;

pub use app::AiGameApp;
pub use services::XpService;
