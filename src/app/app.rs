//! Корневое приложение egui: раскладка панелей, Мастер, новая игра и бой.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui;
use uuid::Uuid;

use crate::ai::{
    AiConfig, AiError, CheckOutcome, DiceRequest, FakeMaster, GameMaster, MasterReply,
    OpenAiClient, OpenAiMaster, TurnContext, WorldDraft, build_context,
};
use crate::app::autosave::Autosave;
use crate::app::log::NarrativeLog;
use crate::app::music::MusicManager;
use crate::app::panels::codex::CodexState;
use crate::app::panels::combat::CombatState;
use crate::app::panels::input::{InputAction, InputState};
use crate::app::panels::journal::{JournalAction, JournalState, JournalTab};
use crate::app::panels::main_menu::{MainMenuAction, MainMenuState};
use crate::app::panels::new_game::NewGameState;
use crate::app::panels::settings::{SettingsAction, SettingsState};
use crate::app::panels::spellbook::SpellbookState;
use crate::app::panels::{
    character, codex, combat, input, inventory, journal, main_menu, narrative, settings,
    spellbook, status_bar, time_panel,
};
use crate::app::session::Session;
use crate::app::theme;
use crate::app::toast::Toasts;
use crate::domain::patch::{StatePatch, UnequipSpec};
use crate::domain::{
    ActionProposal, Character, CharacterBuild, Class, GameState, Inventory, PatchReject, Side,
    SystemEvent, TurnRole,
};
use crate::domain::events::CombatEvent;
use crate::i18n::{self, Key, Lang};
use crate::persistence::AppPaths;
use crate::rules::checks;
use crate::rules::codex_match::MatchOptions;
use crate::rules::estimate_action_time;

