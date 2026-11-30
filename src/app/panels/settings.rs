//! Окно настроек: адрес API, ключ, модель, температура и бюджет контекста.

use eframe::egui;

use crate::ai::AiConfig;
use crate::i18n::{self, Key, Lang};

#[derive(Debug)]
pub struct SettingsState {
    pub open: bool,
    draft: AiConfig,
}

impl SettingsState {
    pub fn new(config: AiConfig) -> Self {
        Self {
            open: false,
            draft: config,
        }
    }

    /// Открывает окно с текущими настройками (черновик можно править и отменить).
    pub fn open_with(&mut self, config: &AiConfig) {
        self.draft = config.clone();
        self.open = true;
    }
}

#[derive(Debug)]
pub enum SettingsAction {
    Save(AiConfig),
}

pub fn show(ctx: &egui::Context, lang: Lang, state: &mut SettingsState) -> Option<SettingsAction> {
    if !state.open {
        return None;
    }

    let mut open = true;
    let mut action = None;

    egui::Window::new(i18n::t(lang, Key::Settings))
        .open(&mut open)
        .resizable(false)
        .default_width(460.0)
        .show(ctx, |ui| {
            egui::Grid::new("settings_grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(i18n::t(lang, Key::SettingsBaseUrl));
                    ui.text_edit_singleline(&mut state.draft.base_url);
                    ui.end_row();

                    ui.label(i18n::t(lang, Key::SettingsApiKey));
                    ui.add(egui::TextEdit::singleline(&mut state.draft.api_key).password(true));
                    ui.end_row();

                    ui.label(i18n::t(lang, Key::SettingsModel));
                    ui.text_edit_singleline(&mut state.draft.model);
                    ui.end_row();

                    ui.label(i18n::t(lang, Key::SettingsTemperature));
                    ui.add(
                        egui::Slider::new(&mut state.draft.temperature, 0.0..=2.0)
                            .fixed_decimals(2),
                    );
                    ui.end_row();

                    ui.label(i18n::t(lang, Key::SettingsBudget));
                    ui.add(
                        egui::DragValue::new(&mut state.draft.context_budget_chars)
                            .range(400..=32_000)
                            .speed(100),
                    );
                    ui.end_row();
                });

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(i18n::t(lang, Key::SettingsSave)).clicked() {
                    action = Some(SettingsAction::Save(state.draft.clone()));
                }
                if ui.button(i18n::t(lang, Key::CloseButton)).clicked() {
                    state.open = false;
                }
            });
        });

    state.open = open;
    action
}
