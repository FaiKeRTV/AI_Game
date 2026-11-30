//! Дневник героя: лента событий по игровым датам.
//!
//! Инварианты: записи отсортированы по `(at, seq)`, повторы схлопываются
//! в пределах игрового дня, лимит 2000 с вытеснением старых `auto && !pinned`.

use uuid::Uuid;

use super::time::GameTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DiaryKind {
    Сюжет,
    Бой,
    Встреча,
    Находка,
    Задание,
    Путешествие,
    Владение,
    Война,
    Заметка,
    Системное,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DiaryEntry {
    id: Uuid,
    seq: u64,
    at: GameTime,
    kind: DiaryKind,
    title: String,
    text: String,
    location: Option<String>,
    pinned: bool,
    auto: bool,
}

impl DiaryEntry {
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn at(&self) -> GameTime {
        self.at
    }

    pub fn kind(&self) -> DiaryKind {
        self.kind
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn location(&self) -> Option<&str> {
        self.location.as_deref()
    }

    pub fn pinned(&self) -> bool {
        self.pinned
    }

    pub fn is_auto(&self) -> bool {
        self.auto
    }
}

pub const DIARY_LIMIT: usize = 2000;
pub const MAX_TEXT_CHARS: usize = 400;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Diary {
    entries: Vec<DiaryEntry>,
    seq: u64,
}

impl Diary {
    pub fn entries(&self) -> &[DiaryEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Добавляет запись, схлопывая повтор того же события в пределах дня.
    pub fn push(
        &mut self,
        at: GameTime,
        kind: DiaryKind,
        title: &str,
        text: &str,
        location: Option<&str>,
        auto: bool,
    ) -> Uuid {
        let text = truncate(text, MAX_TEXT_CHARS);

        if auto {
            let day = at.day();
            if let Some(existing) = self.entries.iter_mut().rev().find(|entry| {
                entry.auto
                    && entry.kind == kind
                    && entry.title == title
                    && entry.location.as_deref() == location
                    && entry.at.day() == day
            }) {
                if !text.is_empty() {
                    existing.text = text;
                }
                return existing.id;
            }
        }

        self.seq += 1;
        let entry = DiaryEntry {
            id: Uuid::from_u128(u128::from(self.seq)),
            seq: self.seq,
            at,
            kind,
            title: title.trim().to_owned(),
            text,
            location: location.map(ToOwned::to_owned),
            pinned: false,
            auto,
        };
        let key = (entry.at.minutes(), entry.seq);
        let index = self
            .entries
            .partition_point(|existing| (existing.at.minutes(), existing.seq) <= key);
        let id = entry.id;
        self.entries.insert(index, entry);
        self.prune();
        id
    }

    pub fn pin(&mut self, id: Uuid) -> bool {
        match self.entries.iter_mut().find(|entry| entry.id == id) {
            Some(entry) => {
                entry.pinned = true;
                true
            }
            None => false,
        }
    }

    fn prune(&mut self) {
        while self.entries.len() > DIARY_LIMIT {
            let Some(index) = self
                .entries
                .iter()
                .position(|entry| entry.auto && !entry.pinned)
            else {
                return;
            };
            self.entries.remove(index);
        }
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
    fn entries_are_sorted_by_time() {
        let mut diary = Diary::default();
        let later = GameTime::from_minutes(200);
        let earlier = GameTime::from_minutes(100);
        diary.push(later, DiaryKind::Сюжет, "Позже", "", None, true);
        diary.push(earlier, DiaryKind::Сюжет, "Раньше", "", None, true);
        assert_eq!(diary.entries()[0].title(), "Раньше");
        assert_eq!(diary.entries()[1].title(), "Позже");
    }

    #[test]
    fn repeats_collapse_within_day() {
        let mut diary = Diary::default();
        let at = GameTime::from_minutes(100);
        let first = diary.push(at, DiaryKind::Находка, "Ключ", "нашли", None, true);
        let second = diary.push(
            GameTime::from_minutes(300),
            DiaryKind::Находка,
            "Ключ",
            "спрятали",
            None,
            true,
        );
        assert_eq!(first, second);
        assert_eq!(diary.len(), 1);
        assert_eq!(diary.entries()[0].text(), "спрятали");
    }

    #[test]
    fn same_event_on_next_day_is_new_entry() {
        let mut diary = Diary::default();
        diary.push(
            GameTime::from_minutes(100),
            DiaryKind::Встреча,
            "Дорн",
            "",
            None,
            true,
        );
        diary.push(
            GameTime::from_minutes(100 + 24 * 60),
            DiaryKind::Встреча,
            "Дорн",
            "",
            None,
            true,
        );
        assert_eq!(diary.len(), 2);
    }

    #[test]
    fn long_text_is_truncated() {
        let mut diary = Diary::default();
        let long = "а".repeat(MAX_TEXT_CHARS + 50);
        diary.push(
            GameTime::start(),
            DiaryKind::Заметка,
            "Долго",
            &long,
            None,
            false,
        );
        assert_eq!(diary.entries()[0].text().chars().count(), MAX_TEXT_CHARS);
    }
}
