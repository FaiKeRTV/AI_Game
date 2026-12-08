//! Панель боя: только отображение. Действие игрок описывает текстом.
//!
//! Кнопок атаки и уклонения нет: свободный текст разбирает движок
//! (`rules::combat::parse`), поэтому в бою не появляется снаряжение,
//! которого нет у героя.

use eframe::egui;

use crate::domain::GameState;
use crate::domain::combat::{Range, Side};
use crate::i18n::{self, Key, Lang};

/// Намерение игрока, которое панель боя возвращает приложению.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatAction {
    /// Принудительно завершить бой.
    ForceEnd,
}

/// Локальное состояние панели: подтверждение опасных действий.
#[derive(Debug, Default)]
pub struct CombatState {
    /// Первый клик по кнопке завершения ждёт подтверждения.
    pub confirm: bool,
}

pub fn show(
    ui: &mut egui::Ui,
    state: &GameState,
    lang: Lang,
    panel: &mut CombatState,
) -> Option<CombatAction> {
    ui.heading(i18n::t(lang, Key::PanelCombat));

    let Some(encounter) = state.encounter() else {
        panel.confirm = false;
        ui.weak(i18n::t(lang, Key::CombatNoEncounter));
        return None;
    };

    if encounter.is_finished() {
        panel.confirm = false;
    }

    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(format!(
            "{} {}",
            i18n::t(lang, Key::CombatRound),
            encounter.round()
        ));
        ui.separator();
        if let Some(current) = encounter.current() {
            ui.label(format!(
                "{}: {}",
                i18n::t(lang, Key::CombatCurrent),
                current.name()
            ));
        }
        ui.separator();
        ui.label(match encounter.current().map(|c| c.side()) {
            Some(Side::Игрок) => i18n::t(lang, Key::CombatPlayerTurn),
            Some(Side::Враг) => i18n::t(lang, Key::CombatEnemyTurn),
            None => i18n::t(lang, Key::CombatFinished),
        });

        if !encounter.is_finished() {
            ui.separator();
            if panel.confirm {
                if ui
                    .button(i18n::t(lang, Key::CombatForceEndConfirm))
                    .clicked()
                {
                    panel.confirm = false;
                    action = Some(CombatAction::ForceEnd);
                }
                if ui.button(i18n::t(lang, Key::Cancel)).clicked() {
                    panel.confirm = false;
                }
            } else if ui.button(i18n::t(lang, Key::CombatForceEnd)).clicked() {
                panel.confirm = true;
            }
        }
    });

    if let Some(outcome) = encounter.outcome() {
        ui.separator();
        ui.strong(format!(
            "{}: {}",
            i18n::t(lang, Key::CombatFinished),
            crate::app::text::outcome(lang, outcome)
        ));
        return action;
    }

    let scene = encounter.scene();
    ui.weak(format!(
        "{} · {} · {}",
        scene.location,
        lighting_label(lang, scene.lighting),
        terrain_label(lang, scene.terrain)
    ));

    let Some(player) = encounter
        .combatants()
        .iter()
        .find(|c| c.side() == Side::Игрок && c.is_alive())
    else {
        return action;
    };

    ui.separator();
    for enemy in encounter
        .combatants()
        .iter()
        .filter(|c| c.side() == Side::Враг && c.is_alive())
    {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} · {}/{} · {}",
                enemy.name(),
                enemy.hp(),
                enemy.max_hp(),
                range_label(lang, enemy.range())
            ));
            for tag in enemy.tags() {
                ui.weak(format!("[{}]", tag.label()));
            }
            for condition in enemy.conditions() {
                ui.weak(condition.label());
            }
        });
    }

    if !player.conditions().is_empty() {
        ui.separator();
        for condition in player.conditions() {
            ui.weak(condition.label());
        }
    }

    ui.add_space(4.0);
    ui.weak(i18n::t(lang, Key::CombatHint));

    action
}

fn range_label(lang: Lang, range: Range) -> &'static str {
    match lang {
        Lang::Ru => range.label(),
        Lang::En => match range {
            Range::Вплотную => "melee",
            Range::Близко => "close",
            Range::Далеко => "far",
            Range::ВнеДосягаемости => "out of reach",
        },
    }
}

fn lighting_label(lang: Lang, lighting: crate::domain::combat::Lighting) -> &'static str {
    match lang {
        Lang::Ru => lighting.label(),
        Lang::En => match lighting {
            crate::domain::combat::Lighting::Светло => "bright",
            crate::domain::combat::Lighting::Сумрак => "dim",
            crate::domain::combat::Lighting::Темнота => "dark",
        },
    }
}

fn terrain_label(lang: Lang, terrain: crate::domain::combat::TerrainKind) -> &'static str {
    match lang {
        Lang::Ru => terrain.label(),
        Lang::En => match terrain {
            crate::domain::combat::TerrainKind::Открыто => "open",
            crate::domain::combat::TerrainKind::Тесно => "cramped",
            crate::domain::combat::TerrainKind::Высоко => "high ground",
        },
    }
}