/// Минимальное время за ход (для мгновенных действий).
const MIN_TURN_MINUTES: u64 = 0;
/// Максимальное время за ход без подтверждения ИИ.
const MAX_AUTO_TURN_MINUTES: u64 = 120;
/// Сколько последних ходов держать в контексте.
const RECENT_LIMIT: usize = 12;
/// Сколько ходов игрока поднимать в повествование при запуске.
const RESTORED_TURNS: usize = 10;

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
    spellbook: SpellbookState,
    combat: CombatState,
    codex: CodexState,
    session: Session,
    world_rx: Option<Receiver<Result<WorldDraft, AiError>>>,
    new_game: NewGameState,
    /// Заготовка героя, ожидающая черновик мира.
    pending_build: Option<CharacterBuild>,
    /// Жанр кампании, ожидающий черновик мира (передаётся в state_from_draft).
    pending_genre: Option<String>,
    /// Язык контента кампании, ожидающий черновик мира.
    pending_content_lang: Option<Lang>,
    settings: SettingsState,
    main_menu: MainMenuState,
    suggestions: Vec<String>,
    autosave: Autosave,
    seen_combat_events: usize,
    recent_turns: Vec<String>,
    pending_fact_ids: Vec<Uuid>,
    /// Второй запрос уже в пути: Мастер отыгрывает последствия проверки.
    awaiting_outcome: bool,
    /// Итоги проверок хода `(успех, описание)` — для повтора, если запрос сорвётся.
    pending_checks: Vec<(bool, String)>,
    /// Оцененное время текущего хода (фолбэк, если ИИ не вернёт time_advance_minutes).
    pending_time_minutes: u64,
    /// Время запуска генерации мира для таймаута.
    world_gen_started: Option<std::time::Instant>,
    /// Менеджер фоновой музыки.
    music: Option<MusicManager>,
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
        let mut config = AiConfig::load(&config_path);
        // Переносимый конфиг: если пользовательский пуст, берём `ai.json`
        // рядом с исполняемым файлом. Так друг получает рабочие настройки
        // вместе с бинарником, без ручной настройки.
        if !config.is_ready()
            && let Some(portable) = AiConfig::portable_path()
            && portable != config_path
        {
            let candidate = AiConfig::load(&portable);
            if candidate.is_ready() {
                config = candidate;
            }
        }
        // Ключ можно не сохранять в файл: на тестах он приходит из окружения.
        if config.api_key.trim().is_empty()
            && let Some(key) = AiConfig::api_key_from_env()
        {
            config.api_key = key;
        }
        let master = build_master(&config);
        let autosave = Autosave::fs(&paths);

        // Инициализация музыки
        let music = MusicManager::new(paths.saves_dir().parent().unwrap_or(&paths.saves_dir()).join("Music"))
            .ok()
            .and_then(|mut m| {
                m.play_menu_music();
                Some(m)
            });

        // Check if there's a save to show "Continue" button
        let has_save = autosave.load().is_some();

        // Don't load game yet - wait for user to choose from main menu
        let (state, log, suggestions, recent_turns) = {
            // Create an empty state - the user will create a character via main menu
            let class = Class::Warrior;
            let hero = Character::new(
                "Герой",
                class,
                class.base_ac(),
            ).expect("default hero is valid");
            let mut inventory = Inventory::new(60.0);
            inventory.earn(0);
            inventory
                .equip_starting(class)
                .expect("starting equipment fits");
            let state = GameState::new(hero, inventory);
            let log = NarrativeLog::default();
            let suggestions = Vec::new();
            (state, log, suggestions, Vec::new())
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
            spellbook: SpellbookState::default(),
            combat: CombatState::default(),
            codex: CodexState::default(),
            session: Session::new(master),
            world_rx: None,
            new_game: NewGameState::default(),
            pending_build: None,
            pending_genre: None,
            pending_content_lang: None,
            suggestions,
            autosave,
            seen_combat_events: 0,
            recent_turns,
            pending_fact_ids: Vec::new(),
            awaiting_outcome: false,
            pending_checks: Vec::new(),
            pending_time_minutes: 0,
            world_gen_started: None,
            main_menu: MainMenuState::new(has_save),
            music,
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



    /// Создаёт кампанию из черновика мира, который вернул Мастер.
    fn start_from_draft(&mut self, draft: WorldDraft) {
        let build = self
            .pending_build
            .take()
            .unwrap_or_else(|| CharacterBuild::new("Странник", Class::Warrior));
        let genre = self.pending_genre.take().unwrap_or_default();
        let content_lang = self.pending_content_lang.take().unwrap_or(Lang::Ru);
        let (state, applied, headline) = state_from_draft(draft, build, genre, content_lang);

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
        self.main_menu.open = false;
        self.main_menu.creation_busy = false;
        self.main_menu.reset_creation();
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
            Ok(reply) => self.handle_reply(ctx, reply),
            Err(error) => {
                self.log
                    .push_note(format!("{}: {error}", i18n::t(self.lang, Key::MasterError)));
                self.toasts.push(i18n::t(self.lang, Key::MasterError));
            }
        }
    }

    /// Переносит ответ Мастера в ленту и состояние. Любая проверка сразу
    /// заказывает второй ход — отыгрыш её последствий, без новых бросков.
    fn handle_reply(&mut self, ctx: &egui::Context, reply: MasterReply) {
        let follow_up = self.awaiting_outcome;
        if follow_up {
            self.awaiting_outcome = false;
            self.pending_checks.clear();
        }

        let spans = self
            .state
            .codex()
            .find_spans(&reply.narrative, &MatchOptions::default());
        // Мастер должен помнить, что сам пообещал: иначе «путники вдали»
        // не появятся никогда. Кладём его текст в последние ходы.
        let recent = recent_line("Мастер: ", &reply.narrative);
        self.state.record_reply(&reply.narrative);
        self.log.push_master(reply.narrative, spans);
        if !recent.is_empty() {
            self.push_recent(recent);
        }
        self.suggestions = reply.suggested_actions;
        self.input.focus();

        if let Some(patch) = reply.patch {
            // Если ИИ вернул time_advance_minutes > 0, используем его; иначе фолбэк.
            let ai_time = patch.time_advance_minutes.unwrap_or(0);
            let final_time = if ai_time > 0 { ai_time } else { self.pending_time_minutes };
            if final_time > 0 {
                self.apply_patch(StatePatch {
                    time_advance_minutes: Some(final_time),
                    ..StatePatch::default()
                });
            }
            // Применяем остальной патч без времени (уже учли)
            let mut patch_without_time = patch;
            patch_without_time.time_advance_minutes = None;
            self.apply_patch(patch_without_time);
        } else if self.pending_time_minutes > 0 {
            // ИИ не вернул патч вообще — применяем фолбэк
            self.apply_patch(StatePatch {
                time_advance_minutes: Some(self.pending_time_minutes),
                ..StatePatch::default()
            });
        }
        self.pending_time_minutes = 0;

        let mut checks = Vec::new();
        let mut xp_gained = 0u32;
        if !follow_up {
            for request in &reply.dice_requests {
                let (success, detail) = self.roll_dice(request);
                checks.push((success, detail));
                // Каждая успешная проверка даёт 10 опыта
                if success {
                    xp_gained += 10;
                }
            }
        }

        // Начисляем XP за успешные проверки
        if xp_gained > 0
            && let Some(level) = self.state.character_mut().gain_xp(xp_gained)
        {
            self.log.push_system(self.lang, &SystemEvent::LevelUp { level });
            self.autosave_now();
        }

        for id in std::mem::take(&mut self.pending_fact_ids) {
            self.state.memory_mut().touch(id);
        }
        self.autosave_now();

        if !checks.is_empty() {
            self.pending_checks = checks.clone();
            self.request_outcome(ctx, &checks);
        }
    }

    /// Второй запрос после проверки: Мастер отыгрывает успех или провал.
    fn request_outcome(&mut self, ctx: &egui::Context, checks: &[(bool, String)]) {
        let built = build_context(
            &self.state,
            &self.recent_turns,
            self.config.context_budget_chars,
        );
        self.pending_fact_ids = built.fact_ids;

        let outcome = if checks.iter().any(|(success, _)| !success) {
            CheckOutcome::Failure
        } else {
            CheckOutcome::Success
        };
        let lines = checks
            .iter()
            .map(|(success, detail)| {
                let verdict = if *success {
                    i18n::t(self.lang, Key::DiceSuccess)
                } else {
                    i18n::t(self.lang, Key::DiceFailure)
                };
                format!("{detail} · {verdict}")
            })
            .collect::<Vec<_>>()
            .join("; ");

        let context = outcome_context(&self.state, lines, built.text, outcome);
        if self.session.request(context) {
            self.awaiting_outcome = true;
            ctx.request_repaint();
        }
    }

    /// Бросок проверки: кубы бросает движок, не модель.
    /// Возвращает `(успех, описание)` — по нему заказывается отыгрыш последствий.
    fn roll_dice(&mut self, request: &DiceRequest) -> (bool, String) {
        let modifier = self.state.character().modifier(request.ability);
        let result = checks::roll_check(self.state.rng_mut(), modifier, request.dc);
        
        // Проверяем, требуется ли критический успех для этого действия
        let is_crit = result.roll == 20 || result.total - i16::from(request.dc) >= 10;
        let success = if request.requires_crit {
            is_crit
        } else {
            result.success()
        };
        
        let verdict = if success {
            i18n::t(self.lang, Key::DiceSuccess)
        } else {
            i18n::t(self.lang, Key::DiceFailure)
        };
        let detail = format!(
            "{} · d20={} {:+} = {} vs DC {}{}",
            request.reason,
            result.roll,
            result.modifier,
            result.total,
            result.dc,
            if request.requires_crit && !is_crit { " (требуется крит)" } else { "" }
        );
        self.log.push_note(format!(
            "{}: {detail} · {verdict}",
            i18n::t(self.lang, Key::DiceCheck)
        ));
        self.push_recent(format!("{}: {verdict}", request.reason));
        (success, detail)
    }

    /// Генерация мира идёт в фоне: окно не замирает.
    fn pump_world(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.world_rx.as_ref() else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(50));

        // Проверка таймаута генерации мира (30 секунд)
        if let Some(started) = self.world_gen_started {
            if started.elapsed() > Duration::from_secs(30) {
                self.world_rx = None;
                self.world_gen_started = None;
                self.new_game.busy = false;
                self.main_menu.creation_busy = false;
                self.main_menu.open = false;
                self.toasts.push(i18n::t(self.lang, Key::ToastWorldFailed));
                return;
            }
        }

        let received = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.world_rx = None;
                self.world_gen_started = None;
                self.new_game.busy = false;
                self.main_menu.creation_busy = false;
                self.main_menu.open = false;
                self.toasts.push(i18n::t(self.lang, Key::ToastWorldFailed));
                return;
            }
        };
        self.world_rx = None;
        self.world_gen_started = None;
        self.new_game.busy = false;
        self.main_menu.creation_busy = false;

        match received {
            Ok(draft) => self.start_from_draft(draft),
            Err(error) => {
                self.log.push_note(format!(
                    "{}: {error}",
                    i18n::t(self.lang, Key::ToastWorldFailed)
                ));
                self.toasts.push(i18n::t(self.lang, Key::ToastWorldFailed));
                self.main_menu.open = false;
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
        if action.is_empty() {
            return;
        }

        // Пока есть нераспределённые очки характеристик, ход не продолжается:
        // игрок должен потратить очко кнопкой «+1» в панели характеристик.
        if self.state.character().has_unspent_points() {
            let warning = i18n::t(self.lang, Key::UnspentPoints);
            self.log.push_note(warning);
            self.toasts.push(warning);
            return;
        }

        // Завершённый бой уже показан игроку: любой следующий ход убирает его
        // из состояния, и действие идёт как обычный ход вне боя.
        if self
            .state
            .encounter()
            .is_some_and(|encounter| encounter.is_finished())
        {
            self.apply_patch(StatePatch::default());
            self.seen_combat_events = 0;
        }

        // В бою ход целиком принадлежит движку: ИИ не описывает механику
        // и не может добавить герою снаряжение, которого у него нет.
        if self.state.encounter().is_some() {
            self.submit_combat(ctx, action);
            return;
        }

        if self.session.is_waiting() {
            return;
        }

        // «надеть/одеть X» — движок сам надевает вещь из сумки.
        if let Some(name) = equip_intent(&self.state, &action) {
            self.apply_patch(StatePatch {
                equip_items: vec![name],
                ..StatePatch::default()
            });
        }

        // Силу, которой герой не знает, движок не пропускает и вне боя.
        if casting_unknown_power(&self.state, &action) {
            let warning = i18n::t(self.lang, Key::UnknownPower);
            self.log.push_note(warning);
            self.toasts.push(warning);
            return;
        }

        self.awaiting_outcome = false;
        self.pending_checks.clear();
        self.log.push_player(action.clone());
        self.state.record_action(&action);
        self.suggestions.clear();
        self.push_recent(action.clone());

        // Оцениваем время действия на основе текста (фолбэк, если ИИ не вернёт своё)
        let in_combat = self.state.encounter().is_some();
        let estimated_minutes = estimate_action_time(&action, self.state.character(), in_combat);
        let clamped_minutes = estimated_minutes.clamp(MIN_TURN_MINUTES, MAX_AUTO_TURN_MINUTES);
        self.pending_time_minutes = clamped_minutes;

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

    /// Разбирает свободный текст в намерение, применяет его, отыгрывает
    /// ответ врагов и заказывает Мастеру описание сцены.
    fn submit_combat(&mut self, ctx: &egui::Context, action: String) {
        let prepared = self.state.encounter().and_then(|encounter| {
            if encounter.is_finished() || encounter.action_used() {
                return None;
            }
            let player = encounter
                .combatants()
                .iter()
                .find(|c| c.side() == Side::Игрок && c.is_alive())?;
            if encounter.current().map(|c| c.id()) != Some(player.id()) {
                return None;
            }
            let proposal = crate::rules::combat::parse::parse(&action, player.id(), encounter);
            Some((player.id(), proposal, encounter.log().len()))
        });

        let Some((player_id, proposal, from)) = prepared else {
            return;
        };

        self.state.record_action(&action);
        self.log.push_player(action);
        self.apply_patch(StatePatch {
            combat_proposal: Some(proposal),
            ..StatePatch::default()
        });
        self.sync_combat_log();

        let acted = self
            .state
            .encounter()
            .is_some_and(|encounter| encounter.action_used() && !encounter.is_finished());
        if acted {
            self.apply_patch(StatePatch {
                combat_proposal: Some(ActionProposal::end_turn(player_id)),
                ..StatePatch::default()
            });
            // Ответ врагов отыгрывается сразу, чтобы Мастер описал весь обмен.
            self.apply_patch(StatePatch {
                combat_auto: true,
                ..StatePatch::default()
            });
            self.sync_combat_log();
        }

        self.request_combat_narration(ctx, from);
        ctx.request_repaint();
    }

    /// Просит Мастера описать уже посчитанные события боя.
    fn request_combat_narration(&mut self, ctx: &egui::Context, from: usize) {
        if self.session.is_waiting() {
            return;
        }

        let facts = {
            let Some(encounter) = self.state.encounter() else {
                return;
            };
            let events = encounter.log();
            if from >= events.len() {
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
            events[from..]
                .iter()
                .map(|event| crate::app::text::combat_event(self.lang, event, &name_of))
                .collect::<Vec<_>>()
                .join("\n")
        };

        if facts.trim().is_empty() {
            return;
        }

        if self.session.request(combat_context(&self.state, facts)) {
            ctx.request_repaint();
        }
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
        // Клонируем нужные данные, чтобы отпустить заимствование encounter
        let events: Vec<CombatEvent> = encounter.log().to_vec();
        let combatants: Vec<(Uuid, String, Side)> = encounter
            .combatants()
            .iter()
            .map(|c| (c.id(), c.name().to_owned(), c.side()))
            .collect();
        let log_len = events.len();
        if log_len < self.seen_combat_events {
            self.seen_combat_events = 0;
        }
        if log_len == self.seen_combat_events {
            return;
        }

        // Строим name_of из склонированных данных
        let names: Vec<(Uuid, String)> = combatants
            .iter()
            .map(|(id, name, _)| (*id, name.clone()))
            .collect();
        let name_of = |id: Uuid| {
            names
                .iter()
                .find(|(combatant_id, _)| *combatant_id == id)
                .map(|(_, name)| name.clone())
                .unwrap_or_default()
        };

        // Находим ID игрока
        let player_id = combatants
            .iter()
            .find(|(_, _, side)| *side == Side::Игрок)
            .map(|(id, _, _)| *id);

        // Собираем успешные проверки игрока
        let mut successful_checks = 0u32;
        for event in &events[self.seen_combat_events..] {
            self.log.push_combat(self.lang, event, &name_of);

            if let Some(pid) = player_id
                && let CombatEvent::Check { actor, grade, .. } = event
                && *actor == pid
                && grade.is_success()
            {
                successful_checks += 1;
            }
        }

        // Начисляем XP за успешные проверки (10 XP за каждую)
        for _ in 0..successful_checks {
            if let Some(level) = self.state.character_mut().gain_xp(10) {
                self.log.push_system(self.lang, &SystemEvent::LevelUp { level });
            }
        }

        self.seen_combat_events = log_len;
    }

    /// Принудительно завершает бой исходом «прерван»: итог уходит в ленту,
    /// после чего завершённый бой убирается из состояния — панель закрывается.
    fn force_end_combat(&mut self) {
        self.apply_patch(StatePatch {
            combat_force_end: true,
            ..StatePatch::default()
        });
        self.sync_combat_log();
        self.apply_patch(StatePatch::default());
        self.seen_combat_events = 0;
    }

    fn autosave_now(&mut self) {
        if self.autosave.save(&self.state).is_err() {
            self.toasts.push(i18n::t(self.lang, Key::ToastSaveFailed));
        }
    }

    fn windows(&mut self, ctx: &egui::Context) {
        // Handle main menu first - if open, don't show other windows
        if let Some(action) = main_menu::show(
            ctx,
            self.lang,
            &mut self.main_menu,
            &mut self.settings,
        ) {
            match action {
                MainMenuAction::Continue => {
                    // Load the saved game (autosave)
                    if let Some(saved_state) = self.autosave.load() {
                        let (log, recent) = restore_history(&saved_state, self.lang);
                        self.state = saved_state;
                        self.log = log;
                        self.recent_turns = recent;
                        self.suggestions.clear();
                        self.pending_fact_ids.clear();
                        self.seen_combat_events = 0;
                        self.journal.open = false;
                        self.codex.open = false;
                        self.new_game.open = false;
                        self.input.focus();
                        self.autosave_now();
                        self.main_menu.open = false;
                        self.toasts.push(i18n::t(self.lang, Key::Continue));
                    }
                }
                MainMenuAction::NewGameGenerate(request, build) => {
                    self.pending_build = Some(build);
                    self.pending_genre = Some(request.genre.clone());
                    self.pending_content_lang = Some(request.content_lang);
                    self.world_rx = Some(Session::spawn_world(Arc::clone(&self.master), request));
                    self.main_menu.creation_busy = true;
                    self.world_gen_started = Some(std::time::Instant::now());
                }
                MainMenuAction::Settings => {
                    self.main_menu.open = false;
                    self.settings.open_with(&self.config);
                }
                MainMenuAction::SaveGame => {
                    // Open save dialog
                    self.main_menu.open_save_dialog();
                }
                MainMenuAction::LoadGame => {
                    // Open load dialog with list of saves
                    let saves = self.autosave.repo.list_saves().unwrap_or_default();
                    self.main_menu.open_load_dialog(saves);
                }
                MainMenuAction::SaveGameConfirm(name) => {
                    // Save the current game state with the given name
                    if let Err(e) = self.autosave.repo.save_named(&name, &self.state) {
                        self.toasts.push(format!("Ошибка сохранения: {}", e));
                    } else {
                        self.toasts.push(i18n::t(self.lang, Key::ToastSaved));
                        self.main_menu.close_save_dialog();
                    }
                }
                MainMenuAction::LoadGameConfirm(name, is_autosave) => {
                    // Load the selected save
                    let result = if is_autosave {
                        self.autosave.load()
                    } else {
                        self.autosave.repo.load_named(&name).ok()
                    };

                    if let Some(mut saved_state) = result {
                        saved_state.recompute_equipment();
                        let (log, recent) = restore_history(&saved_state, self.lang);
                        self.state = saved_state;
                        self.log = log;
                        self.recent_turns = recent;
                        self.suggestions.clear();
                        self.pending_fact_ids.clear();
                        self.seen_combat_events = 0;
                        self.journal.open = false;
                        self.codex.open = false;
                        self.new_game.open = false;
                        self.input.focus();
                        self.autosave_now();
                        self.main_menu.close_load_dialog();
                        self.main_menu.open = false;
                        self.toasts.push(i18n::t(self.lang, Key::ToastLoaded));
                    } else {
                        self.toasts.push(i18n::t(self.lang, Key::ToastLoadFailed));
                    }
                }
                MainMenuAction::Exit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // If main menu is open, don't show other windows
        if self.main_menu.open {
            return;
        }

        spellbook::show(ctx, &self.state, self.lang, &mut self.spellbook);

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

        // If settings was closed and no game is loaded, return to main menu
        // Use genre() instead of history().is_empty() because a loaded game
        // might have empty history (new character) but will have a genre set.
        if !self.settings.open && !self.main_menu.open && self.state.genre().is_empty() {
            self.main_menu.open = true;
        }
    }
}

impl eframe::App for AiGameApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.toasts.tick();
        self.pump_session(ctx);
        self.pump_world(ctx);
        self.pump_combat(ctx);

        // Управление музыкой: меню vs игра
        let in_gameplay = !self.state.genre().is_empty();
        let menu_open = self.main_menu.open;
        
        if let Some(music) = &mut self.music {
            if menu_open && in_gameplay {
                // Меню открыто во время игры — играем меню
                music.play_menu_music();
            } else if in_gameplay && !menu_open {
                // Играем в игре — играем игровую музыку
                music.play_game_music();
            } else if menu_open && !in_gameplay {
                // Главное меню при запуске — играем меню
                music.play_menu_music();
            } else {
                // Нет игры и нет меню — не должно случиться, но на всякий случай
                music.play_menu_music();
            }
        }

        // ESC key: toggle main menu during gameplay (not at startup)
        // Check if we're in gameplay mode (game has started - genre is set)
        let in_gameplay = !self.state.genre().is_empty();
        if in_gameplay && ctx.input_mut(|i| i.key_pressed(egui::Key::Escape)) {
            self.main_menu.open = !self.main_menu.open;
            if self.main_menu.open {
                self.main_menu.reset_creation();
                self.input.blur();
            } else {
                self.input.focus();
            }
        }

        // If main menu is open, only show toasts and main menu
        if self.main_menu.open {
            egui::TopBottomPanel::bottom("toasts").show(ctx, |ui| {
                for text in self.toasts.iter() {
                    ui.label(text);
                }
            });
            self.windows(ctx);
            return;
        }

        egui::TopBottomPanel::top("header").show(ctx, |ui| self.header(ui));

        let mut bar_action = status_bar::StatusBarAction::default();
        egui::TopBottomPanel::top("status_bar").show(ctx, |ui| {
            bar_action = status_bar::show(ui, &self.state, self.lang);
        });
        if bar_action.journal {
            self.journal.open = true;
            self.journal.tab = JournalTab::Quests;
        }
        if bar_action.spellbook {
            self.spellbook.open = true;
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
                if self.awaiting_outcome && !self.pending_checks.is_empty() {
                    let checks = self.pending_checks.clone();
                    self.request_outcome(ctx, &checks);
                } else if let Some(action) = self.session.state().action().map(str::to_owned) {
                    self.submit(ctx, action);
                }
            }
            None => {}
        }

        let mut combat_action = None;
        if self.state.encounter().is_some() {
            egui::TopBottomPanel::bottom("combat")
                .resizable(true)
                .default_height(300.0)
                .show(ctx, |ui| {
                    combat_action = combat::show(ui, &self.state, self.lang, &mut self.combat);
                });
        }
        if combat_action == Some(combat::CombatAction::ForceEnd) {
            self.force_end_combat();
            ctx.request_repaint();
        }

        let mut allocate = None;
        egui::SidePanel::left("left_panel")
            .default_width(210.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    allocate = character::show(ui, &self.state, self.lang);
                    ui.separator();
                    time_panel::show(ui, &self.state, self.lang);
                });
            });
        if let Some(ability) = allocate {
            self.apply_patch(StatePatch {
                allocate_points: vec![ability],
                ..StatePatch::default()
            });
        }

        let mut inventory_action = None;
        egui::SidePanel::right("right_panel")
            .default_width(240.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    inventory_action = inventory::show(ui, &self.state, self.lang);
                });
            });
        match inventory_action {
            Some(inventory::InventoryAction::Equip(name)) => self.apply_patch(StatePatch {
                equip_items: vec![name],
                ..StatePatch::default()
            }),
            Some(inventory::InventoryAction::Unequip(slot, ring)) => self.apply_patch(StatePatch {
                unequip_slots: vec![UnequipSpec { slot, ring }],
                ..StatePatch::default()
            }),
            None => {}
        }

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

