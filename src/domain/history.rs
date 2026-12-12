//! Журнал ходов: что герой делал и что ответил Мастер.
//!
//! Нужен, чтобы после перезапуска повествование начиналось не с пустого
//! места: приложение поднимает последние обмены репликами в ленту и в
//! контекст Мастера. Инварианты: пустые записи не пишутся, повторы в одну
//! минуту схлопываются, лимит 120 с вытеснением старых.

use super::time::GameTime;

/// Сколько записей помнит журнал (примерно 60 обменов репликами).
pub const HISTORY_LIMIT: usize = 120;
/// Предел текста записи в символах.
pub const MAX_TEXT_CHARS: usize = 600;

/// Кто произнёс запись.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TurnRole {
    /// Ход игрока: действие героя.
    #[default]
    Игрок,
    /// Ответ Мастера: нарратив сцены.
    Мастер,
}

impl TurnRole {
    pub fn label(self) -> &'static str {
        match self {
            TurnRole::Игрок => "Игрок",
            TurnRole::Мастер => "Мастер",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TurnRecord {
    at: GameTime,
    /// Старые сейвы писали только ходы игрока: поле появилось позже.
    #[serde(default)]
    role: TurnRole,
    #[serde(alias = "action")]
    text: String,
}

impl TurnRecord {
    pub fn at(&self) -> GameTime {
        self.at
    }

    pub fn role(&self) -> TurnRole {
        self.role
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_player(&self) -> bool {
        self.role == TurnRole::Игрок
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct History {
    records: Vec<TurnRecord>,
}

impl History {
    pub fn records(&self) -> &[TurnRecord] {
        &self.records
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Последние `count` записей в порядке совершения.
    pub fn recent(&self, count: usize) -> &[TurnRecord] {
        let start = self.records.len().saturating_sub(count);
        &self.records[start..]
    }

    /// Последние `count` ходов игрока вместе с ответами Мастера после них.
    pub fn recent_exchanges(&self, count: usize) -> &[TurnRecord] {
        let mut seen = 0;
        let mut start = self.records.len();
        for (index, record) in self.records.iter().enumerate().rev() {
            if record.is_player() {
                seen += 1;
                start = index;
                if seen >= count {
                    break;
                }
            }
        }
        if seen == 0 {
            return &[];
        }
        &self.records[start..]
    }

    /// Считает, сколько раз подряд игрок повторял одно и то же действие (по тексту).
    /// Сравнивает последние ходы игрока: если последние N ходов идентичны — возвращает N.
    pub fn count_repeated_action(&self, action_text: &str) -> usize {
        let normalized = action_text.trim().to_lowercase();
        let mut count = 0;
        for record in self.records.iter().rev() {
            if !record.is_player() {
                break; // прерываем на ответе Мастера
            }
            if record.text().trim().to_lowercase() == normalized {
                count += 1;
            } else {
                break;
            }
        }
        count
    }

    /// Записывает реплику; пустой текст и повтор той же роли в ту же минуту
    /// игнорируются. Возвращает `true`, если запись добавлена.
    pub fn push(&mut self, at: GameTime, role: TurnRole, text: &str) -> bool {
        let text = truncate(text, MAX_TEXT_CHARS);
        if text.is_empty() {
            return false;
        }
        if let Some(last) = self.records.last()
            && last.role == role
            && last.text == text
            && last.at.minutes() == at.minutes()
        {
            return false;
        }

        self.records.push(TurnRecord { at, role, text });
        while self.records.len() > HISTORY_LIMIT {
            self.records.remove(0);
        }
        true
    }
}

fn truncate(text: &str, limit: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= limit {
        return trimmed.to_owned();
    }
    trimmed.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_records_are_ignored() {
        let mut history = History::default();
        assert!(!history.push(GameTime::start(), TurnRole::Игрок, "   "));
        assert!(history.is_empty());
    }

    #[test]
    fn repeats_in_the_same_minute_collapse() {
        let mut history = History::default();
        let at = GameTime::start();
        assert!(history.push(at, TurnRole::Игрок, "Иду к мосту"));
        assert!(!history.push(at, TurnRole::Игрок, "Иду к мосту"));
        assert!(history.push(at, TurnRole::Мастер, "Мост скрипит"));
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn recent_returns_the_tail_in_order() {
        let mut history = History::default();
        for index in 0..15 {
            history.push(
                GameTime::from_minutes(index),
                TurnRole::Игрок,
                &format!("ход {index}"),
            );
        }
        let tail = history.recent(10);
        assert_eq!(tail.len(), 10);
        assert_eq!(tail[0].text(), "ход 5");
        assert_eq!(tail[9].text(), "ход 14");
    }

    #[test]
    fn exchanges_include_master_replies() {
        let mut history = History::default();
        for index in 0..12 {
            let at = GameTime::from_minutes(index);
            history.push(at, TurnRole::Игрок, &format!("ход {index}"));
            history.push(at, TurnRole::Мастер, &format!("ответ {index}"));
        }

        let tail = history.recent_exchanges(10);
        assert_eq!(tail.len(), 20);
        assert_eq!(tail[0].text(), "ход 2");
        assert_eq!(tail[0].role(), TurnRole::Игрок);
        assert_eq!(tail[1].text(), "ответ 2");
        assert_eq!(tail[1].role(), TurnRole::Мастер);
        assert_eq!(tail.last().expect("запись есть").text(), "ответ 11");
    }

    #[test]
    fn old_records_are_evicted_and_text_is_clamped() {
        let mut history = History::default();
        for index in 0..HISTORY_LIMIT + 5 {
            history.push(
                GameTime::from_minutes(index as u64),
                TurnRole::Игрок,
                &format!("ход {index}"),
            );
        }
        assert_eq!(history.len(), HISTORY_LIMIT);
        assert_eq!(history.records()[0].text(), "ход 5");

        let long = "а".repeat(MAX_TEXT_CHARS + 20);
        history.push(GameTime::from_minutes(10_000), TurnRole::Игрок, &long);
        assert_eq!(
            history
                .records()
                .last()
                .expect("запись есть")
                .text()
                .chars()
                .count(),
            MAX_TEXT_CHARS
        );
    }

    #[test]
    fn old_saves_with_action_field_still_load() {
        let json = r#"{"records":[{"at":{"total_minutes":480},"action":"Осмотреться"}]}"#;
        let history: History = serde_json::from_str(json).expect("старый сейв читается");
        assert_eq!(history.len(), 1);
        assert_eq!(history.records()[0].text(), "Осмотреться");
        assert_eq!(history.records()[0].role(), TurnRole::Игрок);
    }

    #[test]
    fn history_survives_json_roundtrip() {
        let mut history = History::default();
        history.push(GameTime::start(), TurnRole::Игрок, "Осмотреться");
        history.push(GameTime::start(), TurnRole::Мастер, "Таверна пуста");
        let json = serde_json::to_string(&history).expect("сериализация");
        let back: History = serde_json::from_str(&json).expect("десериализация");
        assert_eq!(history, back);
    }
}
