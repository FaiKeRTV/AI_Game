//! Хроника глав: долгая память кампании.
//!
//! Дневник помнит события, память — факты, а хроника — сюжетные главы:
//! короткие сводки по локациям, которые Мастер получает в контексте хода.
//! Инварианты: главы отсортированы по времени, лимит 500 с вытеснением
//! самых старых, курсор хранит время последней свёрнутой записи.

use uuid::Uuid;

use super::time::GameTime;

/// Сколько глав хранит кампания.
pub const CHRONICLE_LIMIT: usize = 500;
/// Предел сводки главы в символах.
pub const MAX_SUMMARY_CHARS: usize = 600;
/// Предел заголовка главы в символах.
pub const MAX_TITLE_CHARS: usize = 120;
/// Сколько тегов запоминает глава.
pub const MAX_TAGS: usize = 12;
/// Минимальная длина слова-тега и слова запроса.
pub const MIN_WORD_CHARS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Chapter {
    id: Uuid,
    seq: u64,
    title: String,
    summary: String,
    location: String,
    tags: Vec<String>,
    from: GameTime,
    to: GameTime,
    importance: u8,
}

impl Chapter {
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn summary(&self) -> &str {
        &self.summary
    }

    pub fn location(&self) -> &str {
        &self.location
    }

    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    pub fn from(&self) -> GameTime {
        self.from
    }

    pub fn to(&self) -> GameTime {
        self.to
    }

    pub fn importance(&self) -> u8 {
        self.importance
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Chronicle {
    chapters: Vec<Chapter>,
    seq: u64,
    /// Время последней свёрнутой записи: с него собирается следующая глава.
    cursor: GameTime,
}

impl Default for Chronicle {
    fn default() -> Self {
        Self {
            chapters: Vec::new(),
            seq: 0,
            cursor: GameTime::start(),
        }
    }
}

impl Chronicle {
    pub fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }

    pub fn len(&self) -> usize {
        self.chapters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chapters.is_empty()
    }

    /// Последняя глава: Мастер видит её всегда, даже без совпадений.
    pub fn last(&self) -> Option<&Chapter> {
        self.chapters.last()
    }

    /// Добавляет главу, обрезая тексты и вытесняя самые старые.
    #[allow(clippy::too_many_arguments)]
    pub fn push(
        &mut self,
        title: &str,
        summary: &str,
        location: &str,
        tags: impl IntoIterator<Item = String>,
        from: GameTime,
        to: GameTime,
        importance: u8,
    ) -> Uuid {
        self.seq += 1;
        let chapter = Chapter {
            id: Uuid::from_u128(u128::from(self.seq)),
            seq: self.seq,
            title: truncate(title, MAX_TITLE_CHARS),
            summary: truncate(summary, MAX_SUMMARY_CHARS),
            location: location.trim().to_owned(),
            tags: normalize_tags(tags),
            from,
            to,
            importance: importance.clamp(1, 5),
        };
        let id = chapter.id;
        let key = (chapter.to.minutes(), chapter.seq);
        let index = self
            .chapters
            .partition_point(|existing| (existing.to.minutes(), existing.seq) <= key);
        self.chapters.insert(index, chapter);
        while self.chapters.len() > CHRONICLE_LIMIT {
            self.chapters.remove(0);
        }
        id
    }

    /// Главы, связанные с текущей локацией или словами запроса.
    ///
    /// Скоринг: совпадение локации весит больше, чем слово из запроса;
    /// при равенстве решают важность и свежесть.
    pub fn relevant(&self, location: &str, query: &str, limit: usize) -> Vec<&Chapter> {
        if limit == 0 {
            return Vec::new();
        }

        let location = location.trim().to_lowercase();
        let words: Vec<String> = query
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| word.chars().count() >= MIN_WORD_CHARS)
            .map(ToOwned::to_owned)
            .collect();

        let mut scored: Vec<(u32, &Chapter)> = self
            .chapters
            .iter()
            .filter_map(|chapter| {
                let mut score = 0;
                let chapter_location = chapter.location.to_lowercase();
                if !location.is_empty() && !chapter_location.is_empty() {
                    if chapter_location == location {
                        score += 3;
                    } else if chapter_location.contains(&location)
                        || location.contains(&chapter_location)
                    {
                        score += 1;
                    }
                }
                let haystack = format!(
                    "{} {} {}",
                    chapter.title,
                    chapter.summary,
                    chapter.tags.join(" ")
                )
                .to_lowercase();
                for word in &words {
                    if haystack.contains(word) {
                        score += 2;
                    }
                }
                (score > 0).then_some((score, chapter))
            })
            .collect();

        scored.sort_by(|left, right| {
            right
                .0
                .cmp(&left.0)
                .then(right.1.importance.cmp(&left.1.importance))
                .then(right.1.to.minutes().cmp(&left.1.to.minutes()))
                .then(right.1.seq.cmp(&left.1.seq))
        });

        scored
            .into_iter()
            .take(limit)
            .map(|(_, chapter)| chapter)
            .collect()
    }

