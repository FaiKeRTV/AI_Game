//! Корневое приложение egui: раскладка панелей, Мастер и бой.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use uuid::Uuid;

use crate::ai::{AiConfig, FakeMaster, GameMaster, TurnContext};
use crate::app::autosave::Autosave;
use crate::app::demo;
use crate::app::log::NarrativeLog;
use crate::app::panels::codex::CodexState;
use crate::app::panels::input::{InputAction, InputState};
use crate::app::panels::journal::{JournalAction, JournalState, JournalTab};
use crate::app::panels::{
    character, codex, combat, input, inventory, journal, narrative, status_bar, time_panel,
};
use crate::app::session::Session;
use crate::app::theme;
use crate::app::toast::Toasts;
use crate::domain::patch::StatePatch;
use crate::domain::{CombatIntent, GameState, Side};
use crate::i18n::{self, Key, Lang};
use crate::persistence::AppPaths;
use crate::rules::codex_match::MatchOptions;

/// Сколько игрового времени стоит один ход.
const TURN_MINUTES: u64 = 10;

pub struct AiGameApp {
    lang: Lang,
    state: GameState,
    config: AiConfig,
    toasts: Toasts,
    log: NarrativeLog,
    input: InputState,
    journal: JournalState,
    codex: CodexState,
    session: Session,
    suggestions: Vec<String>,
    autosave: Autosave,
    seen_combat_events: usize,
}

