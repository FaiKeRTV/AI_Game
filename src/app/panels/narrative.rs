//! Центральная лента повествования с кликабельными маркерами кодекса.

use eframe::egui;
use uuid::Uuid;

use crate::app::log::{LogKind, NarrativeLog};
use crate::app::markers;
use crate::domain::codex::Codex;
use crate::i18n::{self, Key, Lang};

/// Возвращает запись кодекса, по которой кликнули в нарративе.
pub fn show(ui: &mut egui::Ui, log: &NarrativeLog, codex: &Codex, lang: Lang) -> Option<Uuid> {
    ui.heading(i18n::t(lang, Key::PanelNarrative));

    let mut clicked = None;
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if log.is_empty() {
                ui.weak(i18n::t(lang, Key::EmptyLog));
            }

            for entry in log.entries() {
                match entry.kind() {
                    LogKind::Master => {
                        if let Some(id) =
                            markers::marked_text(ui, entry.text(), entry.spans(), codex, lang)
                        {
                            clicked = Some(id);
                        }
                    }
                    LogKind::Player => {
                        ui.strong(entry.text());
                    }
                    LogKind::System => {
                        ui.weak(entry.text());
                    }
                    LogKind::Combat => {
                        ui.monospace(entry.text());
                    }
                }
                ui.add_space(2.0);
            }
        });

    clicked
}
