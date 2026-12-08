//! Файловый репозиторий сейвов: атомарная запись и проверка версии схемы.

use std::path::{Path, PathBuf};

use crate::domain::{GameState, SCHEMA_VERSION};

use super::repository::{SaveError, SaveRepository, SlotId};

#[derive(Clone, Debug)]
pub struct FsSaveRepository {
    dir: PathBuf,
}

impl FsSaveRepository {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, slot: SlotId) -> PathBuf {
        self.dir.join(format!("slot-{}.json", slot.0))
    }
}

impl SaveRepository for FsSaveRepository {
    fn save(&self, slot: SlotId, state: &GameState) -> Result<(), SaveError> {
        std::fs::create_dir_all(&self.dir).map_err(|error| SaveError::Io(error.to_string()))?;

        let json = serde_json::to_string_pretty(state)
            .map_err(|error| SaveError::Json(error.to_string()))?;

        let target = self.path(slot);
        let temp = target.with_extension("json.tmp");
        std::fs::write(&temp, json).map_err(|error| SaveError::Io(error.to_string()))?;

        // Windows не переименовывает поверх существующего файла.
        if target.exists() {
            std::fs::remove_file(&target).map_err(|error| SaveError::Io(error.to_string()))?;
        }
        std::fs::rename(&temp, &target).map_err(|error| SaveError::Io(error.to_string()))
    }

    fn load(&self, slot: SlotId) -> Result<GameState, SaveError> {
        let path = self.path(slot);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(SaveError::Missing(slot));
            }
            Err(error) => return Err(SaveError::Io(error.to_string())),
        };
        from_save_str(&text)
    }
}

/// Разбирает сейв, проверяя `schema_version` и применяя миграции.
pub fn from_save_str(text: &str) -> Result<GameState, SaveError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| SaveError::Json(error.to_string()))?;

    let found = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as u32;

    if found == 0 {
        return Err(SaveError::Json("в сейве нет schema_version".to_owned()));
    }
    if found > SCHEMA_VERSION {
        return Err(SaveError::UnsupportedVersion {
            found,
            supported: SCHEMA_VERSION,
        });
    }

    let migrated = migrate(value, found)?;
    serde_json::from_value(migrated).map_err(|error| SaveError::Json(error.to_string()))
}

fn migrate(mut value: serde_json::Value, from: u32) -> Result<serde_json::Value, SaveError> {
    // Миграция v1 -> v2: конвертация золота в медь (1 з = 100 м)
    if from < 2 {
        if let Some(inventory) = value.get_mut("inventory") {
            if let Some(gold) = inventory.get("gold") {
                if let Some(gold_value) = gold.as_i64() {
                    // Старые сейвы хранили золото в поле "gold". Конвертируем в медь.
                    let copper = gold_value * 100;
                    inventory["copper"] = serde_json::json!(copper);
                    // Удаляем старое поле, чтобы не дублировать
                    inventory.as_object_mut().map(|obj| obj.remove("gold"));
                }
            }
        }
        // После миграции обновляем версию схемы в JSON
        if let Some(schema) = value.get_mut("schema_version") {
            *schema = serde_json::json!(SCHEMA_VERSION);
        }
        return Ok(value);
    }
    // Если версия уже актуальная, ничего не делаем
    if from == SCHEMA_VERSION {
        Ok(value)
    } else {
        // Для будущих версий добавим другие миграции
        Err(SaveError::Json(format!(
            "нет миграции с версии {from} до {SCHEMA_VERSION}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Character, Inventory};
    use uuid::Uuid;

    fn state() -> GameState {
        let hero =
            Character::with_base("Кейл", crate::domain::Class::Warrior, [14, 12, 13, 10, 15, 8], 45, 15)
                .expect("валидный герой");
        GameState::new(hero, Inventory::new(30.0)).with_seed(5)
    }

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ai_game_save_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("временный каталог");
        dir
    }

    #[test]
    fn save_then_load_roundtrip() {
        let dir = temp_dir();
        let repo = FsSaveRepository::new(&dir);
        let original = state();

        repo.save(SlotId(1), &original).expect("сохранение");
        let restored = repo.load(SlotId(1)).expect("загрузка");
        assert_eq!(restored, original);

        repo.save(SlotId(1), &original).expect("перезапись слота");
        std::fs::remove_dir_all(&dir).expect("уборка");
    }

    #[test]
    fn missing_slot_is_reported() {
        let dir = temp_dir();
        let repo = FsSaveRepository::new(&dir);
        assert!(matches!(
            repo.load(SlotId(3)),
            Err(SaveError::Missing(SlotId(3)))
        ));
        std::fs::remove_dir_all(&dir).expect("уборка");
    }

    #[test]
    fn newer_schema_is_rejected() {
        let json = format!(
            r#"{{"schema_version": {}, "location": "Тарн"}}"#,
            SCHEMA_VERSION + 1
        );
        assert!(matches!(
            from_save_str(&json),
            Err(SaveError::UnsupportedVersion { .. })
        ));
    }

    #[test]
    fn missing_schema_version_is_rejected() {
        assert!(matches!(
            from_save_str(r#"{"location": "Тарн"}"#),
            Err(SaveError::Json(_))
        ));
    }

    #[test]
    fn migration_v1_gold_to_v2_copper() {
        // Используем миграцию напрямую через from_save_str с полным валидным сейвом v1
        let mut state = state(); // v2 state
        state.inventory_mut().earn(12); // 12 золота = 1200 медных
        
        // Сериализуем в JSON
        let mut json = serde_json::to_value(&state).expect("сериализация");
        
        // Модифицируем: меняем версию на 1, заменяем copper на gold
        json["schema_version"] = serde_json::json!(1);
        if let Some(inventory) = json.get_mut("inventory") {
            inventory["gold"] = serde_json::json!(12);
            inventory.as_object_mut().map(|obj| obj.remove("copper"));
        }
        
        let old_save = serde_json::to_string(&json).expect("JSON to string");
        
        let restored = from_save_str(&old_save).expect("миграция прошла");
        // 12 золота должно стать 1200 медных (1200 = 1 п 2 з)
        assert_eq!(restored.inventory().copper(), 1200);
        assert_eq!(restored.inventory().gold(), 12);
        // format_money показывает в largest denominations: 1200 м = 1 п 2 з
        assert_eq!(restored.inventory().format_money(), "1 п 2 з");
    }
}
