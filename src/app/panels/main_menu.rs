//! Главное меню: продолжить, новая игра, настройки, выход.
//!
//! При выборе «Новая игра» показывает пошаговый мастер создания персонажа
//! прямо в этом окне (имя → класс → мир → сводка).

use eframe::egui;

use crate::ai::WorldRequest;
use crate::app::panels::settings::SettingsState;
use crate::domain::class::{CharacterBuild, Class};
use crate::i18n::{self, Key, Lang};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MainMenuAction {
    Continue,
    NewGameGenerate(WorldRequest, CharacterBuild),
    NewGameDemo,
    Settings,
    SaveGame,
    LoadGame,
    SaveGameConfirm(String),
    LoadGameConfirm(String, bool), // name, is_autosave
    Exit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CreationStep {
    #[default]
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainMenuState {
    pub open: bool,
    pub has_save: bool,
    // Новая игра внутри меню
    pub creating_new_game: bool,
    pub creation_step: CreationStep,
    pub creation_busy: bool,
    pub name: String,
    pub class: Class,
    pub bio: String,
    pub genre: String,
    pub era: String,
    pub tone: String,
    pub content_lang: Lang,
    // Сохранение/загрузка игры
    pub saving_game: bool,
    pub save_name: String,
    pub loading_game: bool,
    pub saves_list: Vec<crate::persistence::repository::SaveInfo>,
    pub selected_save: Option<usize>,
}

impl MainMenuState {
    pub fn new(has_save: bool) -> Self {
        Self {
            open: true,
            has_save,
            creating_new_game: false,
            creation_step: CreationStep::Name,
            creation_busy: false,
            name: String::new(),
            class: Class::Warrior,
            bio: String::new(),
            genre: String::new(),
            era: String::new(),
            tone: String::new(),
            content_lang: Lang::Ru,
            saving_game: false,
            save_name: String::new(),
            loading_game: false,
            saves_list: Vec::new(),
            selected_save: None,
        }
    }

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

    pub fn reset_creation(&mut self) {
        self.creating_new_game = false;
        self.creation_step = CreationStep::Name;
        self.creation_busy = false;
        self.name.clear();
        self.class = Class::Warrior;
        self.bio.clear();
        self.genre.clear();
        self.era.clear();
        self.tone.clear();
        self.content_lang = Lang::Ru;
    }

    pub fn open_save_dialog(&mut self) {
        self.saving_game = true;
        self.save_name.clear();
    }

    pub fn close_save_dialog(&mut self) {
        self.saving_game = false;
        self.save_name.clear();
    }

    pub fn open_load_dialog(&mut self, saves: Vec<crate::persistence::repository::SaveInfo>) {
        self.loading_game = true;
        self.saves_list = saves;
        self.selected_save = None;
    }

    pub fn close_load_dialog(&mut self) {
        self.loading_game = false;
        self.saves_list.clear();
        self.selected_save = None;
    }
}

pub fn show(
    ctx: &egui::Context,
    lang: Lang,
    state: &mut MainMenuState,
    settings_state: &mut SettingsState,
) -> Option<MainMenuAction> {
    if !state.open {
        return None;
    }

    let mut action = None;
    let mut window_open = state.open;

    egui::Window::new(i18n::t(lang, Key::MainMenuTitle))
        .open(&mut window_open)
        .resizable(false)
        .collapsible(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);

                if state.saving_game {
                    show_save_dialog(ui, lang, state, &mut action);
                } else if state.loading_game {
                    show_load_dialog(ui, lang, state, &mut action);
                } else if state.creating_new_game {
                    show_creation_wizard(ui, lang, state, &mut action);
                } else {
                    show_main_menu(ui, lang, state, &mut action);
                }

                ui.add_space(20.0);
            });
        });

    state.open = window_open;

    if let Some(MainMenuAction::Settings) = action {
        state.open = false;
        settings_state.open_with(&crate::ai::AiConfig::default());
    }

    action
}

