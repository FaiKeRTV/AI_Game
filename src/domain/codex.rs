//! Кодекс: реестр сущностей, псевдонимов и известных фактов.
//!
//! Ссылки на сущности в тексте строятся движком по этому реестру:
//! [`Codex::find_spans`] отдаёт диапазоны, UI рисует маркеры.

use uuid::Uuid;

use super::time::GameTime;
use crate::rules::codex_match::{self, AliasRef, MatchOptions, TextSpan};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CodexKind {
    Npc,
    Faction,
    Location,
    Item,
    Holding,
    Quest,
    Deity,
    Lore,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CodexEntry {
    id: Uuid,
    kind: CodexKind,
    title: String,
    aliases: Vec<String>,
    summary: String,
    body: String,
    known_facts: Vec<Uuid>,
    first_seen_at: Option<GameTime>,
    first_seen_where: Option<String>,
    mentions: u32,
    revealed: bool,
}

impl CodexEntry {
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn kind(&self) -> CodexKind {
        self.kind
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    pub fn summary(&self) -> &str {
        &self.summary
    }

    pub fn body(&self) -> &str {
        &self.body
    }

    pub fn known_facts(&self) -> &[Uuid] {
        &self.known_facts
    }

    pub fn first_seen_at(&self) -> Option<GameTime> {
        self.first_seen_at
    }

    pub fn first_seen_where(&self) -> Option<&str> {
        self.first_seen_where.as_deref()
    }

    pub fn mentions(&self) -> u32 {
        self.mentions
    }

    pub fn revealed(&self) -> bool {
        self.revealed
    }
}

pub const MAX_SUMMARY_CHARS: usize = 120;
pub const MAX_BODY_CHARS: usize = 1200;
pub const MAX_ALIAS_CHARS: usize = 40;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CodexError {
    #[error("название записи не может быть пустым")]
    EmptyTitle,
    #[error("запись уже есть: {0}")]
    DuplicateTitle(String),
    #[error("сводка длиннее {MAX_SUMMARY_CHARS} символов")]
    SummaryTooLong,
    #[error("описание длиннее {MAX_BODY_CHARS} символов")]
    BodyTooLong,
    #[error("псевдоним не может быть пустым")]
    EmptyAlias,
    #[error("псевдоним длиннее {MAX_ALIAS_CHARS} символов")]
    AliasTooLong,
    #[error("псевдоним уже занят: {0}")]
    AliasConflict(String),
    #[error("нарицательное слово нельзя сделать псевдонимом: {0}")]
    StopWord(String),
    #[error("запись не найдена: {0}")]
    EntryNotFound(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Codex {
    entries: Vec<CodexEntry>,
    seq: u64,
}

impl Codex {
    pub fn entries(&self) -> &[CodexEntry] {
        &self.entries
    }

    pub fn entry(&self, title: &str) -> Option<&CodexEntry> {
        let needle = normalize(title);
        self.entries
            .iter()
            .find(|entry| normalize(&entry.title) == needle)
    }

    pub fn add_entry(
        &mut self,
        kind: CodexKind,
        title: &str,
        summary: &str,
        body: &str,
    ) -> Result<Uuid, CodexError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(CodexError::EmptyTitle);
        }
        if self.entry(title).is_some() {
            return Err(CodexError::DuplicateTitle(title.to_owned()));
        }
        let summary = summary.trim();
        if summary.chars().count() > MAX_SUMMARY_CHARS {
            return Err(CodexError::SummaryTooLong);
        }
        let body = body.trim();
        if body.chars().count() > MAX_BODY_CHARS {
            return Err(CodexError::BodyTooLong);
        }

        self.seq += 1;
        let id = Uuid::from_u128(u128::from(self.seq));
        self.entries.push(CodexEntry {
            id,
            kind,
            title: title.to_owned(),
            aliases: vec![title.to_owned()],
            summary: summary.to_owned(),
            body: body.to_owned(),
            known_facts: Vec::new(),
            first_seen_at: None,
            first_seen_where: None,
            mentions: 0,
            revealed: false,
        });
        Ok(id)
    }

    pub fn add_alias(&mut self, title: &str, alias: &str) -> Result<(), CodexError> {
        let alias = alias.trim();
        if alias.is_empty() {
            return Err(CodexError::EmptyAlias);
        }
        if alias.chars().count() > MAX_ALIAS_CHARS {
            return Err(CodexError::AliasTooLong);
        }
        if codex_match::STOP_WORDS
            .iter()
            .any(|word| normalize(word) == normalize(alias))
        {
            return Err(CodexError::StopWord(alias.to_owned()));
        }

        let needle = normalize(title);
        let id = self
            .entries
            .iter()
            .find(|entry| normalize(&entry.title) == needle)
            .map(|entry| entry.id)
            .ok_or_else(|| CodexError::EntryNotFound(title.to_owned()))?;

        let alias_norm = normalize(alias);
        for entry in &self.entries {
            if entry.id == id {
                continue;
            }
            if entry
                .aliases
                .iter()
                .any(|known| normalize(known) == alias_norm)
            {
                return Err(CodexError::AliasConflict(alias.to_owned()));
            }
        }

        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or_else(|| CodexError::EntryNotFound(title.to_owned()))?;
        if !entry
            .aliases
            .iter()
            .any(|known| normalize(known) == alias_norm)
        {
            entry.aliases.push(alias.to_owned());
        }
        Ok(())
    }

    /// Открывает запись игроку: до этого момента ссылки на неё не строятся.
    pub fn reveal(&mut self, title: &str, at: GameTime, location: Option<&str>) -> bool {
        let needle = normalize(title);
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| normalize(&entry.title) == needle)
        else {
            return false;
        };
        entry.revealed = true;
        if entry.first_seen_at.is_none() {
            entry.first_seen_at = Some(at);
            entry.first_seen_where = location.map(ToOwned::to_owned);
        }
        true
    }

    pub fn record_mention(&mut self, title: &str) {
        let needle = normalize(title);
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| normalize(&entry.title) == needle)
        {
            entry.mentions = entry.mentions.saturating_add(1);
        }
    }

    pub fn attach_fact(&mut self, title: &str, fact: Uuid) {
        let needle = normalize(title);
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| normalize(&entry.title) == needle)
            && !entry.known_facts.contains(&fact)
        {
            entry.known_facts.push(fact);
        }
    }

    /// Ищет упоминания раскрытых записей в тексте.
    pub fn find_spans(&self, text: &str, options: &MatchOptions) -> Vec<TextSpan> {
        let aliases: Vec<AliasRef<'_>> = self
            .entries
            .iter()
            .filter(|entry| entry.revealed)
            .flat_map(|entry| {
                entry.aliases.iter().map(move |alias| AliasRef {
                    entry: entry.id,
                    alias: alias.as_str(),
                    kind: entry.kind,
                    place: entry.first_seen_where.as_deref(),
                    weight: entry.mentions,
                })
            })
            .collect();
        codex_match::find_spans(text, &aliases, options)
    }
}

