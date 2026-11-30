//! Проверки характеристик: движок сам бросает d20, модель только просит.

use crate::domain::character::Ability;

use super::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub roll: u8,
    pub modifier: i8,
    pub total: i16,
    pub dc: u8,
}

impl CheckResult {
    pub fn success(&self) -> bool {
        self.total >= i16::from(self.dc)
    }
}

/// `d20 + модификатор` против сложности.
pub fn roll_check(rng: &mut impl Rng, modifier: i8, dc: u8) -> CheckResult {
    let roll = rng.roll_d20();
    let total = i16::from(roll) + i16::from(modifier);
    CheckResult {
        roll,
        modifier,
        total,
        dc,
    }
}

/// Разбирает название характеристики из ответа модели.
pub fn ability_from(value: &str) -> Option<Ability> {
    match value.trim().to_lowercase().as_str() {
        "strength" | "str" | "сила" | "сил" => Some(Ability::Strength),
        "dexterity" | "dex" | "ловкость" | "лов" => Some(Ability::Dexterity),
        "constitution" | "con" | "телосложение" | "тел" => {
            Some(Ability::Constitution)
        }
        "intelligence" | "int" | "интеллект" | "инт" => Some(Ability::Intelligence),
        "wisdom" | "wis" | "мудрость" | "мдр" => Some(Ability::Wisdom),
        "charisma" | "cha" | "харизма" | "хар" => Some(Ability::Charisma),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::FixedRng;

    #[test]
    fn total_adds_modifier() {
        let mut rng = FixedRng::new([13]);
        let check = roll_check(&mut rng, 3, 15);
        assert_eq!(check.roll, 13);
        assert_eq!(check.total, 16);
        assert!(check.success());
    }

    #[test]
    fn failure_when_below_dc() {
        let mut rng = FixedRng::new([5]);
        let check = roll_check(&mut rng, 1, 15);
        assert_eq!(check.total, 6);
        assert!(!check.success());
    }

    #[test]
    fn abilities_are_parsed_in_two_languages() {
        assert_eq!(ability_from("DEX"), Some(Ability::Dexterity));
        assert_eq!(ability_from("мудрость"), Some(Ability::Wisdom));
        assert_eq!(ability_from("luck"), None);
    }
}
