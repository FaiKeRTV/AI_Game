//! Персонаж: характеристики (старт с нуля), уровень, HP, AC и класс.
//!
//! Инварианты: базовые характеристики `0..=20`, `0 <= hp <= max_hp`,
//! уровень `>= 1`. Итоговая характеристика = база + бонус снаряжения, но не ниже 0.
//! Поля приватные, мутация только методами.

use super::class::Class;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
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

impl Ability {
    pub const ALL: [Ability; 6] = [
        Ability::Strength,
        Ability::Dexterity,
        Ability::Constitution,
        Ability::Intelligence,
        Ability::Wisdom,
        Ability::Charisma,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Strength => 0,
            Self::Dexterity => 1,
            Self::Constitution => 2,
            Self::Intelligence => 3,
            Self::Wisdom => 4,
            Self::Charisma => 5,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

/// Предел базовой характеристики от прокачки.
pub const MAX_BASE_SCORE: u8 = 20;
/// Предел итоговой характеристики с учётом снаряжения.
pub const MAX_SCORE: u8 = 30;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CharacterError {
    #[error("имя персонажа не может быть пустым")]
    EmptyName,
    #[error("характеристика {value} вне диапазона 0..=20")]
    Characteristic { value: u8 },
    #[error("максимальное здоровье должно быть больше нуля")]
    ZeroHealth,
    #[error("класс брони должен быть больше нуля")]
    ZeroArmor,
    #[error("нет нераспределённых очков характеристик")]
    NoPoints,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Character {
    name: String,
    #[serde(default)]
    class: Class,
    level: u8,
    xp: u32,
    hp: u16,
    max_hp: u16,
    ac: u8,
    /// Базовые характеристики: старт с нуля, рост от прокачки.
    #[serde(default)]
    base: [u8; 6],
    /// Суммарные бонусы надетого снаряжения.
    #[serde(default)]
    equipment_bonus: [i8; 6],
    /// Нераспределённые очки характеристик от уровней.
    #[serde(default)]
    unspent_points: u8,
    /// Стартовая биография/мотивация персонажа.
    #[serde(default)]
    bio: String,
}

const XP_PER_LEVEL: u32 = 100;
const MAX_LEVEL: u8 = 20;

impl Character {
    /// Создаёт героя выбранного класса: все характеристики равны 0.
    pub fn new(
        name: impl Into<String>,
        class: Class,
        max_hp: u16,
        ac: u8,
    ) -> Result<Self, CharacterError> {
        Self::with_base(name, class, [0; 6], max_hp, ac)
    }

    /// Создаёт героя с явными базовыми характеристиками (для тестов и контента).
    pub fn with_base(
        name: impl Into<String>,
        class: Class,
        base: [u8; 6],
        max_hp: u16,
        ac: u8,
    ) -> Result<Self, CharacterError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(CharacterError::EmptyName);
        }
        for value in base {
            if value > MAX_BASE_SCORE {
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
            class,
            level: 1,
            xp: 0,
            hp: max_hp,
            max_hp,
            ac,
            base,
            equipment_bonus: [0; 6],
            unspent_points: 0,
            bio: String::new(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn class(&self) -> Class {
        self.class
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

    pub fn unspent_points(&self) -> u8 {
        self.unspent_points
    }

    pub fn has_unspent_points(&self) -> bool {
        self.unspent_points > 0
    }

    pub fn bio(&self) -> &str {
        &self.bio
    }

    pub fn set_bio(&mut self, bio: impl Into<String>) {
        self.bio = bio.into();
    }

    pub fn is_down(&self) -> bool {
        self.hp == 0
    }

    /// Базовая характеристика без снаряжения.
    pub fn base_score(&self, ability: Ability) -> u8 {
        self.base[ability.index()]
    }

    /// Бонус характеристики от надетого снаряжения.
    pub fn equipment_bonus(&self, ability: Ability) -> i8 {
        self.equipment_bonus[ability.index()]
    }

    /// Все бонусы снаряжения одним массивом (порядок `Ability::ALL`).
    pub fn equipment_bonus_array(&self) -> [i8; 6] {
        self.equipment_bonus
    }

    /// Итоговая характеристика: база + снаряжение, но не ниже 0.
    pub fn score(&self, ability: Ability) -> u8 {
        let total =
            i16::from(self.base[ability.index()]) + i16::from(self.equipment_bonus[ability.index()]);
        total.clamp(0, i16::from(MAX_SCORE)) as u8
    }

    /// Модификатор характеристики равен её итоговому значению.
    ///
    /// Базовое значение 0 означает «без бонуса»: каждая единица от прокачки
    /// или снаряжения даёт ровно +1 к броскам.
    pub fn modifier(&self, ability: Ability) -> i8 {
        self.score(ability) as i8
    }

    /// Обновляет бонусы снаряжения (вызывается движком при смене экипировки).
    pub fn set_equipment_bonus(&mut self, bonus: [i8; 6]) {
        self.equipment_bonus = bonus;
    }

    /// Тратит очко характеристик на рост базового значения.
    pub fn allocate_point(&mut self, ability: Ability) -> Result<(), CharacterError> {
        if self.unspent_points == 0 {
            return Err(CharacterError::NoPoints);
        }
        let index = ability.index();
        if self.base[index] >= MAX_BASE_SCORE {
            return Err(CharacterError::Characteristic {
                value: self.base[index],
            });
        }
        self.base[index] += 1;
        self.unspent_points -= 1;
        Ok(())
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
    ///
    /// За каждый уровень: +1 очко характеристик и прирост максимума HP по классу.
    pub fn gain_xp(&mut self, amount: u32) -> Option<u8> {
        self.xp = self.xp.saturating_add(amount);
        let mut leveled = false;
        while self.level < MAX_LEVEL && self.xp >= u32::from(self.level) * XP_PER_LEVEL {
            self.level += 1;
            self.unspent_points = self.unspent_points.saturating_add(1);
            self.max_hp = self
                .max_hp
                .saturating_add(u16::from(self.class.hp_per_level()));
            leveled = true;
        }
        leveled.then_some(self.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hero() -> Character {
        Character::with_base("Кейл", Class::Warrior, [14, 12, 13, 10, 15, 8], 45, 15)
            .expect("валидный герой")
    }

    #[test]
    fn new_hero_starts_at_zero() {
        let hero = Character::new("Новичок", Class::Rogue, 8, 10).expect("герой");
        for ability in Ability::ALL {
            assert_eq!(hero.base_score(ability), 0);
            assert_eq!(hero.score(ability), 0);
        }
        assert_eq!(hero.unspent_points(), 0);
    }

    #[test]
    fn constructor_rejects_invalid_values() {
        assert_eq!(
            Character::new("", Class::Warrior, 10, 10),
            Err(CharacterError::EmptyName)
        );
        assert_eq!(
            Character::with_base("Кейл", Class::Warrior, [21, 0, 0, 0, 0, 0], 10, 10),
            Err(CharacterError::Characteristic { value: 21 })
        );
        assert_eq!(
            Character::new("Кейл", Class::Warrior, 0, 10),
            Err(CharacterError::ZeroHealth)
        );
        assert_eq!(
            Character::new("Кейл", Class::Warrior, 10, 0),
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
    fn xp_levels_up_and_grants_points() {
        let mut hero = hero();
        assert_eq!(hero.gain_xp(99), None);
        assert_eq!(hero.level(), 1);
        assert_eq!(hero.gain_xp(1), Some(2));
        assert_eq!(hero.level(), 2);
        assert_eq!(hero.unspent_points(), 1);
        assert_eq!(hero.max_hp(), 45 + u16::from(Class::Warrior.hp_per_level()));
        assert_eq!(hero.gain_xp(500), Some(7));
    }

    #[test]
    fn equipment_bonus_is_added_and_clamped_at_zero() {
        let mut hero = hero();
        let mut bonus = [0i8; 6];
        bonus[Ability::Strength.index()] = 3;
        bonus[Ability::Charisma.index()] = -100;
        hero.set_equipment_bonus(bonus);
        assert_eq!(hero.score(Ability::Strength), 17);
        assert_eq!(hero.equipment_bonus(Ability::Strength), 3);
        assert_eq!(hero.score(Ability::Charisma), 0, "штраф не уводит ниже нуля");
    }

    #[test]
    fn allocating_points_grows_base() {
        let mut hero = hero();
        assert_eq!(
            hero.allocate_point(Ability::Strength),
            Err(CharacterError::NoPoints)
        );
        hero.gain_xp(100);
        assert_eq!(hero.unspent_points(), 1);
        hero.allocate_point(Ability::Strength).expect("очко есть");
        assert_eq!(hero.base_score(Ability::Strength), 15);
        assert_eq!(hero.unspent_points(), 0);
    }

    #[test]
    fn modifier_equals_score() {
        let hero = hero();
        assert_eq!(hero.modifier(Ability::Strength), 14);
        assert_eq!(hero.modifier(Ability::Charisma), 8);
        assert_eq!(hero.modifier(Ability::Intelligence), 10);
    }
}
