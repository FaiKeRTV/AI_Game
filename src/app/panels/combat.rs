//! Панель боя: сетка, подсветка достижимых клеток, цели и кнопки действий.
//!
//! Панель ничего не меняет: она только возвращает `CombatIntent`, который
//! приложение проводит через `StatePatch`.

use std::collections::HashSet;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Vec2};

use crate::app::text;
use crate::domain::GameState;
use crate::domain::combat::{CombatIntent, Pos, Side, Terrain};
use crate::i18n::{self, Key, Lang};
use crate::rules::combat::movement;

const CELL: f32 = 28.0;

pub fn show(ui: &mut egui::Ui, state: &GameState, lang: Lang) -> Option<CombatIntent> {
    ui.heading(i18n::t(lang, Key::PanelCombat));

    let Some(encounter) = state.encounter() else {
        ui.weak(i18n::t(lang, Key::CombatNoEncounter));
        return None;
    };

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
    });

    if let Some(outcome) = encounter.outcome() {
        ui.separator();
        ui.strong(format!(
            "{}: {}",
            i18n::t(lang, Key::CombatFinished),
            text::outcome(lang, outcome)
        ));
        return None;
    }

    let player = encounter
        .combatants()
        .iter()
        .find(|c| c.side() == Side::Игрок && c.is_alive())?;
    let player_id = player.id();
    let player_pos = player.pos();
    let is_turn = encounter.current().is_some_and(|c| c.id() == player_id);

    let reachable: HashSet<Pos> = if is_turn && !encounter.action_used() {
        movement::reachable(encounter.grid(), player_pos, encounter.movement_left())
            .into_iter()
            .map(|(pos, _)| pos)
            .collect()
    } else {
        HashSet::new()
    };

    let grid = encounter.grid();
    let size = Vec2::new(
        f32::from(grid.width()) * CELL,
        f32::from(grid.height()) * CELL,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter_at(rect);
    let rounding = CornerRadius::same(2);

    for y in 0..grid.height() {
        for x in 0..grid.width() {
            let pos = Pos::new(x, y);
            let min = rect.min + Vec2::new(f32::from(x) * CELL, f32::from(y) * CELL);
            let cell_rect = Rect::from_min_size(min, Vec2::splat(CELL - 2.0));
            let fill = match grid.terrain(pos).unwrap_or_default() {
                Terrain::Пол => Color32::from_gray(46),
                Terrain::Стена => Color32::from_gray(18),
                Terrain::Сложная => Color32::from_rgb(78, 62, 40),
                Terrain::Укрытие => Color32::from_rgb(44, 62, 78),
            };
            painter.rect_filled(cell_rect, rounding, fill);

            if reachable.contains(&pos) {
                painter.rect_stroke(
                    cell_rect,
                    rounding,
                    Stroke::new(1.5_f32, Color32::from_rgb(120, 220, 140)),
                    egui::StrokeKind::Inside,
                );
            }

            if let Some(combatant) = encounter.combatant_at(pos) {
                let center = cell_rect.center();
                let color = match combatant.side() {
                    Side::Игрок => Color32::from_rgb(120, 200, 255),
                    Side::Враг => Color32::from_rgb(230, 120, 110),
                };
                painter.circle_filled(center, CELL * 0.32, color);
                let initial = combatant.name().chars().next().unwrap_or('?');
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::proportional(13.0),
                    Color32::BLACK,
                );
                painter.text(
                    cell_rect.left_top() + Vec2::new(2.0, 0.0),
                    Align2::LEFT_TOP,
                    format!("{}", combatant.hp()),
                    FontId::proportional(9.0),
                    Color32::from_gray(200),
                );
            }
        }
    }

    let mut intent = None;
    if is_turn
        && !encounter.action_used()
        && response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let local = pointer - rect.min;
        let x = (local.x / CELL).floor();
        let y = (local.y / CELL).floor();
        if x >= 0.0 && y >= 0.0 && x < f32::from(grid.width()) && y < f32::from(grid.height()) {
            let target_pos = Pos::new(x as u16, y as u16);
            if let Some(target) = encounter.combatant_at(target_pos) {
                if target.side() == Side::Враг && target.pos().distance(player_pos) <= 1 {
                    intent = Some(CombatIntent::attack(player_id, target.id()));
                }
            } else if reachable.contains(&target_pos) {
                intent = Some(CombatIntent::dash(player_id, target_pos));
            }
        }
    }

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if is_turn && !encounter.action_used() {
            for enemy in encounter
                .combatants()
                .iter()
                .filter(|c| c.side() == Side::Враг && c.is_alive())
            {
                if enemy.pos().distance(player_pos) <= 1
                    && ui
                        .button(format!(
                            "{}: {}",
                            i18n::t(lang, Key::CombatAttack),
                            enemy.name()
                        ))
                        .clicked()
                {
                    intent = Some(CombatIntent::attack(player_id, enemy.id()));
                }
            }
            if ui.button(i18n::t(lang, Key::CombatDodge)).clicked() {
                intent = Some(CombatIntent::dodge(player_id));
            }
        }
        if is_turn && ui.button(i18n::t(lang, Key::CombatEndTurn)).clicked() {
            intent = Some(CombatIntent::end_turn(player_id));
        }
    });

    ui.horizontal(|ui| {
        ui.weak(format!(
            "{}: {}",
            i18n::t(lang, Key::CombatMoveLeft),
            encounter.movement_left()
        ));
        ui.weak(if encounter.action_used() {
            i18n::t(lang, Key::CombatActionSpent)
        } else {
            i18n::t(lang, Key::CombatActionReady)
        });
    });
    ui.weak(i18n::t(lang, Key::CombatHint));

    intent
}
