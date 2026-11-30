//! Верхняя строка: имя, уровень, здоровье, AC, золото, день и кнопка журнала.

use eframe::egui;

use crate::domain::GameState;
use crate::i18n::{self, Key, Lang};

/// Возвращает `true`, если нажата кнопка журнала.
pub fn show(ui: &mut egui::Ui, state: &GameState, lang: Lang) -> bool {
    let hero = state.character();
    let mut journal_clicked = false;

    ui.horizontal(|ui| {
        ui.strong(hero.name());
        ui.separator();
        ui.label(format!(
            "{} {}",
            i18n::t(lang, Key::StatusLevel),
            hero.level()
        ));
        ui.separator();

        let ratio = if hero.max_hp() == 0 {
            0.0
        } else {
            f32::from(hero.hp()) / f32::from(hero.max_hp())
        };
        ui.add(
            egui::ProgressBar::new(ratio)
                .desired_width(140.0)
                .text(format!(
                    "{} {}/{}",
                    i18n::t(lang, Key::StatusHp),
                    hero.hp(),
                    hero.max_hp()
                )),
        );

        ui.separator();
        ui.label(format!("{} {}", i18n::t(lang, Key::StatusAc), hero.ac()));
        ui.separator();
        ui.label(format!(
            "{}: {}",
            i18n::t(lang, Key::StatusGold),
            state.inventory().gold()
        ));
        ui.separator();
        ui.label(format!(
            "{} {}",
            i18n::t(lang, Key::StatusDay),
            state.time().day()
        ));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            journal_clicked = ui.button(i18n::t(lang, Key::JournalWindow)).clicked();
        });
    });

    journal_clicked
}
