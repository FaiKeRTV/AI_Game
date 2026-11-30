//! Корневое приложение egui: раскладка панелей, Мастер, новая игра и бой.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui;
use uuid::Uuid;

use crate::ai::{
    AiConfig, AiError, DiceRequest, FakeMaster, GameMaster, OpenAiClient, OpenAiMaster,
    TurnContext, WorldDraft, build_context,
};
use crate::app::autosave::Autosave;
use crate::app::demo;
use crate::app::log::NarrativeLog;
use crate::app::panels::codex::CodexState;
use crate::app::panels::input::{InputAction, InputState};
use crate::app::panels::journal::{JournalAction, JournalState, JournalTab};
use crate::app::panels::new_game::{NewGameAction, NewGameState};
use crate::app::panels::settings::{SettingsAction, SettingsState};
use crate::app::panels::{
    character, codex, combat, input, inventory, journal, narrative, new_game, settings, status_bar,
    time_panel,
};
use crate::app::session::Session;
use crate::app::theme;
use crate::app::toast::Toasts;
use crate::domain::patch::StatePatch;
use crate::domain::{
    Character, CombatIntent, GameState, Inventory, PatchReject, Side, SystemEvent,
};
use crate::i18n::{self, Key, Lang};
use crate::persistence::AppPaths;
use crate::rules::checks;
use crate::rules::codex_match::MatchOptions;

/// Сколько игрового времени стоит один ход.
const TURN_MINUTES: u64 = 10;
/// Сколько последних ходов держать в контексте.
const RECENT_LIMIT: usize = 12;

pub struct AiGameApp {
    lang: Lang,
    state: GameState,
    config: AiConfig,
    config_path: PathBuf,
    master: Arc<dyn GameMaster>,
    toasts: Toasts,
    log: NarrativeLog,
    input: InputState,
    journal: JournalState,
    codex: CodexState,
    session: Session,
    world_rx: Option<Receiver<Result<WorldDraft, AiError>>>,
    new_game: NewGameState,
    settings: SettingsState,
    suggestions: Vec<String>,
    autosave: Autosave,
    seen_combat_events: usize,
    recent_turns: Vec<String>,
    pending_fact_ids: Vec<Uuid>,
}