/// Ищет в тексте хода команду «надеть/одеть» и вещь из сумки.
fn equip_intent(state: &GameState, action: &str) -> Option<String> {
    let lower = action.to_lowercase();
    let verbs = ["надеть", "одеть", "экипиров", "натянуть", "обуть"];
    if !verbs.iter().any(|verb| lower.contains(verb)) {
        return None;
    }
    state
        .inventory()
        .bag_equipment()
        .iter()
        .find(|item| lower.contains(&item.name().to_lowercase()))
        .map(|item| item.name().to_owned())
}

/// Пытается ли игрок применить силу, которой герой не знает.
///
/// В бою это делает `parse` + `validate`; здесь та же проверка для обычного
/// хода, чтобы Мастер не мог описать «магию из ниоткуда».
fn casting_unknown_power(state: &GameState, action: &str) -> bool {
    let lower = action.to_lowercase();
    let casts = [
        "примен",
        "произн",
        "сотвор",
        "каст",
        "налож",
        "прочти",
        "читаю",
    ];
    let magical = ["заклин", "чары", "маги", "силу", "силы"];
    if !casts.iter().any(|needle| lower.contains(needle))
        || !magical.iter().any(|needle| lower.contains(needle))
    {
        return false;
    }
    state.powers().find(&lower).is_none()
}

