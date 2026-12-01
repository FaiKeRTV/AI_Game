//! Реестр фактов мира.
//!
//! Инварианты: `key` нормализован и уникален среди активных фактов,
//! `importance` в `1..=5`, устаревший факт получает `superseded_by`, а не удаляется.

use uuid::Uuid;

use super::time::GameTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FactSource {
    Движок,
    ИИ,
    Игрок,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MemoryFact {
    id: Uuid,
    seq: u64,
    key: String,
    statement: String,
    importance: u8,
    source: FactSource,
    created_at: GameTime,
    uses: u32,
    pinned: bool,
    superseded_by: Option<Uuid>,
}

impl MemoryFact {
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn statement(&self) -> &str {
        &self.statement
    }

    pub fn importance(&self) -> u8 {
        self.importance
    }

    pub fn source(&self) -> FactSource {
        self.source
    }

    pub fn created_at(&self) -> GameTime {
        self.created_at
    }

    pub fn uses(&self) -> u32 {
        self.uses
    }

    pub fn pinned(&self) -> bool {
        self.pinned
    }

    pub fn superseded_by(&self) -> Option<Uuid> {
        self.superseded_by
    }

    pub fn is_active(&self) -> bool {
        self.superseded_by.is_none()
    }
}

pub const MEMORY_LIMIT: usize = 5000;
pub const MAX_STATEMENT_CHARS: usize = 300;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MemoryError {
    #[error("пустой ключ факта")]
    EmptyKey,
    #[error("пустое утверждение факта")]
    EmptyStatement,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Memory {
    facts: Vec<MemoryFact>,
    seq: u64,
}

impl Memory {
    pub fn facts(&self) -> &[MemoryFact] {
        &self.facts
    }

    pub fn active(&self) -> impl Iterator<Item = &MemoryFact> {
        self.facts.iter().filter(|fact| fact.is_active())
    }

    pub fn find(&self, key: &str) -> Option<&MemoryFact> {
        let needle = normalize_key(key);
        self.facts
            .iter()
            .find(|fact| fact.is_active() && fact.key == needle)
    }

    /// Записывает факт. Повтор ключа обновляет утверждение, а не создаёт дубль.
    pub fn record(
        &mut self,
        key: &str,
        statement: &str,
        importance: u8,
        source: FactSource,
        at: GameTime,
    ) -> Result<Uuid, MemoryError> {
        let key = normalize_key(key);
        if key.is_empty() {
            return Err(MemoryError::EmptyKey);
        }
        let statement = statement.trim();
        if statement.is_empty() {
            return Err(MemoryError::EmptyStatement);
        }
        let importance = importance.clamp(1, 5);
        let statement = truncate(statement, MAX_STATEMENT_CHARS);

        if let Some(existing) = self
            .facts
            .iter_mut()
            .find(|fact| fact.is_active() && fact.key == key)
        {
            existing.statement = statement;
            existing.importance = existing.importance.max(importance);
            return Ok(existing.id);
        }

        // Похожий ключ — то же событие: заменяем факт, а не плодим дубль.
        if let Some(previous_id) = self
            .facts
            .iter()
            .find(|fact| fact.is_active() && keys_are_close(&fact.key, &key))
            .map(|fact| fact.id)
        {
            let new_id = self.push_fact(key, statement, importance, source, at);
            if let Some(previous) = self.facts.iter_mut().find(|fact| fact.id == previous_id) {
                previous.superseded_by = Some(new_id);
            }
            return Ok(new_id);
        }

        Ok(self.push_fact(key, statement, importance, source, at))
    }

    fn push_fact(
        &mut self,
        key: String,
        statement: String,
        importance: u8,
        source: FactSource,
        at: GameTime,
    ) -> Uuid {
        self.seq += 1;
        let id = Uuid::from_u128(u128::from(self.seq));
        self.facts.push(MemoryFact {
            id,
            seq: self.seq,
            key,
            statement,
            importance,
            source,
            created_at: at,
            uses: 0,
            pinned: false,
            superseded_by: None,
        });
        self.prune();
        id
    }

    /// Помечает старое утверждение устаревшим и пишет новое: история остаётся.
    pub fn supersede(
        &mut self,
        key: &str,
        statement: &str,
        importance: u8,
        source: FactSource,
        at: GameTime,
    ) -> Result<Uuid, MemoryError> {
        let key = normalize_key(key);
        if key.is_empty() {
            return Err(MemoryError::EmptyKey);
        }
        let statement = statement.trim();
        if statement.is_empty() {
            return Err(MemoryError::EmptyStatement);
        }
        let importance = importance.clamp(1, 5);
        let statement = truncate(statement, MAX_STATEMENT_CHARS);

        let previous: Vec<Uuid> = self
            .facts
            .iter()
            .filter(|fact| fact.is_active() && fact.key == key)
            .map(|fact| fact.id)
            .collect();

        let new_id = self.push_fact(key, statement, importance, source, at);
        for id in previous {
            if let Some(fact) = self.facts.iter_mut().find(|fact| fact.id == id) {
                fact.superseded_by = Some(new_id);
            }
        }
        Ok(new_id)
    }

    pub fn pin(&mut self, key: &str) -> bool {
        let needle = normalize_key(key);
        match self
            .facts
            .iter_mut()
            .find(|fact| fact.is_active() && fact.key == needle)
        {
            Some(fact) => {
                fact.pinned = true;
                true
            }
            None => false,
        }
    }

    /// Отмечает факт использованным в промпте.
    pub fn touch(&mut self, id: Uuid) {
        if let Some(fact) = self.facts.iter_mut().find(|fact| fact.id == id) {
            fact.uses = fact.uses.saturating_add(1);
        }
    }

    fn prune(&mut self) {
        while self.facts.len() > MEMORY_LIMIT {
            let candidate = self
                .facts
                .iter()
                .enumerate()
                .filter(|(_, fact)| !fact.pinned)
                .min_by_key(|(_, fact)| (fact.importance, fact.uses, fact.seq))
                .map(|(index, _)| index);
            let Some(index) = candidate else {
                return;
            };
            self.facts.remove(index);
        }
    }
}

/// Ключи считаются одним событием, если один продолжает другой:
/// `ignatius_dead` и `ignatius_death` — дубль, а `ключ найден` и `ключ потерян` — нет.
fn keys_are_close(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    let common = left_chars
        .iter()
        .zip(&right_chars)
        .take_while(|(a, b)| a == b)
        .count();
    if common < 5 {
        return false;
    }

    // Расхождение должно быть коротким словом: «ignatius_dea» + «d» / «th»,
    // а не «факт_1» и «факт_2» с разными цифрами.
    let left_tail = &left_chars[common..];
    let right_tail = &right_chars[common..];
    let is_word = |tail: &[char]| tail.len() <= 4 && tail.iter().all(|c| c.is_alphabetic());
    is_word(left_tail) && is_word(right_tail) && !(left_tail.is_empty() && right_tail.is_empty())
}

pub fn normalize_key(key: &str) -> String {
    key.split_whitespace()
        .map(|word| {
            word.chars()
                .map(|c| match c {
                    'ё' | 'Ё' => 'е',
                    other => other.to_lowercase().next().unwrap_or(other),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("_")
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    text.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_normalized() {
        assert_eq!(
            normalize_key("  Основан  Вольный Тарн "),
            "основан_вольный_тарн"
        );
        assert_eq!(normalize_key("Ёлка"), "елка");
    }

    #[test]
    fn similar_keys_do_not_duplicate_facts() {
        let mut memory = Memory::default();
        memory
            .record(
                "ignatius_dead",
                "Игнатиус мёртв",
                4,
                FactSource::Игрок,
                GameTime::start(),
            )
            .expect("факт записан");
        memory
            .record(
                "ignatius_death",
                "Игнатиус убит у дороги",
                4,
                FactSource::Игрок,
                GameTime::start(),
            )
            .expect("факт записан");

        assert_eq!(memory.active().count(), 1, "активен только один факт");
        assert_eq!(memory.facts().len(), 2, "история замены сохранена");
        assert_eq!(
            memory.active().next().expect("факт есть").key,
            "ignatius_death"
        );
    }

    #[test]
    fn record_dedupes_by_key() {
        let mut memory = Memory::default();
        let at = GameTime::start();
        let first = memory
            .record(
                "основан_тарн",
                "Игрок основал Тарн",
                5,
                FactSource::Движок,
                at,
            )
            .expect("факт записан");
        let second = memory
            .record(
                "Основан Тарн",
                "Игрок основал Тарн у реки",
                3,
                FactSource::ИИ,
                at,
            )
            .expect("факт обновлён");
        assert_eq!(first, second);
        assert_eq!(memory.facts().len(), 1);
        assert_eq!(memory.facts()[0].importance(), 5);
        assert!(memory.facts()[0].statement().contains("у реки"));
    }

    #[test]
    fn supersede_keeps_history() {
        let mut memory = Memory::default();
        let at = GameTime::start();
        let old = memory
            .record("тарн_статус", "Тарн процветает", 4, FactSource::Движок, at)
            .expect("факт записан");
        let new = memory
            .supersede("тарн_статус", "Тарн в упадке", 4, FactSource::Движок, at)
            .expect("факт заменён");

        assert_eq!(memory.facts().len(), 2);
        let old_fact = memory
            .facts()
            .iter()
            .find(|fact| fact.id() == old)
            .expect("старый факт");
        assert_eq!(old_fact.superseded_by(), Some(new));
        assert!(!old_fact.is_active());
        assert_eq!(memory.active().count(), 1);
        assert_eq!(
            memory.find("тарн_статус").expect("активный").statement(),
            "Тарн в упадке"
        );
    }

    #[test]
    fn empty_inputs_are_rejected() {
        let mut memory = Memory::default();
        assert_eq!(
            memory.record("   ", "текст", 3, FactSource::ИИ, GameTime::start()),
            Err(MemoryError::EmptyKey)
        );
        assert_eq!(
            memory.record("ключ", "   ", 3, FactSource::ИИ, GameTime::start()),
            Err(MemoryError::EmptyStatement)
        );
    }

    #[test]
    fn importance_is_clamped() {
        let mut memory = Memory::default();
        memory
            .record("ключ", "факт", 42, FactSource::ИИ, GameTime::start())
            .expect("факт записан");
        assert_eq!(memory.facts()[0].importance(), 5);
    }

    #[test]
    fn statement_is_truncated() {
        let mut memory = Memory::default();
        let long = "я".repeat(MAX_STATEMENT_CHARS + 20);
        memory
            .record("ключ", &long, 2, FactSource::ИИ, GameTime::start())
            .expect("факт записан");
        assert_eq!(
            memory.facts()[0].statement().chars().count(),
            MAX_STATEMENT_CHARS
        );
    }
}
