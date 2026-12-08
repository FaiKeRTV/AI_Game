//! Правила хроники: сборка главы из дневниковых записей.
//!
//! Глава — это сводка того, что случилось в одной локации между двумя
//! моментами времени. Правила чистые: домен только получает готовый текст.

use uuid::Uuid;

use crate::domain::chronicle::{Chronicle, MAX_SUMMARY_CHARS, MAX_TAGS, MIN_WORD_CHARS};
use crate::domain::diary::{DiaryEntry, DiaryKind};
use crate::domain::time::GameTime;

/// Виды записей, которые делают главу важной.
fn is_significant(kind: DiaryKind) -> bool {
    matches!(
        kind,
        DiaryKind::Сюжет
            | DiaryKind::Встреча
            | DiaryKind::Находка
            | DiaryKind::Бой
            | DiaryKind::Война
    )
}

/// Сворачивает записи дневника в главу хроники.
///
/// Берутся записи в интервале `from..=to`, относящиеся к `location` или без
/// локации. Если записей нет, глава не создаётся.
pub fn close_chapter(
    chronicle: &mut Chronicle,
    entries: &[DiaryEntry],
    location: &str,
    from: GameTime,
    to: GameTime,
) -> Option<Uuid> {
    let picked: Vec<&DiaryEntry> = entries
        .iter()
        .filter(|entry| entry.at() >= from && entry.at() <= to)
        .filter(|entry| {
            entry
                .location()
                .is_none_or(|entry_location| entry_location == location)
        })
        .collect();
    if picked.is_empty() {
        return None;
    }

    let title = chapter_title(&picked, location);
    let summary = chapter_summary(&picked);
    let importance = if picked.iter().any(|entry| is_significant(entry.kind())) {
        4
    } else {
        3
    };

    let mut tags = tags_from(&title);
    tags.extend(tags_from(&summary));
    tags.extend(tags_from(location));
    tags.truncate(MAX_TAGS);

    Some(chronicle.push(&title, &summary, location, tags, from, to, importance))
}

/// Заголовок главы: первая значимая запись, иначе последняя, иначе локация.
fn chapter_title(entries: &[&DiaryEntry], location: &str) -> String {
    entries
        .iter()
        .find(|entry| is_significant(entry.kind()) && !entry.title().trim().is_empty())
        .or_else(|| {
            entries
                .iter()
                .rev()
                .find(|entry| !entry.title().trim().is_empty())
        })
        .map(|entry| entry.title().trim().to_owned())
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| location.trim().to_owned())
}

/// Сводка главы: строки «заголовок — текст» без повторов, под лимит.
fn chapter_summary(entries: &[&DiaryEntry]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for entry in entries {
        let title = entry.title().trim();
        let text = entry.text().trim();
        let line = match (title.is_empty(), text.is_empty()) {
            (true, true) => continue,
            (false, true) => title.to_owned(),
            (true, false) => text.to_owned(),
            (false, false) => format!("{title} — {text}"),
        };
        if !parts.iter().any(|existing| existing == &line) {
            parts.push(line);
        }
    }

    let joined = parts.join("; ");
    if joined.chars().count() <= MAX_SUMMARY_CHARS {
        return joined;
    }
    joined.chars().take(MAX_SUMMARY_CHARS).collect()
}

/// Теги главы: слова длиной от четырёх символов, в нижнем регистре, без повторов.
pub fn tags_from(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        let word = word.trim().to_lowercase();
        if word.chars().count() < MIN_WORD_CHARS {
            continue;
        }
        if tags.iter().any(|tag| tag == &word) {
            continue;
        }
        tags.push(word);
        if tags.len() >= MAX_TAGS {
            break;
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diary::Diary;

    fn diary_with_entries() -> Diary {
        let mut diary = Diary::default();
        diary.push(
            GameTime::from_minutes(100),
            DiaryKind::Путешествие,
            "Переход",
            "Дорога",
            Some("Дорога"),
            true,
        );
        diary.push(
            GameTime::from_minutes(200),
            DiaryKind::Встреча,
            "Старый мост",
            "Стражник пропустил героя",
            Some("Дорога"),
            false,
        );
        diary.push(
            GameTime::from_minutes(300),
            DiaryKind::Сюжет,
            "Чужое",
            "Случилось в другом месте",
            Some("Город"),
            false,
        );
        diary
    }

    #[test]
    fn chapter_folds_only_local_entries() {
        let diary = diary_with_entries();
        let mut chronicle = Chronicle::default();
        let id = close_chapter(
            &mut chronicle,
            diary.entries(),
            "Дорога",
            GameTime::from_minutes(0),
            GameTime::from_minutes(500),
        )
        .expect("глава создана");

        assert_eq!(chronicle.len(), 1);
        let chapter = chronicle.last().expect("глава есть");
        assert_eq!(chapter.id(), id);
        assert_eq!(chapter.title(), "Старый мост");
        assert!(chapter.summary().contains("Стражник пропустил героя"));
        assert!(!chapter.summary().contains("другом месте"));
        assert_eq!(chapter.importance(), 4);
        assert!(chapter.tags().iter().any(|tag| tag == "дорога"));
    }

    #[test]
    fn empty_window_makes_no_chapter() {
        let diary = diary_with_entries();
        let mut chronicle = Chronicle::default();
        let created = close_chapter(
            &mut chronicle,
            diary.entries(),
            "Пещера",
            GameTime::start(),
            GameTime::from_minutes(500),
        );
        assert!(created.is_none());
        assert!(chronicle.is_empty());
    }

    #[test]
    fn tags_are_unique_and_long_enough() {
        let tags = tags_from("Лесной, лесной и Дорога! На");
        assert_eq!(tags, vec!["лесной".to_owned(), "дорога".to_owned()]);
    }
}