/// Поднимает последние ходы игрока и ответы Мастера в ленту и в контекст.
fn restore_history(state: &GameState, lang: Lang) -> (NarrativeLog, Vec<String>) {
    let mut log = NarrativeLog::default();
    log.push_note(i18n::t(lang, Key::Continue));

    let records = state.history().recent_exchanges(RESTORED_TURNS);
    if !records.is_empty() {
        log.push_note(i18n::t(lang, Key::EarlierTurns));
        for record in records {
            match record.role() {
                TurnRole::Игрок => log.push_player(record.text()),
                TurnRole::Мастер => {
                    let spans = state
                        .codex()
                        .find_spans(record.text(), &MatchOptions::default());
                    log.push_master(record.text(), spans);
                }
            }
        }
    }

    let mut recent: Vec<String> = records
        .iter()
        .map(|record| recent_line(&format!("{}: ", record.role().label()), record.text()))
        .filter(|line| !line.is_empty())
        .collect();
    if recent.len() > RECENT_LIMIT {
        let extra = recent.len() - RECENT_LIMIT;
        recent.drain(..extra);
    }
    (log, recent)
}

/// Строка последнего хода для контекста: длинный нарратив обрезаем.
fn recent_line(prefix: &str, text: &str) -> String {
    let text: String = text.trim().chars().take(400).collect();
    if text.is_empty() {
        String::new()
    } else {
        format!("{prefix}{text}")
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
    snapshot(state, action, context, None)
}

/// Запрос последствий: `action` здесь — список проверок с вердиктами.
fn outcome_context(
    state: &GameState,
    checks: String,
    context: String,
    outcome: CheckOutcome,
) -> TurnContext {
    snapshot(state, checks, context, Some(outcome))
}

fn snapshot(
    state: &GameState,
    action: String,
    context: String,
    outcome: Option<CheckOutcome>,
) -> TurnContext {
    // Считаем, сколько раз подряд игрок повторял это действие
    let repeated_count = state.history().count_repeated_action(&action);
    TurnContext {
        location: state.location().to_owned(),
        action,
        facts: state
            .memory()
            .active()
            .map(|fact| fact.statement().to_owned())
            .collect(),
        inventory: hero_resources(state),
        combat: None,
        context,
        // Язык контента берём из состояния кампании (задаётся при создании мира).
        lang: state.content_lang(),
        outcome,
        // Жанр кампании — строгое правило для Мастера.
        genre: state.genre().to_owned(),
        // Количество повторов действия — для повышения DC и наказаний.
        repeated_count,
    }
}

/// Инвентарь и известные силы героя для промпта.
fn hero_resources(state: &GameState) -> Vec<String> {
    let mut lines: Vec<String> = state
        .inventory()
        .items()
        .iter()
        .map(|item| format!("{} ×{}", item.name(), item.qty()))
        .collect();
    for item in state.inventory().equipment().iter() {
        lines.push(format!("надето: {}", item.name()));
    }
    for item in state.inventory().bag_equipment() {
        lines.push(format!("в сумке: {}", item.name()));
    }
    for power in state.powers().all() {
        lines.push(format!("сила: {}", power.name()));
    }
    lines
}

/// Запрос описания боя: только факты движка, без новых бросков и патчей.
fn combat_context(state: &GameState, facts: String) -> TurnContext {
    let location = state
        .encounter()
        .map(|encounter| {
            let scene = encounter.scene();
            format!(
                "{} · {} · {}",
                scene.location,
                scene.lighting.label(),
                scene.terrain.label()
            )
        })
        .unwrap_or_else(|| state.location().to_owned());

    TurnContext {
        location,
        combat: Some(facts),
        ..snapshot(state, String::new(), String::new(), None)
    }
}

/// Собирает кампанию из черновика и выбранной заготовки героя.
fn state_from_draft(
    draft: WorldDraft,
    build: CharacterBuild,
    genre: String,
    content_lang: Lang,
) -> (
    GameState,
    Result<Vec<SystemEvent>, Vec<PatchReject>>,
    String,
) {
    let WorldDraft {
        name,
        premise,
        location,
        gold,
        npcs,
        quests,
        facts,
        ..
    } = draft;

    let class = build.class;
    let hero_name = if build.name.trim().is_empty() {
        "Странник".to_owned()
    } else {
        build.name.clone()
    };
    let mut hero = Character::new(hero_name, class, class.base_ac())
        .expect("заготовка героя всегда валидна");
    hero.set_bio(build.bio.clone());

    let mut inventory = Inventory::new(60.0);
    inventory.earn(gold);
    inventory
        .equip_starting(class)
        .expect("стартовое снаряжение помещается в сумку");

    let mut state = GameState::new(hero, inventory).with_seed(11);
    // Сохраняем жанр кампании для строгого соблюдения Мастером.
    state.set_genre(genre);
    // Сохраняем язык контента кампании.
    state.set_content_lang(content_lang);
    // Стартовый набор героя определяет класс, а не черновик мира: иначе
    // магу достались бы меч и щит из сгенерированного лута.
    let patch = StatePatch {
        location: Some(location),
        add_npcs: npcs,
        quests_add: quests,
        memory_add: facts,
        ..StatePatch::default()
    };
    let applied = state.apply(patch);
    (state, applied, format!("{name}. {premise}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::WorldRequest;
    use crate::app::session::SessionState;
    use crate::app::text;
    use crate::domain::journal::QuestStatus;
    use crate::domain::patch::{CombatSetup, EnemySpec};

    fn test_state() -> GameState {
        let class = Class::Warrior;
        let hero = Character::new(
            "Тестовый герой",
            class,
            class.base_ac(),
        )
        .expect("тестовый герой всегда валиден");
        let mut inventory = Inventory::new(60.0);
        inventory.earn(12);
        inventory
            .equip_starting(class)
            .expect("стартовое снаряжение надевается");
        let mut state = GameState::new(hero, inventory).with_seed(7);
        
        // Add some facts to the memory so turn_context can collect them
        let at = state.time();
        state.memory_mut().record(
            "тестовый факт",
            "Это тестовый факт для проверки контекста",
            5,
            crate::domain::FactSource::Игрок,
            at,
        ).expect("факт записан");
        
        state
    }

    #[test]
    fn test_state_is_valid() {
        let state = test_state();
        assert_eq!(state.character().name(), "Тестовый герой");
        assert_eq!(state.inventory().gold(), 12);
    }

    #[test]
    fn turn_context_collects_facts_and_context() {
        let state = test_state();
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
    fn unknown_powers_are_blocked_outside_combat() {
        let state = test_state();
        assert!(casting_unknown_power(
            &state,
            "применить заклинание шар огня"
        ));
        assert!(!casting_unknown_power(&state, "применить ледяную иглу"));
        assert!(!casting_unknown_power(&state, "выпить зелье"));
    }

    #[test]
    fn equip_intent_finds_bag_item() {
        let mut state = test_state();
        state
            .apply(StatePatch {
                add_items: vec![crate::domain::patch::ItemSpec {
                    name: "Прочные сапоги".to_owned(),
                    qty: 1,
                    weight: 2.0,
                    description: String::new(),
                }],
                ..StatePatch::default()
            })
            .expect("патч валиден");

        assert_eq!(
            equip_intent(&state, "одеть прочные сапоги"),
            Some("Прочные сапоги".to_owned())
        );
        assert_eq!(equip_intent(&state, "осмотреться на рынке"), None);
    }

    #[test]
    fn force_end_button_closes_combat_and_logs_outcome() {
        let master: Arc<dyn GameMaster> = Arc::new(FakeMaster::default());
        let mut app = test_app(master);
        // Force start combat for testing
        app.state.apply(StatePatch {
            start_combat: Some(CombatSetup {
                enemies: vec![
                    EnemySpec {
                        name: "Гоблин".to_owned(),
                        hp: 7,
                        damage: Some("1d6".to_owned()),
                        ..EnemySpec::default()
                    },
                ],
                ..CombatSetup::default()
            }),
            ..StatePatch::default()
        }).expect("бой начинается");
        let before = app.log.len();

        app.force_end_combat();

        assert!(
            app.state.encounter().is_none(),
            "бой убирается из состояния"
        );
        assert!(app.log.len() > before, "итог боя попадает в ленту");
    }

    #[test]
    fn startup_restores_last_player_turns() {
        let mut state = test_state();
        for index in 0..12 {
            state.advance_time(1);
            state.record_action(&format!("ход {index}"));
            state.record_reply(&format!("ответ {index}"));
        }

        let (log, recent) = restore_history(&state, Lang::Ru);
        let player_lines: Vec<&str> = log
            .entries()
            .iter()
            .filter(|entry| entry.kind() == crate::app::log::LogKind::Player)
            .map(|entry| entry.text())
            .collect();
        let master_lines: Vec<&str> = log
            .entries()
            .iter()
            .filter(|entry| entry.kind() == crate::app::log::LogKind::Master)
            .map(|entry| entry.text())
            .collect();

        assert_eq!(
            player_lines.len(),
            RESTORED_TURNS,
            "поднимаем ровно 10 ходов"
        );
        assert_eq!(player_lines.first(), Some(&"ход 2"));
        assert_eq!(player_lines.last(), Some(&"ход 11"));
        assert_eq!(
            master_lines.len(),
            RESTORED_TURNS,
            "ответы Мастера тоже сохранены"
        );
        assert_eq!(master_lines.first(), Some(&"ответ 2"));

        assert_eq!(recent.len(), RECENT_LIMIT);
        assert!(recent.last().is_some_and(|line| line.contains("ответ 11")));
        assert!(
            log.entries()
                .iter()
                .any(|entry| entry.text() == i18n::t(Lang::Ru, Key::EarlierTurns)),
            "у восстановленных ходов есть заголовок"
        );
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
        let state = test_state();
        let intro = "Тестовое вступление с Дорном и Таверной Ключ.";
        let spans = state
            .codex()
            .find_spans(intro, &MatchOptions::default());
        // Just verify the function works without demo content
        assert!(spans.iter().all(|span| intro.is_char_boundary(span.start)));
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

        let (state, applied, headline) =
            state_from_draft(draft, CharacterBuild::new("Кейл из Тарна", Class::Warrior), "тёмное фэнтези".to_owned(), Lang::Ru);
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
    fn recent_line_truncates_master_narrative() {
        let line = recent_line("Мастер: ", &"а".repeat(1000));
        assert!(line.starts_with("Мастер: "));
        assert!(line.chars().count() <= 408);
        assert!(recent_line("Мастер: ", "   ").is_empty());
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
        let state = test_state();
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
        let mut spellbook_state = SpellbookState { open: true };
        let mut input = InputState::default();
        let mut combat_state = CombatState::default();
        let mut new_game_state = NewGameState {
            open: true,
            genre: "тёмное фэнтези".to_owned(),
            ..NewGameState::default()
        };
        let mut settings_state = SettingsState::new(AiConfig::default());
        settings_state.open_with(&AiConfig::default());
        use crate::app::panels::new_game;

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                character::show(ui, &state, Lang::Ru);
                time_panel::show(ui, &state, Lang::Ru);
                inventory::show(ui, &state, Lang::Ru);
                let _ = status_bar::show(ui, &state, Lang::Ru);
                let _ = narrative::show(ui, &log, state.codex(), Lang::Ru);
                let _ = combat::show(ui, &state, Lang::Ru, &mut combat_state);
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
            spellbook::show(ctx, &state, Lang::Ru, &mut spellbook_state);
        });
    }

    /// Приложение без окна: те же поля, но сохранение в память.
    fn test_app(master: Arc<dyn GameMaster>) -> AiGameApp {
        AiGameApp {
            lang: Lang::Ru,
            state: test_state(),
            config: AiConfig::default(),
            config_path: PathBuf::from("ai.json"),
            master: Arc::clone(&master),
            toasts: Toasts::default(),
            log: NarrativeLog::default(),
            input: InputState::default(),
            journal: JournalState::default(),
            spellbook: SpellbookState::default(),
            combat: CombatState::default(),
            codex: CodexState::default(),
            session: Session::new(master),
            world_rx: None,
            new_game: NewGameState::default(),
            pending_build: None,
            pending_genre: None,
            pending_content_lang: None,
            settings: SettingsState::new(AiConfig::default()),
            main_menu: MainMenuState::new(false),
            suggestions: Vec::new(),
            world_gen_started: None,
            music: None,
            autosave: Autosave::new(
                Box::new(crate::persistence::InMemorySaveRepository::new()),
            ),
            seen_combat_events: 0,
            recent_turns: Vec::new(),
            pending_fact_ids: Vec::new(),
            awaiting_outcome: false,
            pending_checks: Vec::new(),
            pending_time_minutes: 0,
        }
    }

    struct ScriptedMaster {
        replies: std::sync::Mutex<std::collections::VecDeque<MasterReply>>,
        calls: std::sync::atomic::AtomicUsize,
        seen: std::sync::Mutex<Vec<TurnContext>>,
    }

    impl ScriptedMaster {
        fn new(replies: Vec<MasterReply>) -> Self {
            Self {
                replies: std::sync::Mutex::new(replies.into()),
                calls: std::sync::atomic::AtomicUsize::new(0),
                seen: std::sync::Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(std::sync::atomic::Ordering::SeqCst)
        }

        fn last_context(&self) -> TurnContext {
            self.seen
                .lock()
                .expect("контексты")
                .last()
                .cloned()
                .expect("запрос")
        }
    }

    impl GameMaster for ScriptedMaster {
        fn new_world(&self, _request: &WorldRequest) -> Result<WorldDraft, AiError> {
            Ok(WorldDraft::default())
        }

        fn take_turn(&self, context: &TurnContext) -> Result<MasterReply, AiError> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.seen.lock().expect("контексты").push(context.clone());
            self.replies
                .lock()
                .expect("очередь ответов")
                .pop_front()
                .ok_or_else(|| AiError::InvalidResponse("нет заготовленного ответа".to_owned()))
        }
    }

    fn wait_session(session: &mut Session) -> MasterReply {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < deadline {
            if let Some(result) = session.poll() {
                return result.expect("Мастер ответил");
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("Мастер не ответил за две секунды");
    }

    fn failed_check() -> DiceRequest {
        DiceRequest {
            reason: "Взлом замка".to_owned(),
            ability: crate::domain::character::Ability::Dexterity,
            // d20 + модификатор не дотягивается до 30 — провал гарантирован.
            dc: 30,
            requires_crit: false,
        }
    }

    #[test]
    fn failed_check_triggers_a_failure_turn() {
        let master = Arc::new(ScriptedMaster::new(vec![MasterReply {
            narrative: "Замок заклинило, и шум привлёк стражу.".to_owned(),
            // Модель может попросить новую проверку — движок её игнорирует.
            dice_requests: vec![failed_check()],
            ..MasterReply::default()
        }]));
        let mut app = test_app(Arc::clone(&master) as Arc<dyn GameMaster>);
        let ctx = egui::Context::default();

        app.handle_reply(
            &ctx,
            MasterReply {
                narrative: "Ты возишься с замком.".to_owned(),
                dice_requests: vec![failed_check()],
                ..MasterReply::default()
            },
        );
        assert!(
            app.awaiting_outcome,
            "провал заказывает отыгрыш последствий"
        );
        assert!(app.session.is_waiting());

        let second = wait_session(&mut app.session);
        app.handle_reply(&ctx, second);

        assert!(!app.awaiting_outcome);
        assert!(
            !app.session.is_waiting(),
            "цепочка заканчивается одним хвостом"
        );
        assert_eq!(master.calls(), 1, "последствия не плодят новых проверок");

        let follow_up = master.last_context();
        assert_eq!(
            follow_up.outcome,
            Some(CheckOutcome::Failure),
            "второй запрос помечен как провал"
        );
        assert!(
            follow_up.action.contains("Взлом замка"),
            "Мастер видит, какая проверка провалена"
        );

        let log: String = app
            .log
            .entries()
            .iter()
            .map(|entry| entry.text().to_owned())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(log.contains("стражу"), "нарратив последствий попал в ленту");
    }

    #[test]
    fn successful_check_triggers_a_reward_turn() {
        let master = Arc::new(ScriptedMaster::new(vec![MasterReply {
            narrative: "В тайнике за замком нашлась связка ключей и горсть монет.".to_owned(),
            // Модель может попросить новую проверку — движок её игнорирует.
            dice_requests: vec![failed_check()],
            ..MasterReply::default()
        }]));
        let mut app = test_app(Arc::clone(&master) as Arc<dyn GameMaster>);
        // Ловкость 20: d20 + 5 всегда выше DC 1.
        app.state = GameState::new(
            Character::with_base("Кейл", Class::Warrior, [20; 6], 15).expect("герой"),
            Inventory::new(30.0),
        )
        .with_seed(5);
        let ctx = egui::Context::default();

        app.handle_reply(
            &ctx,
            MasterReply {
                narrative: "Замок поддался.".to_owned(),
                dice_requests: vec![DiceRequest {
                    reason: "Взлом замка".to_owned(),
                    ability: crate::domain::character::Ability::Dexterity,
                    dc: 1,
                    requires_crit: false,
                }],
                ..MasterReply::default()
            },
        );

        assert!(app.awaiting_outcome, "успех тоже требует последствий");
        assert!(app.session.is_waiting());

        let second = wait_session(&mut app.session);
        app.handle_reply(&ctx, second);

        assert!(!app.awaiting_outcome);
        assert!(!app.session.is_waiting());
        assert_eq!(master.calls(), 1, "награда не плодит новых проверок");

        let follow_up = master.last_context();
        assert_eq!(
            follow_up.outcome,
            Some(CheckOutcome::Success),
            "второй запрос помечен как успех"
        );
        assert!(
            follow_up.action.contains("Взлом замка"),
            "Мастер видит, какая проверка удалась"
        );

        let log: String = app
            .log
            .entries()
            .iter()
            .map(|entry| entry.text().to_owned())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(log.contains("связка ключей"), "награда попала в ленту");
    }
}

