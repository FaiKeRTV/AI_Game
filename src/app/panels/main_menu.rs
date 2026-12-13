//! Главное меню: продолжить, новая игра, настройки, выход.

use eframe::egui;

use crate::app::panels::settings::SettingsState;
use crate::app::panels::new_game::NewGameState;
use crate::i18n::{self, Key, Lang};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainMenuAction {
    Continue,
    NewGame,
    Settings,
    Exit,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainMenuState {
    pub open: bool,
    pub has_save: bool,
}

impl MainMenuState {
    pub fn new(has_save: bool) -> Self {
        Self {
            open: true,
            has_save,
        }
    }
}

pub fn show(
    ctx: &egui::Context,
    lang: Lang,
    state: &mut MainMenuState,
    settings_state: &mut SettingsState,
    new_game_state: &mut NewGameState,
) -> Option<MainMenuAction> {
    if !state.open {
        return None;
    }

    let mut action = None;

    egui::Window::new(i18n::t(lang, Key::MainMenuTitle))
        .open(&mut state.open)
        .resizable(false)
        .collapsible(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                
                // Title
                ui.heading(i18n::t(lang, Key::MainMenuTitle));
                ui.add_space(8.0);
                ui.label(egui::RichText::new(i18n::t(lang, Key::MainMenuSubtitle)).size(16.0).weak());
                ui.add_space(40.0);

                // Buttons
                let button_width = 280.0;
                let button_height = 48.0;

                // Continue button (only if there's a save)
                if state.has_save {
                    if ui.add_sized(
                        [button_width, button_height],
                        egui::Button::new(
                            egui::RichText::new(i18n::t(lang, Key::MainMenuContinue)).size(18.0)
                        )
                    ).clicked() {
                        action = Some(MainMenuAction::Continue);
                    }
                    ui.add_space(12.0);
                }

                // New Game button
                if ui.add_sized(
                    [button_width, button_height],
                    egui::Button::new(
                        egui::RichText::new(i18n::t(lang, Key::MainMenuNewGame)).size(18.0)
                    )
                ).clicked() {
                    action = Some(MainMenuAction::NewGame);
                }
                ui.add_space(12.0);

                // Settings button
                if ui.add_sized(
                    [button_width, button_height],
                    egui::Button::new(
                        egui::RichText::new(i18n::t(lang, Key::MainMenuSettings)).size(18.0)
                    )
                ).clicked() {
                    action = Some(MainMenuAction::Settings);
                }
                ui.add_space(12.0);

                // Exit button
                if ui.add_sized(
                    [button_width, button_height],
                    egui::Button::new(
                        egui::RichText::new(i18n::t(lang, Key::MainMenuExit)).size(18.0)
                    ).fill(egui::Color32::from_rgb(180, 60, 60))
                ).clicked() {
                    action = Some(MainMenuAction::Exit);
                }

                ui.add_space(40.0);
            });
        });

    // Handle sub-panel actions
    if let Some(MainMenuAction::NewGame) = action {
        state.open = false;
        new_game_state.open = true;
    } else if let Some(MainMenuAction::Settings) = action {
        state.open = false;
        settings_state.open_with(&crate::ai::AiConfig::default());
    }

    action
}
