//! Окно кодекса: поиск, фильтр по типам и карточка сущности.

use eframe::egui;
use uuid::Uuid;

use crate::app::text;
use crate::domain::codex::{Codex, CodexKind};
use crate::domain::memory::Memory;
use crate::i18n::{self, Key, Lang};

#[derive(Debug, Default)]
pub struct CodexState {
    pub open: bool,
    pub selected: Option<Uuid>,
    pub query: String,
    pub kind: Option<CodexKind>,
}

impl CodexState {
    /// Открывает окно на конкретной карточке (клик по маркеру).
    pub fn open_entry(&mut self, id: Uuid) {
        self.selected = Some(id);
        self.open = true;
    }
}

/// Возвращает текст для подстановки в поле ввода («Спросить о нём»).
pub fn show(
    ctx: &egui::Context,
    codex: &Codex,
    memory: &Memory,
    lang: Lang,
    state: &mut CodexState,
) -> Option<String> {
    if !state.open {
        return None;
    }

    let mut open = true;
    let mut ask = None;
    let mut query = state.query.clone();
    let mut kind = state.kind;
    let mut selected = state.selected;

    egui::Window::new(i18n::t(lang, Key::CodexBook))
        .open(&mut open)
        .resizable(true)
        .default_size([620.0, 460.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(i18n::t(lang, Key::CodexSearch));
                ui.text_edit_singleline(&mut query);
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(kind.is_none(), i18n::t(lang, Key::CodexAll))
                    .clicked()
                {
                    kind = None;
                }
                for value in [
                    CodexKind::Npc,
                    CodexKind::Faction,
                    CodexKind::Location,
                    CodexKind::Item,
                    CodexKind::Holding,
                    CodexKind::Quest,
                    CodexKind::Deity,
                    CodexKind::Lore,
                ] {
                    if ui
                        .selectable_label(kind == Some(value), text::codex_kind(lang, value))
                        .clicked()
                    {
                        kind = Some(value);
                    }
                }
            });
            ui.separator();

            let needle = query.trim().to_lowercase();
            let filtered: Vec<_> = codex
                .entries()
                .iter()
                .filter(|entry| entry.revealed())
                .filter(|entry| kind.is_none_or(|value| entry.kind() == value))
                .filter(|entry| needle.is_empty() || entry.title().to_lowercase().contains(&needle))
                .collect();

            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(180.0);
                    egui::ScrollArea::vertical()
                        .id_salt("codex_list")
                        .max_height(340.0)
                        .show(ui, |ui| {
                            if filtered.is_empty() {
                                ui.weak(i18n::t(lang, Key::CodexEmpty));
                            }
                            for entry in &filtered {
                                if ui
                                    .selectable_label(selected == Some(entry.id()), entry.title())
                                    .clicked()
                                {
                                    selected = Some(entry.id());
                                }
                            }
                        });
                });

                ui.separator();

                ui.vertical(|ui| {
                    let entry = selected
                        .and_then(|id| filtered.iter().find(|entry| entry.id() == id).copied())
                        .or_else(|| filtered.first().copied());

                    let Some(entry) = entry else {
                        ui.weak(i18n::t(lang, Key::CodexEmpty));
                        return;
                    };

                    ui.heading(entry.title());
                    ui.weak(format!(
                        "{} · {}",
                        text::codex_kind(lang, entry.kind()),
                        entry.summary()
                    ));
                    if !entry.body().is_empty() {
                        ui.label(entry.body());
                    }

                    ui.separator();
                    ui.strong(i18n::t(lang, Key::CodexKnownFacts));
                    let mut known = 0;
                    for fact in memory.facts() {
                        if entry.known_facts().contains(&fact.id()) {
                            ui.label(fact.statement());
                            known += 1;
                        }
                    }
                    if known == 0 {
                        ui.weak(i18n::t(lang, Key::CodexUnknown));
                    }

                    ui.separator();
                    ui.label(format!(
                        "{}: {}",
                        i18n::t(lang, Key::CodexMentions),
                        entry.mentions()
                    ));

                    let first_seen = match (entry.first_seen_at(), entry.first_seen_where()) {
                        (Some(at), Some(place)) => {
                            format!("{place} · {}", at.day())
                        }
                        (Some(at), None) => at.day().to_string(),
                        _ => i18n::t(lang, Key::CodexUnknown).to_owned(),
                    };
                    ui.weak(format!(
                        "{}: {first_seen}",
                        i18n::t(lang, Key::CodexFirstSeen)
                    ));

                    ui.add_space(4.0);
                    if ui.button(i18n::t(lang, Key::CodexAsk)).clicked() {
                        ask = Some(format!(
                            "{} {}",
                            i18n::t(lang, Key::AskPrompt),
                            entry.title()
                        ));
                    }
                });
            });
        });

    state.query = query;
    state.kind = kind;
    state.selected = selected;
    state.open = open;
    ask
}