impl AiGameApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);

        let lang = Lang::Ru;
        let config = AiConfig::default();
        let paths = AppPaths::discover();
        if let Err(error) = paths.ensure() {
            tracing::warn!(%error, "каталоги приложения не созданы");
        }
        let autosave = Autosave::fs(&paths);

        let restored = autosave.load();
        let (state, log, suggestions) = match restored {
            Some(state) => {
                let mut log = NarrativeLog::default();
                log.push_note(i18n::t(lang, Key::Continue));
                (state, log, Vec::new())
            }
            None => {
                let state = demo::demo_state();
                let mut log = NarrativeLog::default();
                let spans = state
                    .codex()
                    .find_spans(demo::INTRO, &MatchOptions::default());
                log.push_master(demo::INTRO, spans);
                (state, log, demo::suggestions())
            }
        };

        let mut toasts = Toasts::default();
        toasts.push(i18n::t(lang, Key::ToastReady));
        if !config.is_ready() {
            toasts.push(i18n::t(lang, Key::ToastConfigMissing));
        }

        Self {
            lang,
            state,
            config,
            toasts,
            log,
            input: InputState::default(),
            journal: JournalState::default(),
            codex: CodexState::default(),
            session: Session::new(Arc::new(FakeMaster::default()) as Arc<dyn GameMaster>),
            suggestions,
            autosave,
            seen_combat_events: 0,
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.heading(i18n::t(self.lang, Key::AppTitle));
            ui.label(i18n::t(self.lang, Key::AppSubtitle));
            ui.separator();
            ui.weak(format!(
                "{}: {}",
                i18n::t(self.lang, Key::Settings),
                self.config.model
            ));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(i18n::t(self.lang, Key::Language));
                if ui
                    .selectable_label(self.lang == Lang::En, i18n::t(Lang::En, Key::LanguageEn))
                    .clicked()
                {
                    self.lang = Lang::En;
                }
                if ui
                    .selectable_label(self.lang == Lang::Ru, i18n::t(Lang::Ru, Key::LanguageRu))
                    .clicked()
                {
                    self.lang = Lang::Ru;
                }
                ui.separator();
                if ui.button(i18n::t(self.lang, Key::NewGame)).clicked() {
                    self.start_new_game();
                }
            });
        });
        ui.add_space(4.0);
    }

    /// Заново запускает демо-кампанию и перезаписывает автосохранение.
    fn start_new_game(&mut self) {
        self.state = demo::demo_state();
        self.log = NarrativeLog::default();
        let spans = self
            .state
            .codex()
            .find_spans(demo::INTRO, &MatchOptions::default());
        self.log.push_master(demo::INTRO, spans);
        self.suggestions = demo::suggestions();
        self.seen_combat_events = 0;
        self.journal.open = false;
        self.codex.open = false;
        self.input.focus();
        self.autosave_now();
    }

    /// Опрашивает Мастера и переносит ответ в ленту.
    fn pump_session(&mut self, ctx: &egui::Context) {
        if !self.session.is_waiting() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(50));

        let Some(result) = self.session.poll() else {
            return;
        };
        match result {
            Ok(reply) => {
                let spans = self
                    .state
                    .codex()
                    .find_spans(&reply.narrative, &MatchOptions::default());
                self.log.push_master(reply.narrative, spans);
                self.suggestions = reply.suggested_actions;
                self.input.focus();
                self.autosave_now();
            }
            Err(error) => {
                self.log
                    .push_note(format!("{}: {error}", i18n::t(self.lang, Key::MasterError)));
                self.toasts.push(i18n::t(self.lang, Key::MasterError));
            }
        }
    }

    /// Отыгрывает очередь врагов по фолбэку, пока не вернётся ход игрока.
    fn pump_combat(&mut self, ctx: &egui::Context) {
        let enemy_turn = self.state.encounter().is_some_and(|encounter| {
            !encounter.is_finished()
                && encounter
                    .current()
                    .is_some_and(|combatant| combatant.side() == Side::Враг)
        });
        if !enemy_turn {
            return;
        }

        ctx.request_repaint_after(Duration::from_millis(120));
        self.apply_patch(StatePatch {
            combat_auto: true,
            ..StatePatch::default()
        });
        self.sync_combat_log();
    }

    fn submit(&mut self, ctx: &egui::Context, action: String) {
        let action = action.trim().to_owned();
        if action.is_empty() || self.session.is_waiting() {
            return;
        }

        self.log.push_player(action.clone());
        self.suggestions.clear();

        self.apply_patch(StatePatch {
            time_advance_minutes: Some(TURN_MINUTES),
            ..StatePatch::default()
        });

        let context = turn_context(&self.state, action, self.lang);
        if self.session.request(context) {
            ctx.request_repaint();
        }
    }

    fn apply_combat(&mut self, intent: CombatIntent) {
        self.apply_patch(StatePatch {
            combat_intent: Some(intent),
            ..StatePatch::default()
        });
        self.sync_combat_log();
    }

    fn apply_patch(&mut self, patch: StatePatch) {
        match self.state.apply(patch) {
            Ok(events) => {
                for event in &events {
                    self.log.push_system(self.lang, event);
                }
                self.autosave_now();
            }
            Err(rejects) => {
                for reject in rejects {
                    self.log.push_note(reject.to_string());
                }
            }
        }
    }

    /// Дописывает в ленту новые боевые события; имена берутся из бойцов.
    fn sync_combat_log(&mut self) {
        let Some(encounter) = self.state.encounter() else {
            self.seen_combat_events = 0;
            return;
        };
        let events = encounter.log();
        if events.len() < self.seen_combat_events {
            self.seen_combat_events = 0;
        }
        if events.len() == self.seen_combat_events {
            return;
        }

        let names: Vec<(Uuid, String)> = encounter
            .combatants()
            .iter()
            .map(|combatant| (combatant.id(), combatant.name().to_owned()))
            .collect();
        let name_of = |id: Uuid| {
            names
                .iter()
                .find(|(combatant, _)| *combatant == id)
                .map(|(_, name)| name.clone())
                .unwrap_or_default()
        };

        for event in &events[self.seen_combat_events..] {
            self.log.push_combat(self.lang, event, &name_of);
        }
        self.seen_combat_events = events.len();
    }

    fn autosave_now(&mut self) {
        if self.autosave.save(&self.state).is_err() {
            self.toasts.push(i18n::t(self.lang, Key::ToastSaveFailed));
        }
    }

    fn journal_and_codex(&mut self, ctx: &egui::Context) {
        if let Some(action) = journal::show(ctx, &self.state, self.lang, &mut self.journal) {
            match action {
                JournalAction::OpenCodex(id) => {
                    self.codex.open_entry(id);
                    self.journal.open = false;
                }
            }
        }

        let codex_was_open = self.codex.open;
        if let Some(ask) = codex::show(
            ctx,
            self.state.codex(),
            self.state.memory(),
            self.lang,
            &mut self.codex,
        ) {
            self.input.insert(ask);
        }
        if codex_was_open && !self.codex.open {
            self.input.focus();
        }
    }
}

/// Снимок для Мастера: локация, действие, факты и язык контента.
fn turn_context(state: &GameState, action: String, _ui_lang: Lang) -> TurnContext {
    TurnContext {
        location: state.location().to_owned(),
        action,
        facts: state
            .memory()
            .active()
            .map(|fact| fact.statement().to_owned())
            .collect(),
        // Контент мира живёт на своём языке и не переключается вместе с UI.
        lang: Lang::Ru,
    }
}

