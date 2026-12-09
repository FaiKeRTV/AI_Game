//! Правая панель: надетое снаряжение, сумка, вес, золото и активные квесты.
//!
//! Возвращает действие игрока (надеть/снять), которое применяет `app`.

use eframe::egui;

use crate::app::text;
use crate::domain::GameState;
use crate::domain::character::Ability;
use crate::domain::equipment::{EquipItem, Slot};
use crate::domain::inventory::Item;
use crate::domain::journal::QuestStatus;
use crate::i18n::{self, Key, Lang};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InventoryAction {
    /// Надеть вещь из сумки по имени.
    Equip(String),
    /// Снять вещь из слота (для колец — с индексом).
    Unequip(Slot, usize),
}

pub fn show(ui: &mut egui::Ui, state: &GameState, lang: Lang) -> Option<InventoryAction> {
    let mut action = None;
    ui.heading(i18n::t(lang, Key::PanelInventory));
    let inventory = state.inventory();

    ui.label(i18n::t(lang, Key::EquipmentSlots));
    egui::Grid::new("equipment_grid")
        .num_columns(3)
        .spacing([8.0, 2.0])
        .show(ui, |ui| {
            for slot in Slot::ALL {
                for ring in 0..slot.capacity() {
                    let slot_name = if slot.capacity() > 1 {
                        format!("{} {}", slot.label(), ring + 1)
                    } else {
                        slot.label().to_owned()
                    };
                    ui.label(slot_name);
                    match inventory.equipment().get(slot, ring) {
                        Some(item) => {
                            ui.label(format!("{} · {:.1}", item.name(), item.weight()))
                                .on_hover_text(equip_tooltip(lang, item));
                            if ui.button(i18n::t(lang, Key::UnequipAction)).clicked() {
                                action = Some(InventoryAction::Unequip(slot, ring));
                            }
                        }
                        None => {
                            ui.weak(i18n::t(lang, Key::SlotEmpty));
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            }
        });

    let bonus_line = equipment_line(lang, &inventory.equipment_bonuses());
    if !bonus_line.is_empty() {
        ui.label(format!(
            "{}: {}",
            i18n::t(lang, Key::EquipmentTotal),
            bonus_line
        ));
    }

    ui.separator();
    // Снаряжение в сумке: счётчик ячеек относится ровно к этому списку.
    ui.label(format!(
        "{}: {} / {}",
        i18n::t(lang, Key::BagTitle),
        inventory.bag_equipment().len(),
        inventory.bag_capacity()
    ));

    egui::ScrollArea::vertical()
        .id_salt("bag_equipment_scroll")
        .max_height(140.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if inventory.bag_equipment().is_empty() {
                ui.weak(i18n::t(lang, Key::BagEmpty));
            }
            for item in inventory.bag_equipment() {
                let label = format!(
                    "{}: {} ({}) · {:.1}",
                    i18n::t(lang, Key::EquipAction),
                    item.name(),
                    item.slot().label(),
                    item.weight()
                );
                let response = ui.button(label);
                if response.clicked() {
                    action = Some(InventoryAction::Equip(item.name().to_owned()));
                }
                response.on_hover_text(equip_tooltip(lang, item));
            }
        });

    // Обычные предметы: отдельный раздел, чтобы не смешиваться с ячейками.
    ui.label(i18n::t(lang, Key::BagItems));
    egui::ScrollArea::vertical()
        .id_salt("bag_items_scroll")
        .max_height(120.0)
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
                ))
                .on_hover_text(plain_tooltip(lang, item));
            }
        });

        let weight = inventory.carried_weight();
    let weight_display = if weight.abs() < 0.05 { 0.0 } else { weight };
    ui.label(format!(
        "{}: {:.1} / {:.0}",
        i18n::t(lang, Key::StatusWeight),
        weight_display,
        inventory.capacity()
    ));
        // Общий вес с надетым снаряжением
    let total_weight = inventory.carried_weight();
    let weight_display = if total_weight.abs() < 0.05 { 0.0 } else { total_weight };
    
    // Вес в всплывающей подсказке
    let weight_label = format!(
        "{}: {:.1} / {:.0}",
        i18n::t(lang, Key::StatusWeight),
        weight_display,
        inventory.capacity()
    );
    
    // Вес снаряжения для tooltip
    let equipment_weight = inventory.equipment().total_weight();
    let items_weight = inventory.items().iter().map(|i| i.weight() * i.qty() as f32).sum::<f32>();
    
    ui.label(weight_label)
        .on_hover_text(format!(
            "{}:
  Снаряжение: {:.1}
  Предметы: {:.1}
  Вместимость: {:.0}",
            i18n::t(lang, Key::StatusWeight),
            equipment_weight,
            items_weight,
            inventory.capacity()
        ));
    
    ui.label(format!(
        "{}: {}",
        i18n::t(lang, Key::StatusGold),
        inventory.format_money()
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

    action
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

/// Краткое описание снаряжения для всплывающей подсказки.
fn equip_tooltip(lang: Lang, item: &EquipItem) -> String {
    let mut lines = vec![format!("{} · {} · {:.1}", item.rarity().label(), item.slot().label(), item.weight())];

    let modifiers: Vec<String> = item
        .modifiers()
        .iter()
        .map(|modifier| format!("{:+} {}", modifier.amount, text::ability(lang, modifier.ability)))
        .collect();
    if !modifiers.is_empty() {
        lines.push(modifiers.join(", "));
    }
    if !item.description().is_empty() {
        lines.push(item.description().to_owned());
    }
    if !item.history().is_empty() {
        lines.push(item.history().to_owned());
    }
    if !item.restricted_to().is_empty() {
        let classes: Vec<&str> = item.restricted_to().iter().map(|class| class.label()).collect();
        lines.push(format!(
            "{}: {}",
            i18n::t(lang, Key::CreationClass),
            classes.join(", ")
        ));
    }
    lines.join("\n")
}

/// Краткое описание обычного предмета для всплывающей подсказки.
fn plain_tooltip(lang: Lang, item: &Item) -> String {
    let weight = item.weight() * item.qty() as f32;
    let mut lines = vec![i18n::t(lang, Key::RarityCommon).to_owned()]; // Редкость: обычная

    if !item.description().is_empty() {
        lines.push(item.description().to_owned());
    }

    lines.push(format!("{}: {:.1}", i18n::t(lang, Key::StatusWeight), weight));
    lines.join("\n")
}
