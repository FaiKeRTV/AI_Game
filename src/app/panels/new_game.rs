//! Окно новой игры: создание персонажа (имя → класс → мир → сводка).
//!
//! Пока создание не подтверждено, персонаж не сохраняется. «Начать игру»
//! отправляет запрос мира с выбранной заготовкой героя.

use eframe::egui;

use crate::ai::WorldRequest;
use crate::domain::class::{CharacterBuild, Class};
use crate::i18n::{self, Key, Lang};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreationStep {
    Name,
    Class,
    World,
    Summary,
}

impl CreationStep {
    fn index(self) -> usize {
        match self {
            Self::Name => 0,
            Self::Class => 1,
            Self::World => 2,
            Self::Summary => 3,
        }
    }

    const TOTAL: usize = 4;
}

#[derive(Debug)]
pub struct NewGameState {
    pub open: bool,
    pub busy: bool,
    pub step: CreationStep,
    pub name: String,
    pub class: Class,
    pub bio: String,
    pub genre: String,
    pub era: String,
    pub tone: String,
    pub content_lang: Lang,
}

impl Default for NewGameState {
    fn default() -> Self {
        Self {
            open: false,
            busy: false,
            step: CreationStep::Name,
            name: String::new(),
            class: Class::Warrior,
            bio: String::new(),
            genre: String::new(),
            era: String::new(),
            tone: String::new(),
            content_lang: Lang::Ru,
        }
    }
}

impl NewGameState {
    /// Обновляет биографию под текущие имя и класс.
    fn sync_bio(&mut self) {
        self.bio = self.class.bio(&self.name);
    }

    fn build(&self) -> CharacterBuild {
        CharacterBuild {
            name: self.name.trim().to_owned(),
            class: self.class,
            bio: self.bio.trim().to_owned(),
        }
    }

    fn world_request(&self) -> WorldRequest {
        WorldRequest {
            genre: self.genre.trim().to_owned(),
            era: self.era.trim().to_owned(),
            tone: self.tone.trim().to_owned(),
            content_lang: self.content_lang,
        }
    }
}

#[derive(Debug)]
pub enum NewGameAction {
    Generate(WorldRequest, CharacterBuild),
    Demo,
    Cancel,
}

pub fn show(ctx: &egui::Context, lang: Lang, state: &mut NewGameState) -> Option<NewGameAction> {
    if !state.open {
        return None;
    }

    let mut open = true;
    let mut action = None;

    egui::Window::new(i18n::t(lang, Key::NewGame))
        .open(&mut open)
        .resizable(false)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label(format!(
                "{} {}/{}",
                i18n::t(lang, Key::CreationStep),
                state.step.index() + 1,
                CreationStep::TOTAL
            ));
            ui.separator();

            match state.step {
                CreationStep::Name => show_name(ui, lang, state),
                CreationStep::Class => show_class(ui, lang, state),
                CreationStep::World => show_world(ui, lang, state),
                CreationStep::Summary => {
                    if let Some(chosen) = show_summary(ui, lang, state) {
                        action = Some(chosen);
                    }
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                match state.step {
                    CreationStep::Name => {
                        let can_next = !state.busy && !state.name.trim().is_empty();
                        if ui
                            .add_enabled(can_next, egui::Button::new(i18n::t(lang, Key::CreationNext)))
                            .clicked()
                        {
                            state.sync_bio();
                            state.step = CreationStep::Class;
                        }
                    }
                    CreationStep::Class => {
                        if ui.button(i18n::t(lang, Key::CreationBack)).clicked() {
                            state.step = CreationStep::Name;
                        }
                        if ui
                            .add_enabled(
                                !state.busy,
                                egui::Button::new(i18n::t(lang, Key::CreationNext)),
                            )
                            .clicked()
                        {
                            state.step = CreationStep::World;
                        }
                    }
                    CreationStep::World => {
                        if ui.button(i18n::t(lang, Key::CreationBack)).clicked() {
                            state.step = CreationStep::Class;
                        }
                        let can_next = !state.busy && !state.genre.trim().is_empty();
                        if ui
                            .add_enabled(can_next, egui::Button::new(i18n::t(lang, Key::CreationNext)))
                            .clicked()
                        {
                            if state.bio.trim().is_empty() {
                                state.sync_bio();
                            }
                            state.step = CreationStep::Summary;
                        }
                    }
                    CreationStep::Summary => {}
                }

                if ui
                    .add_enabled(
                        !state.busy,
                        egui::Button::new(i18n::t(lang, Key::NewGameDemo)),
                    )
                    .clicked()
                {
                    action = Some(NewGameAction::Demo);
                }
                if ui.button(i18n::t(lang, Key::Cancel)).clicked() {
                    action = Some(NewGameAction::Cancel);
                }
            });

            if state.busy {
                ui.label(i18n::t(lang, Key::WaitingMaster));
            }
        });

    state.open = open;
    action
}

