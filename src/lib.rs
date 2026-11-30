//! AI_Game — текстовая DND-игра с Мастером на ИИ.
//!
//! Крейт собран по фазам из `plans/dnd-ai-game-plan.md`.
//! Текущий срез — фазы 0–3: каркас, ядро без GUI, бой на сетке и
//! интерфейс на фейковом Мастере (панели, журнал, кодекс, автосейв).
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
