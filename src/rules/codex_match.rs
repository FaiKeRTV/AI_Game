//! Поиск упоминаний сущностей в тексте.
//!
//! Разметку ставит движок, а не модель: псевдонимы нормализуются, падежные
//! окончания отсекаются эвристикой, пересечения запрещены, неоднозначность
//! не линкуется вовсе.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::domain::codex::CodexKind;

/// Псевдоним одной сущности для поиска.
#[derive(Clone, Copy, Debug)]
pub struct AliasRef<'a> {
    pub entry: Uuid,
    pub alias: &'a str,
    pub kind: CodexKind,
    pub place: Option<&'a str>,
    pub weight: u32,
}

#[derive(Clone, Debug, Default)]
pub struct MatchOptions {
    pub location: Option<String>,
    /// `0` — использовать `DEFAULT_MAX_LINKS`.
    pub max_links: usize,
}

pub const DEFAULT_MAX_LINKS: usize = 12;

/// Нарицательные, которые нельзя линковать как имена.
pub const STOP_WORDS: &[&str] = &[
    "город",
    "деревня",
    "таверна",
    "трактирщик",
    "кузнец",
    "стражник",
    "меч",
    "дом",
    "лес",
    "дорога",
    "река",
    "мост",
];

/// Окончания, допустимые после псевдонима; длинные проверяются первыми.
const ENDINGS: &[&str] = &[
    "ами", "ах", "ам", "ов", "ом", "ой", "е", "ы", "и", "а", "у", "",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
    pub entry: Uuid,
    pub kind: CodexKind,
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    start: usize,
    end: usize,
    entry: Uuid,
    kind: CodexKind,
    place_match: bool,
    weight: u32,
}

