//! Персонаж: HP, AC, характеристики и опыт.
//!
//! Инварианты: характеристики `1..=20`, `0 <= hp <= max_hp`, уровень `>= 1`.
//! Обойти их снаружи нельзя — поля приватные, мутация только методами.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Ability {
    #[serde(alias = "str", alias = "сила")]
    Strength,
    #[serde(alias = "dex", alias = "ловкость")]
    Dexterity,
    #[serde(alias = "con", alias = "телосложение")]
    Constitution,
    #[serde(alias = "int", alias = "интеллект")]
    Intelligence,
    #[serde(alias = "wis", alias = "мудрость")]
    Wisdom,
    #[serde(alias = "cha", alias = "харизма")]
    Charisma,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CharacterError {
    #[error("имя персонажа не может быть пустым")]
    EmptyName,
    #[error("характеристика {value} вне диапазона 1..=20")]
    Characteristic { value: u8 },
    #[error("максимальное здоровье должно быть больше нуля")]
    ZeroHealth,
    #[error("класс брони должен быть больше нуля")]
    ZeroArmor,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Character {
    name: String,
    level: u8,
    xp: u32,
    hp: u16,
    max_hp: u16,
    ac: u8,
    strength: u8,
    dexterity: u8,
    constitution: u8,
    intelligence: u8,
    wisdom: u8,
    charisma: u8,
}

const XP_PER_LEVEL: u32 = 100;
const MAX_LEVEL: u8 = 20;

impl Character {
    /// Создаёт героя, проверяя все инварианты.
    pub fn new(
        name: impl Into<String>,
        stats: [u8; 6],
        max_hp: u16,
        ac: u8,
    ) -> Result<Self, CharacterError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(CharacterError::EmptyName);
        }
        for value in stats {
            if !(1..=20).contains(&value) {
                return Err(CharacterError::Characteristic { value });
            }
        }
        if max_hp == 0 {
            return Err(CharacterError::ZeroHealth);
        }
        if ac == 0 {
            return Err(CharacterError::ZeroArmor);
        }

        Ok(Self {
            name,
            level: 1,
            xp: 0,
            hp: max_hp,
            max_hp,
            ac,
            strength: stats[0],
            dexterity: stats[1],
            constitution: stats[2],
            intelligence: stats[3],
            wisdom: stats[4],
            charisma: stats[5],
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn level(&self) -> u8 {
        self.level
    }

    pub fn xp(&self) -> u32 {
        self.xp
    }

    pub fn hp(&self) -> u16 {
        self.hp
    }

    pub fn max_hp(&self) -> u16 {
        self.max_hp
    }

    pub fn ac(&self) -> u8 {
        self.ac
    }

    pub fn is_down(&self) -> bool {
        self.hp == 0
    }

    pub fn score(&self, ability: Ability) -> u8 {
        match ability {
            Ability::Strength => self.strength,
            Ability::Dexterity => self.dexterity,
            Ability::Constitution => self.constitution,
            Ability::Intelligence => self.intelligence,
            Ability::Wisdom => self.wisdom,
            Ability::Charisma => self.charisma,
        }
    }

    /// Модификатор характеристики: `(score - 10) / 2` с округлением вниз.
    pub fn modifier(&self, ability: Ability) -> i8 {
        let score = i16::from(self.score(ability));
        ((score - 10) / 2) as i8
    }

    /// Синхронизирует здоровье с боем: значение всегда в границах `0..=max_hp`.
    pub fn set_hp(&mut self, hp: u16) {
        self.hp = hp.min(self.max_hp);
    }

    /// Наносит урон, возвращая фактически снятое здоровье.
    pub fn take_damage(&mut self, amount: u16) -> u16 {
        let applied = amount.min(self.hp);
        self.hp -= applied;
        applied
    }

    /// Лечит, не выходя за максимум, и возвращает фактически восстановленное здоровье.
    pub fn heal(&mut self, amount: u16) -> u16 {
        let missing = self.max_hp - self.hp;
        let healed = amount.min(missing);
        self.hp += healed;
        healed
    }

    /// Начисляет опыт; возвращает новый уровень, если он вырос.
    pub fn gain_xp(&mut self, amount: u32) -> Option<u8> {
        self.xp = self.xp.saturating_add(amount);
        let mut leveled = false;
        while self.level < MAX_LEVEL && self.xp >= u32::from(self.level) * XP_PER_LEVEL {
            self.level += 1;
            leveled = true;
        }
        leveled.then_some(self.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hero() -> Character {
        Character::new("Кейл", [14, 12, 13, 10, 15, 8], 45, 15).expect("валидный герой")
    }

    #[test]
    fn constructor_rejects_invalid_values() {
        assert_eq!(
            Character::new("", [10; 6], 10, 10),
            Err(CharacterError::EmptyName)
        );
        assert_eq!(
            Character::new("Кейл", [0, 10, 10, 10, 10, 10], 10, 10),
            Err(CharacterError::Characteristic { value: 0 })
        );
        assert_eq!(
            Character::new("Кейл", [21, 10, 10, 10, 10, 10], 10, 10),
            Err(CharacterError::Characteristic { value: 21 })
        );
        assert_eq!(
            Character::new("Кейл", [10; 6], 0, 10),
            Err(CharacterError::ZeroHealth)
        );
        assert_eq!(
            Character::new("Кейл", [10; 6], 10, 0),
            Err(CharacterError::ZeroArmor)
        );
    }

    #[test]
    fn damage_and_heal_are_clamped() {
        let mut hero = hero();
        assert_eq!(hero.take_damage(10), 10);
        assert_eq!(hero.hp(), 35);
        assert_eq!(hero.take_damage(100), 35);
        assert_eq!(hero.hp(), 0);
        assert!(hero.is_down());
        assert_eq!(hero.heal(100), 45);
        assert_eq!(hero.hp(), 45);
        assert_eq!(hero.heal(1), 0);
    }

    #[test]
    fn set_hp_is_clamped_to_max() {
        let mut hero = hero();
        hero.set_hp(10);
        assert_eq!(hero.hp(), 10);
        hero.set_hp(999);
        assert_eq!(hero.hp(), 45);
        hero.set_hp(0);
        assert!(hero.is_down());
    }

    #[test]
    fn xp_levels_up() {
        let mut hero = hero();
        assert_eq!(hero.gain_xp(99), None);
        assert_eq!(hero.level(), 1);
        assert_eq!(hero.gain_xp(1), Some(2));
        assert_eq!(hero.level(), 2);
        assert_eq!(hero.gain_xp(500), Some(7));
    }

    #[test]
    fn modifiers_follow_dnd_table() {
        let hero = hero();
        assert_eq!(hero.modifier(Ability::Strength), 2);
        assert_eq!(hero.modifier(Ability::Charisma), -1);
        assert_eq!(hero.modifier(Ability::Intelligence), 0);
    }
}
