//! Множественное число: русский 1 / 2–4 / 5+, английский 1 / остальное.

use super::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluralForm {
    One,
    Few,
    Many,
    Other,
}

pub fn ru(n: u64) -> PluralForm {
    let last_two = n % 100;
    let last = n % 10;
    if (11..=14).contains(&last_two) {
        PluralForm::Many
    } else if last == 1 {
        PluralForm::One
    } else if (2..=4).contains(&last) {
        PluralForm::Few
    } else {
        PluralForm::Many
    }
}

pub fn en(n: u64) -> PluralForm {
    if n == 1 {
        PluralForm::One
    } else {
        PluralForm::Other
    }
}

pub fn form(lang: Lang, n: u64) -> PluralForm {
    match lang {
        Lang::Ru => ru(n),
        Lang::En => en(n),
    }
}

/// Выбирает форму слова: `one` для 1, `few` для 2–4, `many` для остального.
pub fn count(
    lang: Lang,
    n: u64,
    one: &'static str,
    few: &'static str,
    many: &'static str,
) -> &'static str {
    match form(lang, n) {
        PluralForm::One => one,
        PluralForm::Few => few,
        PluralForm::Many | PluralForm::Other => many,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_forms() {
        for n in [1u64, 21, 101, 1001] {
            assert_eq!(ru(n), PluralForm::One, "n = {n}");
        }
        for n in [2u64, 3, 4, 22, 24, 102] {
            assert_eq!(ru(n), PluralForm::Few, "n = {n}");
        }
        for n in [0u64, 5, 9, 11, 12, 13, 14, 25, 111] {
            assert_eq!(ru(n), PluralForm::Many, "n = {n}");
        }
    }

    #[test]
    fn english_forms() {
        assert_eq!(en(1), PluralForm::One);
        assert_eq!(en(0), PluralForm::Other);
        assert_eq!(en(2), PluralForm::Other);
        assert_eq!(en(101), PluralForm::Other);
    }

    #[test]
    fn count_picks_word() {
        assert_eq!(count(Lang::Ru, 1, "день", "дня", "дней"), "день");
        assert_eq!(count(Lang::Ru, 3, "день", "дня", "дней"), "дня");
        assert_eq!(count(Lang::Ru, 11, "день", "дня", "дней"), "дней");
        assert_eq!(count(Lang::En, 1, "day", "days", "days"), "day");
        assert_eq!(count(Lang::En, 2, "day", "days", "days"), "days");
    }
}
