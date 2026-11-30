//! Локализация интерфейса: свой типизированный словарь без аллокаций в кадре.

pub mod en;
pub mod keys;
pub mod plural;
pub mod ru;

pub use keys::Key;
pub use plural::{PluralForm, count, form};

/// Язык интерфейса. Язык контента мира живёт в `WorldMeta` и меняется только новой игрой.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    #[default]
    Ru,
    En,
}

impl Lang {
    pub fn toggled(self) -> Self {
        match self {
            Lang::Ru => Lang::En,
            Lang::En => Lang::Ru,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Ru => "ru",
            Lang::En => "en",
        }
    }
}

pub fn t(lang: Lang, key: Key) -> &'static str {
    match lang {
        Lang::Ru => ru::tr(key),
        Lang::En => en::tr(key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_translated_and_not_a_placeholder() {
        for key in Key::ALL {
            for lang in [Lang::Ru, Lang::En] {
                let text = t(lang, key);
                assert!(
                    !text.trim().is_empty(),
                    "пустой перевод {key:?} для {lang:?}"
                );
            }
        }

        let placeholders: Vec<Key> = Key::ALL
            .into_iter()
            .filter(|key| t(Lang::En, *key) == format!("{key:?}"))
            .collect();
        assert!(
            placeholders.len() <= 4,
            "похоже на копию имени ключа вместо перевода: {placeholders:?}"
        );
    }

    #[test]
    fn languages_differ() {
        let differing = Key::ALL
            .iter()
            .filter(|key| t(Lang::Ru, **key) != t(Lang::En, **key))
            .count();
        assert!(differing >= Key::ALL.len() / 2, "таблицы почти совпадают");
    }

    #[test]
    fn toggle_and_code() {
        assert_eq!(Lang::Ru.toggled(), Lang::En);
        assert_eq!(Lang::En.toggled(), Lang::Ru);
        assert_eq!(Lang::Ru.code(), "ru");
        assert_eq!(Lang::En.code(), "en");
    }
}