impl eframe::App for AiGameApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.toasts.tick();
        self.pump_session(ctx);
        self.pump_combat(ctx);

        egui::TopBottomPanel::top("header").show(ctx, |ui| self.header(ui));

        let mut open_journal = false;
        egui::TopBottomPanel::top("status_bar").show(ctx, |ui| {
            open_journal = status_bar::show(ui, &self.state, self.lang);
        });
        if open_journal {
            self.journal.open = true;
            self.journal.tab = JournalTab::Quests;
        }

        egui::TopBottomPanel::bottom("toasts").show(ctx, |ui| {
            for text in self.toasts.iter() {
                ui.label(text);
            }
        });

        let mut input_action = None;
        egui::TopBottomPanel::bottom("input").show(ctx, |ui| {
            input_action = input::show(
                ui,
                &mut self.input,
                self.lang,
                self.session.state(),
                &self.suggestions,
            );
        });
        match input_action {
            Some(InputAction::Submit(text)) => self.submit(ctx, text),
            Some(InputAction::Retry) => {
                if let Some(action) = self.session.state().action().map(str::to_owned) {
                    self.submit(ctx, action);
                }
            }
            None => {}
        }

        if self.state.encounter().is_some() {
            egui::TopBottomPanel::bottom("combat")
                .resizable(true)
                .default_height(340.0)
                .show(ctx, |ui| {
                    let intent = combat::show(ui, &self.state, self.lang);
                    if let Some(intent) = intent {
                        self.apply_combat(intent);
                    }
                });
        }

        egui::SidePanel::left("left_panel")
            .default_width(200.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    character::show(ui, &self.state, self.lang);
                    ui.separator();
                    time_panel::show(ui, &self.state, self.lang);
                });
            });

        egui::SidePanel::right("right_panel")
            .default_width(230.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    inventory::show(ui, &self.state, self.lang);
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(id) = narrative::show(ui, &self.log, self.state.codex(), self.lang) {
                self.codex.open_entry(id);
            }
        });

        self.journal_and_codex(ctx);

        if !self.toasts.is_empty() || self.session.is_waiting() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::text;

    #[test]
    fn demo_state_is_valid() {
        let state = demo::demo_state();
        assert_eq!(state.character().name(), "Кейл из Тарна");
        assert_eq!(state.inventory().gold(), 12);
    }

    #[test]
    fn turn_context_collects_facts_and_location() {
        let state = demo::demo_state();
        let context = turn_context(&state, "Осмотреться".to_owned(), Lang::En);
        assert_eq!(context.action, "Осмотреться");
        assert_eq!(context.location, state.location());
        assert!(!context.facts.is_empty(), "факты попадают в контекст");
        assert_eq!(context.lang, Lang::Ru, "контент мира не переводится");
    }

    #[test]
    fn suggestions_are_inserted_not_sent() {
        let mut input = InputState::default();
        assert_eq!(input.text(), "");
        input.insert("Осмотреть таверну");
        assert_eq!(input.text(), "Осмотреть таверну");
    }

    #[test]
    fn markers_are_built_for_intro() {
        let state = demo::demo_state();
        let spans = state
            .codex()
            .find_spans(demo::INTRO, &MatchOptions::default());
        assert!(spans.len() >= 2);
        assert!(
            spans
                .iter()
                .all(|span| demo::INTRO.is_char_boundary(span.start))
        );
    }

    #[test]
    fn panels_render_a_frame() {
        use crate::app::session::SessionState;

        let state = demo::demo_state();
        let log = NarrativeLog::default();
        let ctx = egui::Context::default();
        let mut journal = JournalState {
            open: true,
            tab: JournalTab::Quests,
        };
        let mut codex_state = CodexState {
            open: true,
            ..CodexState::default()
        };
        let mut input = InputState::default();

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                character::show(ui, &state, Lang::Ru);
                time_panel::show(ui, &state, Lang::Ru);
                inventory::show(ui, &state, Lang::Ru);
                let _ = status_bar::show(ui, &state, Lang::Ru);
                let _ = narrative::show(ui, &log, state.codex(), Lang::Ru);
                let _ = combat::show(ui, &state, Lang::Ru);
                let _ = input::show(ui, &mut input, Lang::Ru, &SessionState::Idle, &[]);
            });
            let _ = journal::show(ctx, &state, Lang::Ru, &mut journal);
            let _ = codex::show(
                ctx,
                state.codex(),
                state.memory(),
                Lang::Ru,
                &mut codex_state,
            );
        });
    }

    #[test]
    fn system_events_are_localized_in_log() {
        let event = crate::domain::SystemEvent::CombatStarted { enemies: 2 };
        assert_ne!(
            text::system_event(Lang::Ru, &event),
            text::system_event(Lang::En, &event)
        );
    }
}
