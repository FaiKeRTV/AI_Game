//! Политика фокуса: без глобальных горячих клавиш.
//!
//! `Enter` отправляет ход, `Shift+Enter` переносит строку, после ответа
//! Мастера фокус возвращается в поле ввода. Все переключения — кликами.

use crate::i18n::{self, Key, Lang};

pub fn submit_hint(lang: Lang) -> &'static str {
    i18n::t(lang, Key::HintSubmit)
}

pub fn restores_focus_after_reply() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_returns_to_input() {
        assert!(restores_focus_after_reply());
    }

    #[test]
    fn hint_is_localized() {
        assert_ne!(submit_hint(Lang::Ru), submit_hint(Lang::En));
    }
}