fn show_main_menu(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &mut MainMenuState,
    action: &mut Option<MainMenuAction>,
) {
    ui.heading(i18n::t(lang, Key::MainMenuTitle));
    ui.add_space(8.0);
    ui.label(egui::RichText::new(i18n::t(lang, Key::MainMenuSubtitle)).size(16.0).weak());
    ui.add_space(30.0);

    let button_width = 280.0;
    let button_height = 48.0;

    if state.has_save {
        if ui.add_sized(
            [button_width, button_height],
            egui::Button::new(
                egui::RichText::new(i18n::t(lang, Key::MainMenuContinue)).size(18.0)
            )
        ).clicked() {
            *action = Some(MainMenuAction::Continue);
        }
        ui.add_space(12.0);
    }

    if ui.add_sized(
        [button_width, button_height],
        egui::Button::new(
            egui::RichText::new(i18n::t(lang, Key::MainMenuNewGame)).size(18.0)
        )
    ).clicked() {
        state.creating_new_game = true;
        state.creation_step = CreationStep::Name;
        state.sync_bio();
    }
    ui.add_space(12.0);

    if ui.add_sized(
        [button_width, button_height],
        egui::Button::new(
            egui::RichText::new(i18n::t(lang, Key::MainMenuSaveGame)).size(18.0)
        )
    ).clicked() {
        *action = Some(MainMenuAction::SaveGame);
    }
    ui.add_space(12.0);

    if ui.add_sized(
        [button_width, button_height],
        egui::Button::new(
            egui::RichText::new(i18n::t(lang, Key::MainMenuLoadGame)).size(18.0)
        )
    ).clicked() {
        *action = Some(MainMenuAction::LoadGame);
    }
    ui.add_space(12.0);

    if ui.add_sized(
        [button_width, button_height],
        egui::Button::new(
            egui::RichText::new(i18n::t(lang, Key::MainMenuSettings)).size(18.0)
        )
    ).clicked() {
        *action = Some(MainMenuAction::Settings);
    }
    ui.add_space(12.0);

    if ui.add_sized(
        [button_width, button_height],
        egui::Button::new(
            egui::RichText::new(i18n::t(lang, Key::MainMenuExit)).size(18.0)
        ).fill(egui::Color32::from_rgb(180, 60, 60))
    ).clicked() {
        *action = Some(MainMenuAction::Exit);
    }
}

fn show_creation_wizard(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &mut MainMenuState,
    action: &mut Option<MainMenuAction>,
) {
    ui.label(format!(
        "{} {}/{}",
        i18n::t(lang, Key::CreationStep),
        state.creation_step.index() + 1,
        CreationStep::TOTAL
    ));
    ui.separator();
    ui.add_space(8.0);

    match state.creation_step {
        CreationStep::Name => show_name_step(ui, lang, state),
        CreationStep::Class => show_class_step(ui, lang, state),
        CreationStep::World => show_world_step(ui, lang, state),
        CreationStep::Summary => {
            if let Some(chosen) = show_summary_step(ui, lang, state) {
                *action = Some(chosen);
            }
        }
    }

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        match state.creation_step {
            CreationStep::Name => {
                let can_next = !state.creation_busy && !state.name.trim().is_empty();
                if ui
                    .add_enabled(can_next, egui::Button::new(i18n::t(lang, Key::CreationNext)))
                    .clicked()
                {
                    state.sync_bio();
                    state.creation_step = CreationStep::Class;
                }
            }
            CreationStep::Class => {
                if ui.button(i18n::t(lang, Key::CreationBack)).clicked() {
                    state.creation_step = CreationStep::Name;
                }
                if ui
                    .add_enabled(
                        !state.creation_busy,
                        egui::Button::new(i18n::t(lang, Key::CreationNext)),
                    )
                    .clicked()
                {
                    state.creation_step = CreationStep::World;
                }
            }
            CreationStep::World => {
                if ui.button(i18n::t(lang, Key::CreationBack)).clicked() {
                    state.creation_step = CreationStep::Class;
                }
                let can_next = !state.creation_busy && !state.genre.trim().is_empty();
                if ui
                    .add_enabled(can_next, egui::Button::new(i18n::t(lang, Key::CreationNext)))
                    .clicked()
                {
                    if state.bio.trim().is_empty() {
                        state.sync_bio();
                    }
                    state.creation_step = CreationStep::Summary;
                }
            }
            CreationStep::Summary => {}
        }

        ui.add_space(8.0);

        if ui
            .add_enabled(
                !state.creation_busy,
                egui::Button::new(i18n::t(lang, Key::NewGameDemo)),
            )
            .clicked()
        {
            *action = Some(MainMenuAction::NewGameDemo);
        }

        if ui.button(i18n::t(lang, Key::Cancel)).clicked() {
            state.reset_creation();
        }
    });

    if state.creation_busy {
        ui.add_space(8.0);
        ui.label(i18n::t(lang, Key::WaitingMaster));
    }
}

