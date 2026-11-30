//! Правая панель: предметы, вес, золото и активные квесты.

use eframe::egui;

use crate::domain::GameState;
use crate::domain::journal::QuestStatus;
use crate::i18n::{self, Key, Lang};

pub fn show(ui: &mut egui::Ui, state: &GameState, lang: Lang) {
    ui.heading(i18n::t(lang, Key::PanelInventory));
    let inventory = state.inventory();

    egui::ScrollArea::vertical()
        .max_height(150.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if inventory.items().is_empty() {
                ui.weak(i18n::t(lang, Key::StatusNone));
            }
            for item in inventory.items() {
                ui.label(format!(
                    "{} ×{} · {:.1}",
                    item.name(),
                    item.qty(),
                    item.weight() * item.qty() as f32
                ));
            }
        });

    ui.label(format!(
        "{}: {:.1} / {:.0}",
        i18n::t(lang, Key::StatusWeight),
        inventory.carried_weight(),
        inventory.capacity()
    ));
    ui.label(format!(
        "{}: {}",
        i18n::t(lang, Key::StatusGold),
        inventory.gold()
    ));

    ui.separator();
    ui.label(i18n::t(lang, Key::JournalQuests));

    let active: Vec<&str> = state
        .journal()
        .quests()
        .iter()
        .filter(|quest| quest.status() == QuestStatus::Активен)
        .map(|quest| quest.title())
        .collect();

    if active.is_empty() {
        ui.weak(i18n::t(lang, Key::NoQuests));
    }
    for title in active {
        ui.label(title);
    }
}