impl AiGameApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);

        let lang = Lang::Ru;
        let paths = AppPaths::discover();
        if let Err(error) = paths.ensure() {
            tracing::warn!(%error, "каталоги приложения не созданы");
        }

        let config_path = paths.config_dir().join("ai.json");
        let config = AiConfig::load(&config_path);
        let master = build_master(&config);
        let autosave = Autosave::fs(&paths);

        let restored = autosave.load();
        let (state, log, suggestions) = match restored {
            Some(state) => {
                let mut log = NarrativeLog::default();
                log.push_note(i18n::t(lang, Key::Continue));
                (state, log, Vec::new())
            }
            None => demo_start(),
        };

        let mut toasts = Toasts::default();
        toasts.push(i18n::t(lang, Key::ToastReady));
        if !config.is_ready() {
            toasts.push(i18n::t(lang, Key::ToastConfigMissing));
        }

        Self {
            lang,
            state,
            settings: SettingsState::new(config.clone()),
            config,
            config_path,
            master: Arc::clone(&master),
            toasts,
            log,
            input: InputState::default(),
            journal: JournalState::default(),
            codex: CodexState::default(),
            session: Session::new(master),
            world_rx: None,
            new_game: NewGameState::default(),
            suggestions,
            autosave,
            seen_combat_events: 0,
            recent_turns: Vec::new(),
            pending_fact_ids: Vec::new(),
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
                    self.new_game.open = true;
                }
                if ui.button(i18n::t(self.lang, Key::Settings)).clicked() {
                    self.settings.open_with(&self.config);
                }
            });
        });
        ui.add_space(4.0);
    }

    /// Заново запускает демо-кампанию и перезаписывает автосохранение.
    fn start_demo(&mut self) {
        let (state, log, suggestions) = demo_start();
        self.state = state;
        self.log = log;
        self.suggestions = suggestions;
        self.recent_turns.clear();
        self.pending_fact_ids.clear();
        self.seen_combat_events = 0;
        self.journal.open = false;
        self.codex.open = false;
        self.new_game.open = false;
        self.input.focus();
        self.autosave_now();
    }

    /// Создаёт кампанию из черновика мира, который вернул Мастер.
    fn start_from_draft(&mut self, draft: WorldDraft) {
        let (state, applied, headline) = state_from_draft(draft);

        let mut log = NarrativeLog::default();
        match applied {
            Ok(events) => {
                for event in &events {
                    log.push_system(self.lang, event);
                }
            }
            Err(rejects) => {
                for reject in rejects {
                    log.push_note(reject.to_string());
                }
            }
        }
        log.push_master(headline, Vec::new());

        self.state = state;
        self.log = log;
        self.suggestions.clear();
        self.recent_turns.clear();
        self.pending_fact_ids.clear();
        self.seen_combat_events = 0;
        self.journal.open = false;
        self.codex.open = false;
        self.new_game.open = false;
        self.new_game.busy = false;
        self.input.focus();
        self.autosave_now();
    }

    /// Опрашивает Мастера и переносит ответ в ленту и состояние.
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

                if let Some(patch) = reply.patch {
                    self.apply_patch(patch);
                }
                for request in &reply.dice_requests {
                    self.roll_dice(request);
                }

                for id in std::mem::take(&mut self.pending_fact_ids) {
                    self.state.memory_mut().touch(id);
                }
                self.autosave_now();
            }
            Err(error) => {
                self.log
                    .push_note(format!("{}: {error}", i18n::t(self.lang, Key::MasterError)));
                self.toasts.push(i18n::t(self.lang, Key::MasterError));
            }
        }
    }

    /// Бросок проверки: кубы бросает движок, не модель.
    fn roll_dice(&mut self, request: &DiceRequest) {
        let modifier = self.state.character().modifier(request.ability);
        let result = checks::roll_check(self.state.rng_mut(), modifier, request.dc);
        let verdict = if result.success() {
            i18n::t(self.lang, Key::DiceSuccess)
        } else {
            i18n::t(self.lang, Key::DiceFailure)
        };
        self.log.push_note(format!(
            "{}: {} · d20={} {:+} = {} vs DC {} · {}",
            i18n::t(self.lang, Key::DiceCheck),
            request.reason,
            result.roll,
            result.modifier,
            result.total,
            result.dc,
            verdict
        ));
        self.push_recent(format!("{}: {}", request.reason, verdict));
    }

    /// Генерация мира идёт в фоне: окно не замирает.
    fn pump_world(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.world_rx.as_ref() else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(50));

        let received = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.world_rx = None;
                self.new_game.busy = false;
                return;
            }
        };
        self.world_rx = None;
        self.new_game.busy = false;

        match received {
            Ok(draft) => self.start_from_draft(draft),
            Err(error) => {
                self.log.push_note(format!(
                    "{}: {error}",
                    i18n::t(self.lang, Key::ToastWorldFailed)
                ));
                self.toasts.push(i18n::t(self.lang, Key::ToastWorldFailed));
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
        self.push_recent(action.clone());

        self.apply_patch(StatePatch {
            time_advance_minutes: Some(TURN_MINUTES),
            ..StatePatch::default()
        });

        let built = build_context(
            &self.state,
            &self.recent_turns,
            self.config.context_budget_chars,
        );
        self.pending_fact_ids = built.fact_ids;

        if self
            .session
            .request(turn_context(&self.state, action, built.text))
        {
            ctx.request_repaint();
        }
    }

    fn push_recent(&mut self, line: String) {
        self.recent_turns.push(line);
        if self.recent_turns.len() > RECENT_LIMIT {
            self.recent_turns.remove(0);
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

    fn windows(&mut self, ctx: &egui::Context) {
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

        if let Some(action) = new_game::show(ctx, self.lang, &mut self.new_game) {
            match action {
                NewGameAction::Generate(request) => {
                    self.world_rx = Some(Session::spawn_world(Arc::clone(&self.master), request));
                    self.new_game.busy = true;
                }
                NewGameAction::Demo => self.start_demo(),
                NewGameAction::Cancel => self.new_game.open = false,
            }
        }

        if let Some(SettingsAction::Save(config)) =
            settings::show(ctx, self.lang, &mut self.settings)
        {
            self.config = config;
            if self.config.save(&self.config_path).is_err() {
                self.toasts.push(i18n::t(self.lang, Key::ToastSaveFailed));
            } else {
                self.toasts
                    .push(i18n::t(self.lang, Key::ToastSettingsSaved));
            }
            self.master = build_master(&self.config);
            self.session = Session::new(Arc::clone(&self.master));
        }
    }
}

impl eframe::App for AiGameApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.toasts.tick();
        self.pump_session(ctx);
        self.pump_world(ctx);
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

        self.windows(ctx);

        if !self.toasts.is_empty()
            || self.session.is_waiting()
            || self.world_rx.is_some()
            || self.state.encounter().is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}

/// Мастер по конфигу: настоящий, если есть ключ или локальный сервер.
fn build_master(config: &AiConfig) -> Arc<dyn GameMaster> {
    if !config.is_ready() {
        return Arc::new(FakeMaster::default());
    }
    match OpenAiClient::new(config.clone()) {
        Ok(client) => Arc::new(OpenAiMaster::new(Arc::new(client), config.clone())),
        Err(error) => {
            tracing::warn!(%error, "клиент ИИ не создан, используется фейковый Мастер");
            Arc::new(FakeMaster::default())
        }
    }
}

/// Снимок для Мастера: локация, действие, факты и готовый контекст.
fn turn_context(state: &GameState, action: String, context: String) -> TurnContext {
    TurnContext {
        location: state.location().to_owned(),
        action,
        facts: state
            .memory()
            .active()
            .map(|fact| fact.statement().to_owned())
            .collect(),
        context,
        // Контент мира живёт на своём языке и не переключается вместе с UI.
        lang: Lang::Ru,
    }
}

/// Собирает кампанию из черновика: герой, инвентарь и стартовый патч.
fn state_from_draft(
    draft: WorldDraft,
) -> (
    GameState,
    Result<Vec<SystemEvent>, Vec<PatchReject>>,
    String,
) {
    let WorldDraft {
        name,
        premise,
        location,
        hero_name,
        stats,
        max_hp,
        ac,
        gold,
        items,
        npcs,
        quests,
        facts,
    } = draft;

    let hero = Character::new(hero_name, stats, max_hp, ac)
        .or_else(|_| Character::new("Странник", [12; 6], 30, 12))
        .expect("запасной герой всегда валиден");
    let mut inventory = Inventory::new(60.0);
    inventory.earn(gold);

    let mut state = GameState::new(hero, inventory).with_seed(11);
    let patch = StatePatch {
        location: Some(location),
        add_items: items,
        add_npcs: npcs,
        quests_add: quests,
        memory_add: facts,
        ..StatePatch::default()
    };
    let applied = state.apply(patch);
    (state, applied, format!("{name}. {premise}"))
}

fn demo_start() -> (GameState, NarrativeLog, Vec<String>) {
    let state = demo::demo_state();
    let mut log = NarrativeLog::default();
    let spans = state
        .codex()
        .find_spans(demo::INTRO, &MatchOptions::default());
    log.push_master(demo::INTRO, spans);
    (state, log, demo::suggestions())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::WorldRequest;
    use crate::app::session::SessionState;
    use crate::app::text;
    use crate::domain::journal::QuestStatus;

    #[test]
    fn demo_state_is_valid() {
        let state = demo::demo_state();
        assert_eq!(state.character().name(), "Кейл из Тарна");
        assert_eq!(state.inventory().gold(), 12);
    }

    #[test]
    fn turn_context_collects_facts_and_context() {
        let state = demo::demo_state();
        let context = turn_context(
            &state,
            "Осмотреться".to_owned(),
            "готовый контекст".to_owned(),
        );
        assert_eq!(context.action, "Осмотреться");
        assert_eq!(context.location, state.location());
        assert!(!context.facts.is_empty(), "факты попадают в контекст");
        assert_eq!(context.context, "готовый контекст");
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
    fn system_events_are_localized_in_log() {
        let event = SystemEvent::CombatStarted { enemies: 2 };
        assert_ne!(
            text::system_event(Lang::Ru, &event),
            text::system_event(Lang::En, &event)
        );
    }

    #[test]
    fn draft_builds_a_playable_campaign() {
        let master = FakeMaster::default();
        let draft = master
            .new_world(&WorldRequest {
                genre: "тёмное фэнтези".to_owned(),
                era: "средневековье".to_owned(),
                tone: "суровый".to_owned(),
                content_lang: Lang::Ru,
            })
            .expect("мир создан");

        let (state, applied, headline) = state_from_draft(draft);
        assert!(applied.is_ok(), "стартовый патч валиден");
        assert!(headline.contains("тёмное фэнтези"));
        assert_eq!(state.journal().npcs().len(), 3);
        assert_eq!(state.journal().quests().len(), 2);
        assert_eq!(state.journal().quests()[0].status(), QuestStatus::Активен);
        assert_eq!(state.character().name(), "Кейл из Тарна");
        assert_eq!(state.inventory().gold(), 12);
        assert!(
            state.codex().entry("Дорн").is_some(),
            "NPC попадает в кодекс"
        );
    }

    #[test]
    fn unconfigured_settings_use_fake_master() {
        let master = build_master(&AiConfig::default());
        let reply = master
            .take_turn(&TurnContext {
                action: "Осмотреться".to_owned(),
                ..TurnContext::default()
            })
            .expect("фейковый Мастер отвечает");
        assert!(reply.narrative.contains("Фейковый Мастер"));
    }

    #[test]
    fn panels_render_a_frame() {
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
        let mut new_game_state = NewGameState {
            open: true,
            genre: "тёмное фэнтези".to_owned(),
            ..NewGameState::default()
        };
        let mut settings_state = SettingsState::new(AiConfig::default());
        settings_state.open_with(&AiConfig::default());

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
            let _ = new_game::show(ctx, Lang::Ru, &mut new_game_state);
            let _ = settings::show(ctx, Lang::Ru, &mut settings_state);
        });
    }
}
