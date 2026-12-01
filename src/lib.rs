//! AI_Game — текстовая DND-игра с Мастером на ИИ.
//!
//! Крейт собран по фазам из `plans/dnd-ai-game-plan.md`.
//! Текущий срез — фазы 0–4: каркас, ядро без GUI, текстовый пошаговый бой
//! с проверками и модификаторами, интерфейс и настоящий Мастер (клиент,
//! протокол, промпты, контекст, новая игра и настройки). Без ключа
//! работает фейковый Мастер.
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
