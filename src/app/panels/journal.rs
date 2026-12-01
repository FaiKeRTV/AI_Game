//! Окно журнала: квесты, знакомые, дневник и вход в кодекс.

use eframe::egui;
use uuid::Uuid;

use crate::app::text;
use crate::domain::{GameState, NpcStatus};
use crate::i18n::{self, Key, Lang};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JournalTab {
    #[default]
    Quests,
    Npcs,
    Diary,
    Chronicle,
    Codex,
}

#[derive(Debug, Default)]
pub struct JournalState {
    pub open: bool,
    pub tab: JournalTab,
}

#[derive(Debug, PartialEq, Eq)]
pub enum JournalAction {
    /// Открыть карточку кодекса.
    OpenCodex(Uuid),
}

pub fn show(
    ctx: &egui::Context,
    state: &GameState,
    lang: Lang,
    journal: &mut JournalState,
) -> Option<JournalAction> {
    if !journal.open {
        return None;
    }

    let mut open = true;
    let mut close = false;
    let mut tab = journal.tab;
    let mut action = None;

    egui::Window::new(i18n::t(lang, Key::JournalWindow))
        .open(&mut open)
        .resizable(true)
        .default_size([560.0, 420.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (value, key) in [
                    (JournalTab::Quests, Key::JournalQuests),
                    (JournalTab::Npcs, Key::JournalNpcs),
                    (JournalTab::Diary, Key::JournalDiary),
                    (JournalTab::Chronicle, Key::JournalChronicle),
                    (JournalTab::Codex, Key::JournalCodex),
                ] {
                    if ui
                        .selectable_label(tab == value, i18n::t(lang, key))
                        .clicked()
                    {
                        tab = value;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(i18n::t(lang, Key::CloseButton)).clicked() {
                        close = true;
                    }
                });
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match tab {
                    JournalTab::Quests => quests(ui, state, lang),
                    JournalTab::Npcs => npcs(ui, state, lang),
                    JournalTab::Diary => diary(ui, state, lang),
                    JournalTab::Chronicle => chronicle(ui, state, lang),
                    JournalTab::Codex => {
                        if let Some(id) = codex_list(ui, state, lang) {
                            action = Some(JournalAction::OpenCodex(id));
                        }
                    }
                });
        });

    journal.tab = tab;
    journal.open = open && !close;
    action
}

fn quests(ui: &mut egui::Ui, state: &GameState, lang: Lang) {
    if state.journal().quests().is_empty() {
        ui.weak(i18n::t(lang, Key::NoQuests));
        return;
    }
    for quest in state.journal().quests() {
        ui.horizontal(|ui| {
            ui.strong(quest.title());
            ui.weak(text::quest_status(lang, quest.status()));
        });
        for objective in quest.objectives() {
            ui.label(format!(
                "{}: {} {}/{}",
                i18n::t(lang, Key::ObjectiveProgress),
                objective.text(),
                objective.current(),
                objective.target()
            ));
        }
        ui.separator();
    }
}

fn npcs(ui: &mut egui::Ui, state: &GameState, lang: Lang) {
    if state.journal().npcs().is_empty() {
        ui.weak(i18n::t(lang, Key::NoNpcs));
        return;
    }
    for npc in state.journal().npcs() {
        ui.horizontal(|ui| {
            ui.strong(npc.name());
            if !npc.role().is_empty() {
                ui.weak(npc.role());
            }
            ui.weak(text::attitude(lang, npc.attitude()));
            if npc.status() != NpcStatus::Жив {
                ui.weak(text::npc_status(lang, npc.status()));
            }
        });
        if let Some(location) = npc.location() {
            ui.label(location);
        }
        ui.separator();
    }
}

fn diary(ui: &mut egui::Ui, state: &GameState, lang: Lang) {
    if state.diary().is_empty() {
        ui.weak(i18n::t(lang, Key::NoDiary));
        return;
    }
    for entry in state.diary().entries().iter().rev() {
        let at = entry.at();
        ui.horizontal(|ui| {
            ui.weak(format!(
                "{} {} · {:02}:{:02}",
                i18n::t(lang, Key::StatusDay),
                at.day(),
                at.hour(),
                at.minute()
            ));
            ui.strong(entry.title());
        });
        ui.label(entry.text());
        ui.separator();
    }
}

fn chronicle(ui: &mut egui::Ui, state: &GameState, lang: Lang) {
    if state.chronicle().is_empty() {
        ui.weak(i18n::t(lang, Key::NoChronicle));
        return;
    }
    for chapter in state.chronicle().chapters().iter().rev() {
        ui.horizontal(|ui| {
            ui.weak(format!(
                "{} {}",
                i18n::t(lang, Key::StatusDay),
                chapter.from().day()
            ));
            ui.strong(chapter.title());
        });
        if !chapter.location().is_empty() {
            ui.weak(chapter.location());
        }
        ui.label(chapter.summary());
        ui.separator();
    }
}

fn codex_list(ui: &mut egui::Ui, state: &GameState, lang: Lang) -> Option<Uuid> {
    let entries: Vec<_> = state
        .codex()
        .entries()
        .iter()
        .filter(|entry| entry.revealed())
        .collect();
    if entries.is_empty() {
        ui.weak(i18n::t(lang, Key::CodexEmpty));
        return None;
    }

    let mut clicked = None;
    for entry in entries {
        if ui.button(entry.title()).clicked() {
            clicked = Some(entry.id());
        }
        ui.weak(text::codex_kind(lang, entry.kind()));
    }
    clicked
}
