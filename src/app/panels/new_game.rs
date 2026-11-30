//! Окно новой игры: жанр, эпоха, тон и язык контента.

use eframe::egui;

use crate::ai::WorldRequest;
use crate::i18n::{self, Key, Lang};

#[derive(Debug)]
pub struct NewGameState {
    pub open: bool,
    pub busy: bool,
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
            genre: String::new(),
            era: String::new(),
            tone: String::new(),
            content_lang: Lang::Ru,
        }
    }
}

#[derive(Debug)]
pub enum NewGameAction {
    Generate(WorldRequest),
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
        .default_width(380.0)
        .show(ctx, |ui| {
            egui::Grid::new("new_game_grid")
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

            ui.separator();
            ui.horizontal(|ui| {
                let can_start = !state.busy && !state.genre.trim().is_empty();
                if ui
                    .add_enabled(
                        can_start,
                        egui::Button::new(i18n::t(lang, Key::NewGameStart)),
                    )
                    .clicked()
                {
                    action = Some(NewGameAction::Generate(WorldRequest {
                        genre: state.genre.trim().to_owned(),
                        era: state.era.trim().to_owned(),
                        tone: state.tone.trim().to_owned(),
                        content_lang: state.content_lang,
                    }));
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
