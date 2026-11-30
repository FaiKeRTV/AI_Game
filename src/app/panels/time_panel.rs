//! Левая нижняя панель: время, время суток и текущая локация.

use eframe::egui;

use crate::app::text;
use crate::domain::GameState;
use crate::i18n::{self, Key, Lang};

pub fn show(ui: &mut egui::Ui, state: &GameState, lang: Lang) {
    ui.heading(i18n::t(lang, Key::PanelTime));
    let time = state.time();

    ui.label(format!("{:02}:{:02}", time.hour(), time.minute()));
    ui.label(text::time_of_day(lang, time.time_of_day()));
    ui.label(format!("{} {}", i18n::t(lang, Key::StatusDay), time.day()));
    ui.separator();
    ui.weak(state.location());
}