fn normalize(value: &str) -> String {
    value
        .trim()
        .chars()
        .map(|c| match c {
            'ё' | 'Ё' => 'е',
            other => other.to_lowercase().next().unwrap_or(other),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codex_with_dorn() -> (Codex, Uuid) {
        let mut codex = Codex::default();
        let id = codex
            .add_entry(CodexKind::Npc, "Дорн", "трактирщик", "")
            .expect("запись создана");
        (codex, id)
    }

    #[test]
    fn entry_titles_are_unique_and_validated() {
        let mut codex = Codex::default();
        codex
            .add_entry(CodexKind::Npc, "Дорн", "трактирщик", "")
            .expect("запись создана");
        assert_eq!(
            codex.add_entry(CodexKind::Npc, " дорн ", "", ""),
            Err(CodexError::DuplicateTitle("дорн".to_owned()))
        );
        assert_eq!(
            codex.add_entry(CodexKind::Npc, " ", "", ""),
            Err(CodexError::EmptyTitle)
        );
        let long = "я".repeat(MAX_SUMMARY_CHARS + 1);
        assert_eq!(
            codex.add_entry(CodexKind::Item, "Ключ", &long, ""),
            Err(CodexError::SummaryTooLong)
        );
    }

    #[test]
    fn aliases_are_validated() {
        let (mut codex, _) = codex_with_dorn();
        codex
            .add_alias("Дорн", "хозяин Ключа")
            .expect("псевдоним добавлен");
        assert_eq!(
            codex.add_alias("Дорн", "трактирщик"),
            Err(CodexError::StopWord("трактирщик".to_owned()))
        );
        assert_eq!(codex.add_alias("Дорн", " "), Err(CodexError::EmptyAlias));
        assert_eq!(
            codex.add_alias("Нет такого", "кто-то"),
            Err(CodexError::EntryNotFound("Нет такого".to_owned()))
        );
    }

    #[test]
    fn alias_conflict_is_reported() {
        let mut codex = Codex::default();
        codex
            .add_entry(CodexKind::Npc, "Дорн", "", "")
            .expect("запись создана");
        codex
            .add_entry(CodexKind::Npc, "Марта", "", "")
            .expect("запись создана");
        assert_eq!(
            codex.add_alias("Марта", "Дорн"),
            Err(CodexError::AliasConflict("Дорн".to_owned()))
        );
    }

    #[test]
    fn unrevealed_entries_are_not_linked() {
        let (mut codex, _) = codex_with_dorn();
        let options = MatchOptions::default();
        assert!(codex.find_spans("Дорн кивнул", &options).is_empty());

        codex.reveal("Дорн", GameTime::start(), Some("Таверна"));
        let spans = codex.find_spans("Дорн кивнул", &options);
        assert_eq!(spans.len(), 1);
        assert_eq!(&"Дорн кивнул"[spans[0].start..spans[0].end], "Дорн");
    }

    #[test]
    fn facts_are_attached_once() {
        let (mut codex, fact) = codex_with_dorn();
        codex.attach_fact("Дорн", fact);
        codex.attach_fact("Дорн", fact);
        assert_eq!(
            codex.entry("Дорн").expect("запись есть").known_facts(),
            &[fact]
        );
    }

    #[test]
    fn reveal_sets_first_seen_once() {
        let (mut codex, _) = codex_with_dorn();
        let first = GameTime::from_minutes(100);
        codex.reveal("Дорн", first, Some("Таверна"));
        codex.reveal("Дорн", GameTime::from_minutes(500), Some("Кухня"));
        let entry = codex.entry("Дорн").expect("запись есть");
        assert_eq!(entry.first_seen_at(), Some(first));
        assert_eq!(entry.first_seen_where(), Some("Таверна"));
    }
}
