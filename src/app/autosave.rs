//! Автосохранение после каждого хода: дата, инвентарь, журнал, дневник и бой.

use crate::domain::GameState;
use crate::persistence::{AppPaths, FsSaveRepository, SaveError, SaveRepository};

pub struct Autosave {
    pub repo: Box<dyn SaveRepository>,
}

impl Autosave {
    pub fn new(repo: Box<dyn SaveRepository>) -> Self {
        Self { repo }
    }

    /// Боевое автосохранение в каталог приложения (файл autosave.json).
    pub fn fs(paths: &AppPaths) -> Self {
        Self::new(Box::new(FsSaveRepository::new(paths.saves_dir())))
    }

    pub fn save(&self, state: &GameState) -> Result<(), SaveError> {
        self.repo.save_named("autosave", state)
    }

    /// Возвращает `None`, если слота нет или он несовместим: игра начнётся заново.
    pub fn load(&self) -> Option<GameState> {
        let mut state = self.repo.load_named("autosave").ok()?;
        // Пересчёт и очистка дубликатов: старые сейвы могли накопить
        // обычные предметы с именем надетого снаряжения.
        state.recompute_equipment();
        Some(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Character, Inventory};
    use crate::persistence::InMemorySaveRepository;

    fn state() -> GameState {
        let hero =
            Character::with_base("Кейл", crate::domain::Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
                .expect("герой");
        GameState::new(hero, Inventory::new(30.0))
    }

    #[test]
    fn autosave_roundtrip_restores_state() {
        let autosave = Autosave::new(Box::new(InMemorySaveRepository::new()));
        assert!(autosave.load().is_none(), "пустой слот не загружается");

        let mut original = state();
        original.advance_time(90);
        autosave.save(&original).expect("сохранение");
        let restored = autosave.load().expect("загрузка");
        assert_eq!(restored, original);
        assert_eq!(restored.time().minutes(), 480 + 90);
    }
}
