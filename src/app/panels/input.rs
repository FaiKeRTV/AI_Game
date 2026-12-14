//! Поле ввода действия, кнопки отправки и подсказки Мастера.
//!
//! `Enter` отправляет ход, `Shift+Enter` переносит строку. Подсказки
//! подставляют текст в поле, но не отправляют его.

use eframe::egui;

use crate::app::session::SessionState;
use crate::i18n::{self, Key, Lang};

#[derive(Debug, Default)]
pub struct InputState {
    text: String,
    focus_next: bool,
}

impl InputState {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Подставляет текст (подсказка или кнопка кодекса) и просит фокус.
    pub fn insert(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.focus_next = true;
    }

    pub fn focus(&mut self) {
        self.focus_next = true;
    }

    /// Снимает фокус с поля ввода (не просит фокус на следующем кадре).
    pub fn blur(&mut self) {
        self.focus_next = false;
    }

    fn take(&mut self) -> String {
        std::mem::take(&mut self.text)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum InputAction {
    Submit(String),
    Retry,
}

pub fn show(
    ui: &mut egui::Ui,
    input: &mut InputState,
    lang: Lang,
    session: &SessionState,
    suggestions: &[String],
) -> Option<InputAction> {
    let waiting = session.is_waiting();
    let mut action = None;

    let response = ui.add_enabled(
        !waiting,
        egui::TextEdit::multiline(&mut input.text)
            .hint_text(i18n::t(lang, Key::InputPlaceholder))
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    if input.focus_next {
        response.request_focus();
        input.focus_next = false;
    }

    let enter = ui.input(|state| state.key_pressed(egui::Key::Enter) && !state.modifiers.shift);
    if enter && response.has_focus() && !waiting {
        // Многострочное поле уже вставило перевод строки — убираем его.
        while input.text.ends_with('\n') {
            input.text.pop();
        }
        if !input.text.trim().is_empty() {
            action = Some(InputAction::Submit(input.take()));
        }
    }

    ui.horizontal(|ui| {
        let can_send = !waiting && !input.text.trim().is_empty();
        if ui
            .add_enabled(can_send, egui::Button::new(i18n::t(lang, Key::SendTurn)))
            .clicked()
        {
            action = Some(InputAction::Submit(input.take()));
        }

        if waiting {
            ui.label(i18n::t(lang, Key::WaitingMaster));
        }

        if let Some(message) = session.error() {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("{}: {message}", i18n::t(lang, Key::MasterError)),
            );
            if ui.button(i18n::t(lang, Key::RetryTurn)).clicked() {
                action = Some(InputAction::Retry);
            }
        }
    });

    if !suggestions.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.weak(i18n::t(lang, Key::Suggested));
            for suggestion in suggestions {
                if ui.button(suggestion).clicked() {
                    input.insert(suggestion.clone());
                }
            }
        });
    }

    action
}
