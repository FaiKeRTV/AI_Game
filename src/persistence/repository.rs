//! Интерфейс репозитория сейвов и его in-memory реализация для тестов.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::domain::GameState;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SlotId(pub u8);

/// Информация о сохранении для списка сохранений.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SaveInfo {
    pub name: String,
    pub path: PathBuf,
    pub timestamp: u64,
    pub is_autosave: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("ошибка ввода-вывода: {0}")]
    Io(String),
    #[error("некорректный сейв: {0}")]
    Json(String),
    #[error("слот {0:?} пуст")]
    Missing(SlotId),
    #[error("версия сейва {found} новее поддерживаемой {supported}")]
    UnsupportedVersion { found: u32, supported: u32 },
    #[error("сохранение с именем '{0}' уже существует")]
    AlreadyExists(String),
}

pub trait SaveRepository {
    fn save(&self, slot: SlotId, state: &GameState) -> Result<(), SaveError>;
    fn load(&self, slot: SlotId) -> Result<GameState, SaveError>;
    /// Сохранить с пользовательским именем.
    fn save_named(&self, name: &str, state: &GameState) -> Result<(), SaveError>;
    /// Загрузить по имени.
    fn load_named(&self, name: &str) -> Result<GameState, SaveError>;
    /// Список всех сохранений (ручные + автосохранение).
    fn list_saves(&self) -> Result<Vec<SaveInfo>, SaveError>;
    /// Удалить сохранение по имени.
    fn delete_named(&self, name: &str) -> Result<(), SaveError>;
}

/// Сейвы в памяти: тесты не трогают диск и работают параллельно.
#[derive(Debug, Default)]
pub struct InMemorySaveRepository {
    slots: Mutex<HashMap<SlotId, String>>,
    named_saves: Mutex<HashMap<String, String>>,
}

impl InMemorySaveRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SaveRepository for InMemorySaveRepository {
    fn save(&self, slot: SlotId, state: &GameState) -> Result<(), SaveError> {
        let json =
            serde_json::to_string(state).map_err(|error| SaveError::Json(error.to_string()))?;
        let mut slots = self
            .slots
            .lock()
            .map_err(|error| SaveError::Io(error.to_string()))?;
        slots.insert(slot, json);
        Ok(())
    }

    fn load(&self, slot: SlotId) -> Result<GameState, SaveError> {
        let slots = self
            .slots
            .lock()
            .map_err(|error| SaveError::Io(error.to_string()))?;
        let json = slots.get(&slot).ok_or(SaveError::Missing(slot))?;
        serde_json::from_str(json).map_err(|error| SaveError::Json(error.to_string()))
    }

    fn save_named(&self, name: &str, state: &GameState) -> Result<(), SaveError> {
        let json =
            serde_json::to_string(state).map_err(|error| SaveError::Json(error.to_string()))?;
        let mut saves = self
            .named_saves
            .lock()
            .map_err(|error| SaveError::Io(error.to_string()))?;
        if saves.contains_key(name) {
            return Err(SaveError::AlreadyExists(name.to_string()));
        }
        saves.insert(name.to_string(), json);
        Ok(())
    }

    fn load_named(&self, name: &str) -> Result<GameState, SaveError> {
        let saves = self
            .named_saves
            .lock()
            .map_err(|error| SaveError::Io(error.to_string()))?;
        let json = saves.get(name).ok_or(SaveError::Missing(SlotId(0)))?;
        serde_json::from_str(json).map_err(|error| SaveError::Json(error.to_string()))
    }

    fn list_saves(&self) -> Result<Vec<SaveInfo>, SaveError> {
        let saves = self
            .named_saves
            .lock()
            .map_err(|error| SaveError::Io(error.to_string()))?;
        let mut result = Vec::new();
        for (name, _) in saves.iter() {
            result.push(SaveInfo {
                name: name.clone(),
                path: PathBuf::new(),
                timestamp: 0,
                is_autosave: false,
            });
        }
        Ok(result)
    }

    fn delete_named(&self, name: &str) -> Result<(), SaveError> {
        let mut saves = self
            .named_saves
            .lock()
            .map_err(|error| SaveError::Io(error.to_string()))?;
        saves.remove(name);
        Ok(())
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
            let mut inventory = Inventory::new(30.0);
            inventory.earn(3);
            GameState::new(hero, inventory)
    }

    #[test]
    fn save_then_load_roundtrip() {
        let repo = InMemorySaveRepository::new();
        let original = state();
        repo.save(SlotId(1), &original).expect("сохранение");
        let restored = repo.load(SlotId(1)).expect("загрузка");
        assert_eq!(restored, original);
    }

    #[test]
    fn missing_slot_is_reported() {
        let repo = InMemorySaveRepository::new();
        assert!(matches!(
            repo.load(SlotId(9)),
            Err(SaveError::Missing(SlotId(9)))
        ));
    }

    #[test]
    fn slots_are_independent() {
        let repo = InMemorySaveRepository::new();
        repo.save(SlotId(1), &state()).expect("сохранение");
        assert!(matches!(repo.load(SlotId(2)), Err(SaveError::Missing(_))));
    }
}
