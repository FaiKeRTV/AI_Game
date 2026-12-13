//! Панели интерфейса. Каждая панель только рисует и возвращает намерение
//! игрока; состояние меняется исключительно через `StatePatch`.

pub mod character;
pub mod codex;
pub mod combat;
pub mod input;
pub mod inventory;
pub mod journal;
pub mod main_menu;
pub mod narrative;
pub mod new_game;
pub mod settings;
pub mod spellbook;
pub mod status_bar;
pub mod time_panel;

#[cfg(test)]
mod tests {
    /// Литералы в панелях запрещены: все подписи приходят из `i18n`.
    #[test]
    fn panels_have_no_cyrillic_literals() {
        let sources = [
            include_str!("character.rs"),
            include_str!("codex.rs"),
            include_str!("combat.rs"),
            include_str!("input.rs"),
            include_str!("inventory.rs"),
            include_str!("journal.rs"),
            include_str!("main_menu.rs"),
            include_str!("narrative.rs"),
            include_str!("new_game.rs"),
            include_str!("settings.rs"),
            include_str!("spellbook.rs"),
            include_str!("status_bar.rs"),
            include_str!("time_panel.rs"),
        ];

        for source in sources {
            for (number, line) in source.lines().enumerate() {
                let trimmed = line.trim_start();
                if trimmed.starts_with("//") {
                    continue;
                }
                let mut inside = false;
                for ch in line.chars() {
                    match ch {
                        '"' => inside = !inside,
                        _ if inside && ch.is_alphabetic() && !ch.is_ascii() => {
                            panic!("кириллица в литерале: строка {}", number + 1);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