pub fn find_spans(text: &str, aliases: &[AliasRef<'_>], options: &MatchOptions) -> Vec<TextSpan> {
    let normalized = normalize_with_offsets(text);
    let chars = &normalized.chars;
    let mut candidates: Vec<Candidate> = Vec::new();

    for alias in aliases {
        let alias_chars = normalize_chars(alias.alias);
        if alias_chars.is_empty() || is_stop_word(alias.alias) {
            continue;
        }

        let width = alias_chars.len();
        if width > chars.len() {
            continue;
        }

        for start in 0..=chars.len() - width {
            if start > 0 && is_word_char(chars[start - 1]) {
                continue;
            }
            if chars[start..start + width] != alias_chars[..] {
                continue;
            }

            let Some(end) = match_ending(chars, start + width) else {
                continue;
            };

            let place_match = match (alias.place, options.location.as_deref()) {
                (Some(place), Some(location)) => normalize(place) == normalize(location),
                _ => false,
            };
            candidates.push(Candidate {
                start,
                end,
                entry: alias.entry,
                kind: alias.kind,
                place_match,
                weight: alias.weight,
            });
        }
    }

    resolve(candidates, &normalized.offsets, options)
}

fn resolve(candidates: Vec<Candidate>, offsets: &[usize], options: &MatchOptions) -> Vec<TextSpan> {
    let limit = if options.max_links == 0 {
        DEFAULT_MAX_LINKS
    } else {
        options.max_links
    };

    let mut grouped: BTreeMap<(usize, usize), Vec<Candidate>> = BTreeMap::new();
    for candidate in candidates {
        grouped
            .entry((candidate.start, candidate.end))
            .or_default()
            .push(candidate);
    }

    let mut spans = Vec::new();
    let mut last_end = 0usize;

    for ((start, end), group) in grouped {
        if spans.len() >= limit {
            break;
        }
        if start < last_end {
            continue;
        }

        let best_rank = group
            .iter()
            .map(|candidate| (candidate.place_match, candidate.weight))
            .max()
            .unwrap_or((false, 0));
        let mut winners = group
            .iter()
            .filter(|candidate| (candidate.place_match, candidate.weight) == best_rank);
        let Some(winner) = winners.next() else {
            continue;
        };
        // Ничья между разными сущностями — не линкуем: лучше текст, чем неверная ссылка.
        if winners.any(|other| other.entry != winner.entry) {
            continue;
        }

        spans.push(TextSpan {
            start: offsets[start],
            end: offsets[end],
            entry: winner.entry,
            kind: winner.kind,
        });
        last_end = end;
    }

    spans
}

fn match_ending(chars: &[char], alias_end: usize) -> Option<usize> {
    for ending in ENDINGS {
        let width = ending.chars().count();
        let end = alias_end + width;
        if end > chars.len() {
            continue;
        }
        if !chars[alias_end..end].iter().copied().eq(ending.chars()) {
            continue;
        }
        if end == chars.len() || !is_word_char(chars[end]) {
            return Some(end);
        }
    }
    None
}

struct Normalized {
    chars: Vec<char>,
    /// Байтовое смещение каждого символа плюс длина строки в конце.
    offsets: Vec<usize>,
}

fn normalize_with_offsets(text: &str) -> Normalized {
    let mut chars = Vec::new();
    let mut offsets = Vec::new();
    for (byte, ch) in text.char_indices() {
        chars.push(lower(ch));
        offsets.push(byte);
    }
    offsets.push(text.len());
    Normalized { chars, offsets }
}

fn normalize_chars(text: &str) -> Vec<char> {
    text.trim().chars().map(lower).collect()
}

fn normalize(text: &str) -> String {
    text.chars().map(lower).collect()
}

fn lower(ch: char) -> char {
    match ch {
        'ё' | 'Ё' => 'е',
        other => other.to_lowercase().next().unwrap_or(other),
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric()
}

fn is_stop_word(alias: &str) -> bool {
    let normalized = normalize(alias);
    STOP_WORDS.iter().any(|word| normalize(word) == normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alias(entry: Uuid, text: &str) -> AliasRef<'_> {
        AliasRef {
            entry,
            alias: text,
            kind: CodexKind::Npc,
            place: None,
            weight: 0,
        }
    }

    fn slices<'a>(text: &'a str, spans: &[TextSpan]) -> Vec<&'a str> {
        spans
            .iter()
            .map(|span| &text[span.start..span.end])
            .collect()
    }

    #[test]
    fn matches_cases_but_not_longer_words() {
        let entry = Uuid::from_u128(1);
        let text = "Дорн кивнул. Дорна не было. Дорнийский говор стих.";
        let spans = find_spans(text, &[alias(entry, "Дорн")], &MatchOptions::default());
        assert_eq!(slices(text, &spans), vec!["Дорн", "Дорна"]);
    }

    #[test]
    fn longest_alias_wins() {
        let tavern = Uuid::from_u128(1);
        let key = Uuid::from_u128(2);
        let text = "Таверна Ключ закрыта";
        let spans = find_spans(
            text,
            &[alias(tavern, "Таверна Ключ"), alias(key, "Ключ")],
            &MatchOptions::default(),
        );
        assert_eq!(slices(text, &spans), vec!["Таверна Ключ"]);
    }

    #[test]
    fn stop_words_are_not_linked() {
        let entry = Uuid::from_u128(1);
        let text = "Город спал";
        let spans = find_spans(text, &[alias(entry, "Город")], &MatchOptions::default());
        assert!(spans.is_empty());
    }

    #[test]
    fn ambiguity_is_not_linked() {
        let first = Uuid::from_u128(1);
        let second = Uuid::from_u128(2);
        let text = "Ключ лежал на столе";
        let spans = find_spans(
            text,
            &[alias(first, "Ключ"), alias(second, "Ключ")],
            &MatchOptions::default(),
        );
        assert!(spans.is_empty());
    }

    #[test]
    fn location_breaks_ties() {
        let local = Uuid::from_u128(1);
        let foreign = Uuid::from_u128(2);
        let mut local_alias = alias(local, "Ключ");
        local_alias.place = Some("Таверна");
        let mut foreign_alias = alias(foreign, "Ключ");
        foreign_alias.place = Some("Порт");

        let text = "Ключ лежал на столе";
        let options = MatchOptions {
            location: Some("Таверна".to_owned()),
            max_links: 0,
        };
        let spans = find_spans(text, &[local_alias, foreign_alias], &options);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].entry, local);
    }

    #[test]
    fn link_limit_is_respected() {
        let entry = Uuid::from_u128(1);
        let text = "Альфа Бета Гамма";
        let aliases = [
            alias(entry, "Альфа"),
            alias(entry, "Бета"),
            alias(entry, "Гамма"),
        ];
        let options = MatchOptions {
            location: None,
            max_links: 2,
        };
        let spans = find_spans(text, &aliases, &options);
        assert_eq!(spans.len(), 2);
    }

    #[test]
    fn spans_never_overlap() {
        let first = Uuid::from_u128(1);
        let second = Uuid::from_u128(2);
        let text = "Дорн и Марта";
        let spans = find_spans(
            text,
            &[alias(first, "Дорн"), alias(second, "Марта")],
            &MatchOptions::default(),
        );
        assert_eq!(spans.len(), 2);
        assert!(spans[0].end <= spans[1].start);
    }
}
