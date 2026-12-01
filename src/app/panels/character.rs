//! Левая панель: характеристики, модификаторы, опыт и состояния.

use eframe::egui;

use crate::app::text;
use crate::domain::GameState;
use crate::domain::character::Ability;
use crate::i18n::{self, Key, Lang};

pub fn show(ui: &mut egui::Ui, state: &GameState, lang: Lang) {
    ui.heading(i18n::t(lang, Key::PanelCharacter));
    let hero = state.character();

    egui::Grid::new("ability_grid")
        .num_columns(2)
        .spacing([12.0, 2.0])
        .show(ui, |ui| {
            for ability in [
                Ability::Strength,
                Ability::Dexterity,
                Ability::Constitution,
                Ability::Intelligence,
                Ability::Wisdom,
                Ability::Charisma,
            ] {
                ui.label(text::ability(lang, ability));
                ui.label(format!(
                    "{} ({:+})",
                    hero.score(ability),
                    hero.modifier(ability)
                ));
                ui.end_row();
            }
        });

    ui.separator();
    ui.label(format!("{}: {}", i18n::t(lang, Key::StatusXp), hero.xp()));
    if !state.powers().is_empty() {
        ui.label(format!("{}:", i18n::t(lang, Key::PanelPowers)));
        for power in state.powers().all() {
            ui.label(format!("• {}", power.name()));
        }
    }
    ui.label(format!(
        "{}: {}",
        i18n::t(lang, Key::Conditions),
        i18n::t(lang, Key::StatusNone)
    ));
}
