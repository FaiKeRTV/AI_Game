//! Корень агрегата: всё состояние кампании и версия схемы сейва.
//!
//! Мутация — только через `StatePatch::apply`; остальные мутаторы `pub(crate)`
//! и нужны самому движку.

use super::character::Character;
use super::chronicle::Chronicle;
use super::codex::Codex;
use super::combat::Encounter;
use super::diary::Diary;
use super::events::SystemEvent;
use super::history::{History, TurnRole};
use super::inventory::Inventory;
use super::journal::Journal;
use super::memory::Memory;
use super::patch::{PatchReject, StatePatch};
use super::powers::Powers;
use super::time::GameTime;
use crate::i18n::Lang;
use crate::rules::SeededRng;

pub const SCHEMA_VERSION: u32 = 2;
pub const DEFAULT_LOCATION: &str = "Дорога";

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GameState {
    schema_version: u32,
    character: Character,
    inventory: Inventory,
    journal: Journal,
    diary: Diary,
    memory: Memory,
    codex: Codex,
    #[serde(default)]
    powers: Powers,
    #[serde(default)]
    chronicle: Chronicle,
    #[serde(default)]
    history: History,
    encounter: Option<Encounter>,
    time: GameTime,
    location: String,
    /// Жанр кампании, заданный при создании мира. Используется для строгого
    /// соблюдения сеттинга Мастером (фэнтези, киберпанк, пост-апокалипсис и т.д.).
    #[serde(default)]
    genre: String,
    /// Язык контента кампании (отдельно от языка UI). Задаётся при создании мира.
    #[serde(default = "default_content_lang")]
    content_lang: Lang,
    rng: SeededRng,
}

fn default_content_lang() -> Lang {
    Lang::Ru
}

impl GameState {
    pub fn new(character: Character, inventory: Inventory) -> Self {
        let mut state = Self {
            schema_version: SCHEMA_VERSION,
            character,
            inventory,
            journal: Journal::default(),
            diary: Diary::default(),
            memory: Memory::default(),
            codex: Codex::default(),
            powers: Powers::default(),
            chronicle: Chronicle::default(),
            history: History::default(),
            encounter: None,
            time: GameTime::start(),
            location: DEFAULT_LOCATION.to_owned(),
            genre: String::new(),
            content_lang: Lang::Ru,
            rng: SeededRng::new(0),
        };
        state.recompute_equipment();
        state
    }

    /// Пересчитывает бонусы характеристик от надетого снаряжения
    /// и убирает обычные предметы, дублирующие снаряжение по имени.
    pub fn recompute_equipment(&mut self) {
        self.inventory.purge_equipment_duplicates();
        let bonus = self.inventory.equipment_bonuses();
        self.character.set_equipment_bonus(bonus);
    }

    /// Фиксирует сид мира: повторный прогон даёт тот же результат.
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.rng = SeededRng::new(seed);
        self
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn character(&self) -> &Character {
        &self.character
    }

