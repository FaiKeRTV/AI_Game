//! Известные силы героя: заклинания и приёмы, которым он научился.
//!
//! Сила существует в мире только после записи в это хранилище: Мастер не
//! может «выдать» заклинание в бою, не зафиксировав его через патч.
//! Сопоставление с текстом игрока терпимо к падежам: «Ледяная игла»
//! находится в «применить ледяную иглу».

use crate::domain::combat::tags::DamageKind;

/// Сколько сил помнит герой.
pub const MAX_POWERS: usize = 100;
/// Предел названия силы в символах.
pub const MAX_NAME_CHARS: usize = 80;
/// Предел описания силы в символах.
pub const MAX_DESCRIPTION_CHARS: usize = 400;
/// Минимальная длина слова, участвующего в сопоставлении.
const MIN_WORD_CHARS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Power {
    name: String,
    #[serde(default)]
    damage_kind: Option<DamageKind>,
    #[serde(default)]
    description: String,
    /// Стоимость в мане для использования.
    #[serde(default)]
    mana_cost: u16,
}

impl Power {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn damage_kind(&self) -> Option<DamageKind> {
        self.damage_kind
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn mana_cost(&self) -> u16 {
        self.mana_cost
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PowerError {
    #[error("название силы не может быть пустым")]
    EmptyName,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Powers {
    items: Vec<Power>,
}

impl Powers {
    pub fn all(&self) -> &[Power] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn names(&self) -> Vec<String> {
        self.items.iter().map(|power| power.name.clone()).collect()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.find_exact(name).is_some()
    }

    /// Добавляет силу; повтор с тем же названием уточняет тип урона, описание и стоимость маны.
    /// Возвращает `true`, если сила действительно новая.
    pub fn add(
        &mut self,
        name: &str,
        damage_kind: Option<DamageKind>,
        description: &str,
        mana_cost: u16,
    ) -> Result<bool, PowerError> {
        let name = truncate(name, MAX_NAME_CHARS);
        if name.is_empty() {
            return Err(PowerError::EmptyName);
        }
        let description = truncate(description, MAX_DESCRIPTION_CHARS);

        if let Some(existing) = self.find_exact_mut(&name) {
            if damage_kind.is_some() {
                existing.damage_kind = damage_kind;
            }
            if !description.is_empty() {
                existing.description = description;
            }
            if mana_cost > 0 {
                existing.mana_cost = mana_cost;
            }
            return Ok(false);
        }

        self.items.push(Power {
            name,
            damage_kind,
            description,
            mana_cost,
        });
        while self.items.len() > MAX_POWERS {
            self.items.remove(0);
        }
        Ok(true)
    }

    pub fn remove(&mut self, name: &str) -> bool {
        let Some(index) = self
            .items
            .iter()
            .position(|power| power.name.to_lowercase() == name.trim().to_lowercase())
        else {
            return false;
        };
        self.items.remove(index);
        true
    }

    /// Находит силу, названную в свободном тексте с учётом падежей.
    pub fn find(&self, text: &str) -> Option<&Power> {
        self.items
            .iter()
            .find(|power| name_matches(&power.name, text))
    }

    fn find_exact(&self, name: &str) -> Option<&Power> {
        let name = name.trim().to_lowercase();
        self.items
            .iter()
            .find(|power| power.name.to_lowercase() == name)
    }

    fn find_exact_mut(&mut self, name: &str) -> Option<&mut Power> {
        let name = name.trim().to_lowercase();
        self.items
            .iter_mut()
            .find(|power| power.name.to_lowercase() == name)
    }
}

/// Совпадает ли название силы с фразой игрока.
///
/// Слова сравниваются по основам: у русских слов отбрасывается типичное
/// окончание, поэтому «иглу», «игла» и «иглой» сходятся в «игл». Для названий
/// из одного-двух слов нужны все слова, для длинных — большинство.
pub fn name_matches(name: &str, text: &str) -> bool {
    let name_stems = stems(name);
    if name_stems.is_empty() {
        return false;
    }
    let text_stems = stems(text);

    let matched = name_stems
        .iter()
        .filter(|stem| text_stems.iter().any(|other| stems_meet(stem, other)))
        .count();

    if name_stems.len() <= 2 {
        matched == name_stems.len()
    } else {
        matched * 3 >= name_stems.len() * 2
    }
}

fn stems(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= MIN_WORD_CHARS)
        .map(stem)
        .collect()
}

fn stems_meet(left: &str, right: &str) -> bool {
    left == right || left.starts_with(right) || right.starts_with(left)
}

/// Отбрасывает типичное русское окончание, оставляя основу.
pub fn stem(word: &str) -> String {
    const ENDINGS: &[&str] = &[
        "иями", "ями", "ами", "ыми", "ими", "ов", "ев", "ий", "ый", "ая", "ое", "ые", "ой", "ей",
        "ом", "ем", "ах", "ях", "ам", "ям", "ую", "юю", "ия", "ию", "ие", "ии", "а", "я", "о", "е",
        "ы", "и", "у", "ю", "ь",
    ];

    let word = word.trim().to_lowercase();
    let chars = word.chars().count();
    if chars <= 3 {
        return word;
    }

    for ending in ENDINGS {
        if word.ends_with(ending) {
            let rest = chars - ending.chars().count();
            if rest >= 3 {
                return word[..word.len() - ending.len()].to_owned();
            }
        }
    }
    word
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
    fn empty_name_is_rejected() {
        let mut powers = Powers::default();
        assert_eq!(powers.add("  ", None, "", 0), Err(PowerError::EmptyName));
        assert!(powers.is_empty());
    }

    #[test]
    fn repeated_name_updates_kind() {
        let mut powers = Powers::default();
        assert!(
            powers
                .add("Ледяная игла", None, "Ледяной снаряд", 0)
                .expect("сила добавлена")
        );
        assert!(
            !powers
                .add("ледяная игла", Some(DamageKind::Холод), "", 5)
                .expect("сила обновлена")
        );
        assert_eq!(powers.len(), 1);
        assert_eq!(
            powers.all()[0].damage_kind(),
            Some(DamageKind::Холод),
            "тип урона уточняется"
        );
    }

    #[test]
    fn invented_spell_is_found_in_any_case() {
        let mut powers = Powers::default();
        powers
            .add("Ледяная игла", Some(DamageKind::Холод), "", 5)
            .expect("сила добавлена");
        powers
            .add("Огненный шар", None, "Взрыв пламени", 10)
            .expect("сила добавлена");

        assert_eq!(
            powers.find("применить ледяную иглу").map(Power::name),
            Some("Ледяная игла")
        );
        assert_eq!(
            powers.find("кинуть шар огня").map(Power::name),
            Some("Огненный шар")
        );
        assert!(powers.find("ударить мечом").is_none());
    }

    #[test]
    fn stem_strips_common_endings() {
        assert_eq!(stem("ледяную"), "ледян");
        assert_eq!(stem("ледяная"), "ледян");
        assert_eq!(stem("иглу"), "игл");
        assert_eq!(stem("игла"), "игл");
        assert_eq!(stem("ножом"), "нож");
    }

    #[test]
    fn removal_and_roundtrip() {
        let mut powers = Powers::default();
        powers
            .add("Ледяная игла", Some(DamageKind::Холод), "Ледяной снаряд", 5)
            .expect("сила добавлена");
        assert_eq!(powers.all()[0].description(), "Ледяной снаряд");
        let json = serde_json::to_string(&powers).expect("сериализация");
        let back: Powers = serde_json::from_str(&json).expect("десериализация");
        assert_eq!(powers, back);

        assert!(back.contains("ЛЕДЯНАЯ ИГЛА"));
        assert!(powers.remove("ледяная игла"));
        assert!(powers.is_empty());
    }
}
