//! Левая панель: характеристики (база + снаряжение), очки, опыт и силы.
//!
//! Возвращает выбранную характеристику, если игрок потратил очко.

use eframe::egui;

use crate::app::text;
use crate::domain::GameState;
use crate::domain::character::Ability;
use crate::i18n::{self, Key, Lang};

pub fn show(ui: &mut egui::Ui, state: &GameState, lang: Lang) -> Option<Ability> {
    ui.heading(i18n::t(lang, Key::PanelCharacter));
    let hero = state.character();

    ui.label(format!(
        "{}: {} · {}: {} · {}: {}",
        i18n::t(lang, Key::CreationClass),
        hero.class().label(),
        i18n::t(lang, Key::StatusLevel),
        hero.level(),
        i18n::t(lang, Key::StatusAc),
        hero.ac()
    ));

    let has_points = hero.has_unspent_points();
    if has_points {
        ui.colored_label(
            egui::Color32::from_rgb(230, 200, 90),
            format!(
                "{}: {}",
                i18n::t(lang, Key::UnspentPoints),
                hero.unspent_points()
            ),
        );
    }

    let mut allocate = None;
    egui::Grid::new("ability_grid")
        .num_columns(3)
        .spacing([10.0, 2.0])
        .show(ui, |ui| {
            for ability in Ability::ALL {
                let tooltip_key = match ability {
                    Ability::Strength => Key::AbilityStrengthTooltip,
                    Ability::Dexterity => Key::AbilityDexterityTooltip,
                    Ability::Constitution => Key::AbilityConstitutionTooltip,
                    Ability::Intelligence => Key::AbilityIntelligenceTooltip,
                    Ability::Wisdom => Key::AbilityWisdomTooltip,
                    Ability::Charisma => Key::AbilityCharismaTooltip,
                };
                ui.label(text::ability(lang, ability))
                    .on_hover_text(i18n::t(lang, tooltip_key));
                ui.label(format!(
                    "{} {:+} = {} ({:+})",
                    hero.base_score(ability),
                    hero.equipment_bonus(ability),
                    hero.score(ability),
                    hero.modifier(ability)
                ));
                if has_points {
                    if ui.button(i18n::t(lang, Key::AllocatePoint)).clicked() {
                        allocate = Some(ability);
                    }
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });

    let bonus_line = equipment_line(lang, &hero.equipment_bonus_array());
    if !bonus_line.is_empty() {
        ui.label(format!("{}: {}", i18n::t(lang, Key::EquipmentTotal), bonus_line));
    }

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

    allocate
}

/// Строка «+2 СИЛ, −1 ХАР» по суммарным бонусам снаряжения.
fn equipment_line(lang: Lang, bonuses: &[i8; 6]) -> String {
    let mut parts = Vec::new();
    for ability in Ability::ALL {
        let bonus = bonuses[ability.index()];
        if bonus != 0 {
            parts.push(format!("{bonus:+} {}", text::ability(lang, ability)));
        }
    }
    parts.join(", ")
}
