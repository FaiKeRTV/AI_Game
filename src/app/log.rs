//! Общая лента повествования: реплики Мастера, ходы игрока и события движка.
//!
//! Диапазоны маркеров считаются один раз при добавлении записи и хранятся
//! рядом с текстом: в кадре нет ни парсинга, ни повторного поиска по кодексу.

use uuid::Uuid;

use crate::domain::events::{CombatEvent, SystemEvent};
use crate::i18n::Lang;
use crate::rules::codex_match::TextSpan;

use super::text;

/// Больше записей держать незачем: лента не должна расти бесконечно.
pub const LOG_LIMIT: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogKind {
    /// Нарратив Мастера: текст линкуется по кодексу.
    Master,
    /// Действие игрока.
    Player,
    /// Системное сообщение движка.
    System,
    /// Строка боевого лога.
    Combat,
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    kind: LogKind,
    text: String,
    spans: Vec<TextSpan>,
}

impl LogEntry {
    pub fn kind(&self) -> LogKind {
        self.kind
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn spans(&self) -> &[TextSpan] {
        &self.spans
    }
}

#[derive(Debug, Default)]
pub struct NarrativeLog {
    entries: Vec<LogEntry>,
}

impl NarrativeLog {
    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Нарратив Мастера вместе с готовыми диапазонами маркеров.
    pub fn push_master(&mut self, text: impl Into<String>, spans: Vec<TextSpan>) {
        self.push(LogKind::Master, text.into(), spans);
    }

    pub fn push_player(&mut self, text: impl Into<String>) {
        self.push(LogKind::Player, text.into(), Vec::new());
    }

    /// Системная строка без линковки: маркеры в системных сообщениях не ставятся.
    pub fn push_note(&mut self, text: impl Into<String>) {
        self.push(LogKind::System, text.into(), Vec::new());
    }

    pub fn push_system(&mut self, lang: Lang, event: &SystemEvent) {
        self.push_note(text::system_event(lang, event));
    }

    pub fn push_combat(
        &mut self,
        lang: Lang,
        event: &CombatEvent,
        name_of: &dyn Fn(Uuid) -> String,
    ) {
        let line = text::combat_event(lang, event, name_of);
        self.push(LogKind::Combat, line, Vec::new());
    }

    fn push(&mut self, kind: LogKind, text: String, spans: Vec<TextSpan>) {
        self.entries.push(LogEntry { kind, text, spans });
        if self.entries.len() > LOG_LIMIT {
            let extra = self.entries.len() - LOG_LIMIT;
            self.entries.drain(..extra);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::codex::CodexKind;
    use crate::domain::combat::encounter::Outcome;

    #[test]
    fn master_text_keeps_spans_and_player_text_does_not() {
        let mut log = NarrativeLog::default();
        log.push_master(
            "Дорн ждёт вас",
            vec![TextSpan {
                start: 0,
                end: 4,
                entry: Uuid::from_u128(7),
                kind: CodexKind::Npc,
            }],
        );
        log.push_player("Иду к Дорну");

        assert_eq!(log.len(), 2);
        assert_eq!(log.entries()[0].kind(), LogKind::Master);
        assert_eq!(log.entries()[0].spans().len(), 1);
        assert_eq!(log.entries()[1].kind(), LogKind::Player);
        assert!(log.entries()[1].spans().is_empty());
    }

    #[test]
    fn system_events_are_localized() {
        let event = SystemEvent::TimeAdvanced { minutes: 10 };
        let mut ru = NarrativeLog::default();
        let mut en = NarrativeLog::default();
        ru.push_system(Lang::Ru, &event);
        en.push_system(Lang::En, &event);
        assert_ne!(ru.entries()[0].text(), en.entries()[0].text());
        assert!(ru.entries()[0].spans().is_empty());
    }

    #[test]
    fn combat_lines_resolve_names() {
        let mut log = NarrativeLog::default();
        let event = CombatEvent::Finished {
            outcome: Outcome::Победа,
        };
        log.push_combat(Lang::Ru, &event, &|_| "Кейл".to_owned());
        assert_eq!(log.entries()[0].kind(), LogKind::Combat);
        assert!(log.entries()[0].text().contains("Победа"));
    }

    #[test]
    fn old_entries_are_evicted() {
        let mut log = NarrativeLog::default();
        for index in 0..LOG_LIMIT + 10 {
            log.push_note(format!("строка {index}"));
        }
        assert_eq!(log.len(), LOG_LIMIT);
        assert_eq!(log.entries()[0].text(), "строка 10");
    }
}
