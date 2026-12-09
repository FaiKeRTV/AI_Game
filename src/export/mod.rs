//! Экспорт кампании и дневника в Markdown.
//!
//! Полный рендер разделов — фаза 7. Фаза 0 фиксирует контракт `Exporter`,
//! чтобы слой представления не зависел от формата.

use crate::domain::GameState;
use crate::i18n::{self, Key, Lang};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportScope {
    Diary,
    Campaign,
}

pub trait Exporter {
    fn render(&self, state: &GameState, scope: ExportScope) -> String;
}

#[derive(Clone, Debug)]
pub struct MarkdownExporter {
    lang: Lang,
}

impl MarkdownExporter {
    pub fn new(lang: Lang) -> Self {
        Self { lang }
    }
}

impl Default for MarkdownExporter {
    fn default() -> Self {
        Self { lang: Lang::Ru }
    }
}

impl Exporter for MarkdownExporter {
    fn render(&self, state: &GameState, scope: ExportScope) -> String {
        let mut out = String::new();
        out.push_str(&format!("# {}\n\n", i18n::t(self.lang, Key::AppTitle)));
        out.push_str(&format!(
            "**{}:** {}\n\n",
            i18n::t(self.lang, Key::AppSubtitle),
            state.character().name()
        ));
        out.push_str(&format!(
            "{}: {}\n\n",
            i18n::t(self.lang, Key::StatusDay),
            state.time().day()
        ));
        match scope {
            ExportScope::Diary => out.push_str("<!-- дневник: фаза 7 -->\n"),
            ExportScope::Campaign => out.push_str("<!-- кампания: фаза 7 -->\n"),
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Character, Inventory};

    fn state() -> GameState {
            let hero =
                Character::with_base("Кейл", crate::domain::Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
                    .expect("валидный герой");
            GameState::new(hero, Inventory::new(30.0))
    }

    #[test]
    fn campaign_contains_hero_and_day() {
        let exporter = MarkdownExporter::default();
        let text = exporter.render(&state(), ExportScope::Campaign);
        assert!(text.starts_with("# AI_Game"));
        assert!(text.contains("Кейл"));
        assert!(text.contains("День: 1"));
    }

    #[test]
    fn scope_changes_body() {
        let exporter = MarkdownExporter::default();
        let diary = exporter.render(&state(), ExportScope::Diary);
        let campaign = exporter.render(&state(), ExportScope::Campaign);
        assert_ne!(diary, campaign);
    }
}
