//! Слой представления на egui/eframe.
//
// Имя файла зафиксировано структурой модулей в §3 плана: `app/app.rs`.
#[allow(clippy::module_inception)]
pub mod app;
pub mod autosave;
pub mod ai_context;
pub mod combat_service;
pub mod demo;
pub mod focus;
pub mod intent_parser;
pub mod log;
pub mod markers;
pub mod music;
pub mod panels;
pub mod reply_processor;
pub mod services;
pub mod session;
pub mod text;
pub mod theme;
pub mod toast;

pub use app::AiGameApp;
pub use music::MusicManager;
pub use services::XpService;