    pub(crate) fn character_mut(&mut self) -> &mut Character {
        &mut self.character
    }

    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    pub(crate) fn inventory_mut(&mut self) -> &mut Inventory {
        &mut self.inventory
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    pub(crate) fn journal_mut(&mut self) -> &mut Journal {
        &mut self.journal
    }

    pub fn diary(&self) -> &Diary {
        &self.diary
    }

    pub(crate) fn diary_mut(&mut self) -> &mut Diary {
        &mut self.diary
    }

    pub fn memory(&self) -> &Memory {
        &self.memory
    }

    pub(crate) fn memory_mut(&mut self) -> &mut Memory {
        &mut self.memory
    }

    pub fn codex(&self) -> &Codex {
        &self.codex
    }

    pub(crate) fn codex_mut(&mut self) -> &mut Codex {
        &mut self.codex
    }

    pub fn powers(&self) -> &Powers {
        &self.powers
    }

    pub(crate) fn powers_mut(&mut self) -> &mut Powers {
        &mut self.powers
    }

    pub fn chronicle(&self) -> &Chronicle {
        &self.chronicle
    }

    pub(crate) fn chronicle_mut(&mut self) -> &mut Chronicle {
        &mut self.chronicle
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// Запоминает ход игрока: короткая память для восстановления повествования.
    /// Это журнал действий, а не игровая механика, поэтому он не идёт через патч.
    pub fn record_action(&mut self, action: &str) -> bool {
        self.history.push(self.time, TurnRole::Игрок, action)
    }

    /// Запоминает ответ Мастера, чтобы после перезапуска восстановить сцену.
    pub fn record_reply(&mut self, reply: &str) -> bool {
        self.history.push(self.time, TurnRole::Мастер, reply)
    }

    pub fn encounter(&self) -> Option<&Encounter> {
        self.encounter.as_ref()
    }

    pub(crate) fn take_encounter(&mut self) -> Option<Encounter> {
        self.encounter.take()
    }

    pub(crate) fn set_encounter(&mut self, encounter: Encounter) {
        self.encounter = Some(encounter);
    }

    pub fn location(&self) -> &str {
        &self.location
    }

    pub(crate) fn set_location(&mut self, location: impl Into<String>) {
        self.location = location.into();
    }

    pub fn time(&self) -> GameTime {
        self.time
    }

    pub fn advance_time(&mut self, minutes: u64) {
        self.time.advance(minutes);
    }

    pub fn rng_mut(&mut self) -> &mut SeededRng {
        &mut self.rng
    }

    /// Возвращает жанр кампании (пустая строка, если не задан).
    pub fn genre(&self) -> &str {
        &self.genre
    }

    /// Устанавливает жанр кампании. Вызывается один раз при создании мира.
    pub(crate) fn set_genre(&mut self, genre: impl Into<String>) {
        self.genre = genre.into();
    }

    /// Возвращает язык контента кампании.
    pub fn content_lang(&self) -> Lang {
        self.content_lang
    }

    /// Устанавливает язык контента кампании. Вызывается один раз при создании мира.
    pub(crate) fn set_content_lang(&mut self, lang: Lang) {
        self.content_lang = lang;
    }

    /// Единственный путь мутации состояния извне движка.
    pub fn apply(&mut self, patch: StatePatch) -> Result<Vec<SystemEvent>, Vec<PatchReject>> {
        let events = patch.apply(self).map(|applied| applied.events)?;
        self.recompute_equipment();
        Ok(events)
    }

    /// Один тик мира: пока двигает только время, симуляции подключаются в фазе 5.
    pub fn tick(&mut self, minutes: u64) {
        self.advance_time(minutes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::class::Class;
    use crate::domain::patch::{FactSpec, QuestSpec};
    use crate::rules::Rng;

    fn state() -> GameState {
            let hero = Character::with_base("Кейл", Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
                .expect("валидный герой");
            GameState::new(hero, Inventory::new(30.0))
    }

    #[test]
    fn new_state_has_schema_and_start_time() {
        let state = state();
        assert_eq!(state.schema_version(), SCHEMA_VERSION);
        assert_eq!(state.time().day(), 1);
        assert_eq!(state.time().hour(), 8);
        assert_eq!(state.character().name(), "Кейл");
        assert_eq!(state.location(), DEFAULT_LOCATION);
    }

    #[test]
    fn tick_advances_time() {
        let mut state = state();
        state.tick(24 * 60);
        assert_eq!(state.time().day(), 2);
    }

    #[test]
    fn apply_routes_through_patch() {
        let mut state = state();
        state
            .apply(StatePatch {
                quests_add: vec![QuestSpec {
                    title: "Найти ключ".to_owned(),
                    objectives: vec![],
                }],
                ..StatePatch::default()
            })
            .expect("патч валиден");
        assert_eq!(state.journal().quests().len(), 1);
    }

    #[test]
    fn state_survives_json_roundtrip() {
        let mut state = state();
        state.advance_time(90);
        state
            .apply(StatePatch {
                memory_add: vec![FactSpec {
                    key: "ключ".to_owned(),
                    statement: "Ключ найден".to_owned(),
                    importance: 3,
                }],
                ..StatePatch::default()
            })
            .expect("патч валиден");

        let json = serde_json::to_string(&state).expect("сериализация");
        let restored: GameState = serde_json::from_str(&json).expect("десериализация");
        assert_eq!(restored, state);
    }

    #[test]
    fn same_seed_same_state() {
        let mut first = state().with_seed(9);
        let mut second = state().with_seed(9);
        let a: Vec<u8> = (0..8).map(|_| first.rng_mut().roll_d20()).collect();
        let b: Vec<u8> = (0..8).map(|_| second.rng_mut().roll_d20()).collect();
        assert_eq!(a, b);
    }
}