fn show_name(ui: &mut egui::Ui, lang: Lang, state: &mut NewGameState) {
    ui.label(i18n::t(lang, Key::CreationName));
    ui.text_edit_singleline(&mut state.name);
    if state.name.trim().is_empty() {
        ui.weak(i18n::t(lang, Key::CreationNameHint));
    }
}

fn show_class(ui: &mut egui::Ui, lang: Lang, state: &mut NewGameState) {
    ui.label(i18n::t(lang, Key::CreationClass));
    ui.weak(i18n::t(lang, Key::CreationClassHint));
    for class in Class::ALL {
        if ui
            .selectable_label(state.class == class, class.label())
            .clicked()
        {
            state.class = class;
            state.sync_bio();
        }
        ui.weak(class.description());
        ui.add_space(4.0);
    }
}

fn show_world(ui: &mut egui::Ui, lang: Lang, state: &mut NewGameState) {
    egui::Grid::new("new_game_world")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(i18n::t(lang, Key::NewGameGenre));
            ui.text_edit_singleline(&mut state.genre);
            ui.end_row();

            ui.label(i18n::t(lang, Key::NewGameEra));
            ui.text_edit_singleline(&mut state.era);
            ui.end_row();

            ui.label(i18n::t(lang, Key::NewGameTone));
            ui.text_edit_singleline(&mut state.tone);
            ui.end_row();

            ui.label(i18n::t(lang, Key::NewGameContentLang));
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        state.content_lang == Lang::Ru,
                        i18n::t(Lang::Ru, Key::LanguageRu),
                    )
                    .clicked()
                {
                    state.content_lang = Lang::Ru;
                }
                if ui
                    .selectable_label(
                        state.content_lang == Lang::En,
                        i18n::t(Lang::En, Key::LanguageEn),
                    )
                    .clicked()
                {
                    state.content_lang = Lang::En;
                }
            });
            ui.end_row();
        });
}

fn show_summary(ui: &mut egui::Ui, lang: Lang, state: &mut NewGameState) -> Option<NewGameAction> {
    ui.label(i18n::t(lang, Key::CreationInfo));
    ui.label(format!("{}: {}", i18n::t(lang, Key::CreationName), state.name.trim()));
    ui.label(format!(
        "{}: {}",
        i18n::t(lang, Key::CreationClass),
        state.class.label()
    ));
        ui.label(format!(
        "{}: 1 · {}: {} · HP: {}",
        i18n::t(lang, Key::StatusLevel),
        i18n::t(lang, Key::StatusAc),
        state.class.base_ac(),
        20 + 3 + 5 * 0  // база 20 + уровень*3 + CON*5 (при CON=0)
    ));
    ui.weak(i18n::t(lang, Key::CreationStatsZero));

    ui.separator();
    ui.label(format!("{}:", i18n::t(lang, Key::CreationStartingGear)));
    for item in state.class.starting_equipment() {
        ui.label(format!("• {} ({})", item.name(), item.slot().label()));
    }

    ui.separator();
    ui.label(format!("{}:", i18n::t(lang, Key::CreationBio)));
    ui.text_edit_multiline(&mut state.bio);

    ui.separator();
    let mut action = None;
    ui.horizontal(|ui| {
        let can_start = !state.busy && !state.genre.trim().is_empty() && !state.name.trim().is_empty();
        if ui
            .add_enabled(can_start, egui::Button::new(i18n::t(lang, Key::CreationStart)))
            .clicked()
        {
            action = Some(NewGameAction::Generate(
                state.world_request(),
                state.build(),
            ));
        }
        if ui.button(i18n::t(lang, Key::CreationChange)).clicked() {
            state.step = CreationStep::Name;
        }
    });
    action
}
