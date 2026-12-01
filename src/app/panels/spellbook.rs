//! Книга заклинаний: известные герою силы, их тип урона и описание.

use eframe::egui;

use crate::domain::GameState;
use crate::i18n::{self, Key, Lang};

#[derive(Debug, Default)]
pub struct SpellbookState {
    pub open: bool,
}

pub fn show(ctx: &egui::Context, state: &GameState, lang: Lang, book: &mut SpellbookState) {
    if !book.open {
        return;
    }

    let mut open = book.open;
    egui::Window::new(i18n::t(lang, Key::SpellbookWindow))
        .open(&mut open)
        .resizable(true)
        .default_size([460.0, 360.0])
        .show(ctx, |ui| {
            ui.label(i18n::t(lang, Key::SpellbookHint));
            ui.separator();

            let powers = state.powers();
            if powers.is_empty() {
                ui.weak(i18n::t(lang, Key::SpellbookEmpty));
                return;
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for power in powers.all() {
                        ui.horizontal(|ui| {
                            ui.strong(power.name());
                            let kind = match power.damage_kind() {
                                Some(kind) => kind.label(),
                                None => i18n::t(lang, Key::StatusNone),
                            };
                            ui.weak(format!(
                                "{}: {kind}",
                                i18n::t(lang, Key::SpellbookDamage)
                            ));
                        });
                        if !power.description().is_empty() {
                            ui.label(power.description());
                        }
                        ui.separator();
                    }
                });
        });
    book.open = open;
}