fn show_name_step(ui: &mut egui::Ui, lang: Lang, state: &mut MainMenuState) {
    ui.label(i18n::t(lang, Key::CreationName));
    ui.text_edit_singleline(&mut state.name);
    if state.name.trim().is_empty() {
        ui.weak(i18n::t(lang, Key::CreationNameHint));
    }
}

fn show_class_step(ui: &mut egui::Ui, lang: Lang, state: &mut MainMenuState) {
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

fn show_world_step(ui: &mut egui::Ui, lang: Lang, state: &mut MainMenuState) {
    egui::Grid::new("main_menu_new_game_world")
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

fn show_summary_step(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &mut MainMenuState,
) -> Option<MainMenuAction> {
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
        20 + 3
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
        let can_start = !state.creation_busy && !state.genre.trim().is_empty() && !state.name.trim().is_empty();
        if ui
            .add_enabled(can_start, egui::Button::new(i18n::t(lang, Key::CreationStart)))
            .clicked()
        {
            action = Some(MainMenuAction::NewGameGenerate(
                state.world_request(),
                state.build(),
            ));
        }
        if ui.button(i18n::t(lang, Key::CreationChange)).clicked() {
            state.creation_step = CreationStep::Name;
        }
    });
    action
}

fn show_save_dialog(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &mut MainMenuState,
    action: &mut Option<MainMenuAction>,
) {
    ui.heading(i18n::t(lang, Key::MainMenuSaveGame));
    ui.add_space(8.0);
    ui.label(i18n::t(lang, Key::MainMenuSaveGameHint));
    ui.add_space(12.0);

    ui.horizontal(|ui| {
        ui.label(i18n::t(lang, Key::CreationName));
        ui.text_edit_singleline(&mut state.save_name);
    });
    ui.add_space(12.0);

    let _button_width = 280.0;
    let _button_height = 48.0;

    let can_save = !state.save_name.trim().is_empty();
    if ui.add_enabled(can_save, egui::Button::new(egui::RichText::new(i18n::t(lang, Key::MainMenuSave)).size(18.0))).clicked() {
        *action = Some(MainMenuAction::SaveGameConfirm(state.save_name.clone()));
    }
    ui.add_space(8.0);

    if ui.button(i18n::t(lang, Key::Cancel)).clicked() {
        state.close_save_dialog();
    }
}

fn show_load_dialog(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &mut MainMenuState,
    action: &mut Option<MainMenuAction>,
) {
    ui.heading(i18n::t(lang, Key::MainMenuLoadGame));
    ui.add_space(8.0);

    if state.saves_list.is_empty() {
        ui.weak(i18n::t(lang, Key::MainMenuNoSaves));
    } else {
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for (index, save) in state.saves_list.iter().enumerate() {
                    let is_selected = state.selected_save == Some(index);
                    let label = if save.is_autosave {
                        format!("{} ({})", save.name, i18n::t(lang, Key::MainMenuAutoSaveLabel))
                    } else {
                        save.name.clone()
                    };
                    if ui.selectable_label(is_selected, label).clicked() {
                        state.selected_save = Some(index);
                    }
                }
            });
    }
    ui.add_space(12.0);

    let _button_width = 280.0;
    let _button_height = 48.0;

    let can_load = state.selected_save.is_some();
    if ui.add_enabled(can_load, egui::Button::new(egui::RichText::new(i18n::t(lang, Key::MainMenuLoad)).size(18.0))).clicked() {
        if let Some(index) = state.selected_save {
            if let Some(save) = state.saves_list.get(index) {
                *action = Some(MainMenuAction::LoadGameConfirm(save.name.clone(), save.is_autosave));
            }
        }
    }
    ui.add_space(8.0);

    if ui.button(i18n::t(lang, Key::Cancel)).clicked() {
        state.close_load_dialog();
    }
}
