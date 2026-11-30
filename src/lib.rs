//! AI_Game — текстовая DND-игра с Мастером на ИИ.
//!
//! Крейт собран по фазам из `plans/dnd-ai-game-plan.md`.
//! Фаза 0 (этот срез): каркас проекта — окно, тема и шрифты, локализация,
//! конфиг ИИ, пути сейвов, трейты-интерфейсы и заготовки домена.
//!
//! Домен не зависит от `egui` и `reqwest`: внешние слои подключаются
//! через трейты `GameMaster`, `Rng`, `SaveRepository`, `Exporter`.

pub mod ai;
pub mod app;
pub mod domain;
pub mod export;
pub mod i18n;
pub mod persistence;
pub mod rules;