    pub fn cursor(&self) -> GameTime {
        self.cursor
    }

    pub fn set_cursor(&mut self, cursor: GameTime) {
        if cursor > self.cursor {
            self.cursor = cursor;
        }
    }
}

fn normalize_tags(tags: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.trim().to_lowercase();
        if tag.is_empty() || result.iter().any(|existing| existing == &tag) {
            continue;
        }
        result.push(tag);
        if result.len() >= MAX_TAGS {
            break;
        }
    }
    result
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

    fn chapter(chronicle: &mut Chronicle, title: &str, location: &str, day: u64) -> Uuid {
        let at = GameTime::from_minutes(day * 1440);
        chronicle.push(
            title,
            &format!("{title} случилось"),
            location,
            vec![title.to_lowercase()],
            at,
            at,
            3,
        )
    }

    #[test]
    fn push_keeps_order_and_clamps_text() {
        let mut chronicle = Chronicle::default();
        chapter(&mut chronicle, "Позже", "Лес", 2);
        chapter(&mut chronicle, "Раньше", "Дом", 1);
        assert_eq!(chronicle.chapters()[0].title(), "Раньше");
        assert_eq!(chronicle.chapters()[1].title(), "Позже");

        let long = "а".repeat(MAX_SUMMARY_CHARS + 50);
        chronicle.push(
            "Длинная",
            &long,
            "Лес",
            Vec::new(),
            GameTime::start(),
            GameTime::start(),
            9,
        );
        let long_chapter = chronicle
            .chapters()
            .iter()
            .find(|chapter| chapter.title() == "Длинная")
            .expect("глава есть");
        assert_eq!(long_chapter.summary().chars().count(), MAX_SUMMARY_CHARS);
        assert_eq!(long_chapter.importance(), 5);
    }

    #[test]
    fn relevant_prefers_matching_location() {
        let mut chronicle = Chronicle::default();
        chapter(&mut chronicle, "Рынок", "Город", 1);
        chapter(&mut chronicle, "Засада", "Лес", 2);
        let found = chronicle.relevant("Лес", "идти", 1);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title(), "Засада");
        assert!(chronicle.relevant("Пещера", "корабль", 2).is_empty());
    }

    #[test]
    fn cursor_never_moves_back() {
        let mut chronicle = Chronicle::default();
        let later = GameTime::from_minutes(500);
        chronicle.set_cursor(later);
        chronicle.set_cursor(GameTime::start());
        assert_eq!(chronicle.cursor(), later);
    }

    #[test]
    fn chronicle_survives_json_roundtrip() {
        let mut chronicle = Chronicle::default();
        chapter(&mut chronicle, "Начало", "Дорога", 1);
        let json = serde_json::to_string(&chronicle).expect("сериализация");
        let back: Chronicle = serde_json::from_str(&json).expect("десериализация");
        assert_eq!(chronicle, back);
    }
}
