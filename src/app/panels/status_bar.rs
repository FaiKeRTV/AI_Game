//! Верхняя строка: имя, уровень, здоровье, AC, золото, день и кнопка журнала.

use eframe::egui;

use crate::domain::GameState;
use crate::domain::combat::Side;
use crate::i18n::{self, Key, Lang};

/// Кнопки верхней строки: журнал и книга заклинаний.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusBarAction {
    pub journal: bool,
    pub spellbook: bool,
}

pub fn show(ui: &mut egui::Ui, state: &GameState, lang: Lang) -> StatusBarAction {
    let hero = state.character();
    let mut action = StatusBarAction::default();

    ui.horizontal(|ui| {
        ui.strong(hero.name());
        ui.separator();
        ui.label(format!(
            "{} {}",
            i18n::t(lang, Key::StatusLevel),
            hero.level()
        ));
        ui.separator();

        // В бою здоровье живёт в `Combatant`; полоска обязана меняться сразу.
        let (hp, max_hp) = state
            .encounter()
            .and_then(|encounter| {
                encounter
                    .combatants()
                    .iter()
                    .find(|combatant| combatant.side() == Side::Игрок)
            })
            .map(|combatant| (combatant.hp(), combatant.max_hp()))
            .unwrap_or_else(|| {
                (
                    i16::try_from(hero.hp()).unwrap_or(i16::MAX),
                    i16::try_from(hero.max_hp()).unwrap_or(i16::MAX),
                )
            });

        let ratio = if max_hp <= 0 {
            0.0
        } else {
            f32::from(hp) / f32::from(max_hp)
        };
        ui.add(
            egui::ProgressBar::new(ratio)
                .desired_width(140.0)
                .text(format!(
                    "{} {}/{}",
                    i18n::t(lang, Key::StatusHp),
                    hp,
                    max_hp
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
            action.journal = ui.button(i18n::t(lang, Key::JournalWindow)).clicked();
            action.spellbook = ui
                .button(i18n::t(lang, Key::SpellbookWindow))
                .clicked();
        });
    });

    action
}
