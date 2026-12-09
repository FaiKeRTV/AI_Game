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
    /// Мана (магическая энергия).
    mp: u16,
    max_mp: u16,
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

// Таблица накопленного XP для каждого уровня (1..=20).
// Индекс = уровень - 1. Значение = всего XP нужно для этого уровня.
const XP_TABLE: [u32; 20] = [
    0,       // 1
    300,     // 2
    900,     // 3
    2700,    // 4
    6500,    // 5
    14000,   // 6
    23000,   // 7
    34000,   // 8
    48000,   // 9
    64000,   // 10
    85000,   // 11
    100000,  // 12
    120000,  // 13
    140000,  // 14
    165000,  // 15
    195000,  // 16
    225000,  // 17
    265000,  // 18
    320000,  // 19
    385000,  // 20
];

/// Возвращает общий XP, необходимый для достижения `level` (1+).
/// Для уровней 1..=20 — таблица. Для 21+ — формула роста.
pub fn xp_for_level(level: u8) -> u32 {
    if level == 0 {
        return 0;
    }
    if level <= 20 {
        return XP_TABLE[(level - 1) as usize];
    }
    // Уровни 21+: прирост растёт линейно от последнего известного (65000 за 20→21).
    // increment(L) = 65000 + (L - 20) * 15000
    let mut total = XP_TABLE[19]; // XP для 20 уровня
    for l in 21..=level {
        let inc = 65000 + (l - 20) as u32 * 15000;
        total = total.saturating_add(inc);
    }
    total
}

/// XP, необходимый для перехода с `level` на `level + 1`.
pub fn xp_for_next_level(level: u8) -> u32 {
    xp_for_level(level + 1).saturating_sub(xp_for_level(level))
}

/// Базовые HP для любого персонажа на 1 уровне.
pub const BASE_HP: u16 = 20;
/// Прирост HP за уровень.
pub const HP_PER_LEVEL: u16 = 3;
/// Прирост HP за очко базового Телосложения.
pub const HP_PER_CON: u16 = 5;
/// Базовая мана за уровень интеллекта.
pub const BASE_MP_PER_INT: u16 = 5;
/// Мана за уровень.
pub const MP_PER_LEVEL: u16 = 3;

impl Character {
    /// Создаёт героя выбранного класса: все характеристики равны 0.
    /// HP рассчитывается автоматически: 20 + базовое_телосложение*5.
    pub fn new(
        name: impl Into<String>,
        class: Class,
        ac: u8,
    ) -> Result<Self, CharacterError> {
        Self::with_base(name, class, [0; 6], ac)
    }

/// Создаёт героя с явными базовыми характеристиками (для тестов и контента).
    /// HP рассчитывается автоматически: 20 + уровень*3 + базовое_телосложение*5.
    pub fn with_base(
        name: impl Into<String>,
        class: Class,
        base: [u8; 6],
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
        if ac == 0 {
            return Err(CharacterError::ZeroArmor);
        }

        // HP = 20 (база) + уровень*3 + базовое_телосложение*5
        let con = base[Ability::Constitution.index()];
        let max_hp = BASE_HP + HP_PER_LEVEL + HP_PER_CON * con as u16;

        let intelligence = base[Ability::Intelligence.index()];
        let max_mp = (BASE_MP_PER_INT * intelligence as u16) + MP_PER_LEVEL;

        Ok(Self {
            name,
            class,
            level: 1,
            xp: 0,
            hp: max_hp,
            max_hp,
            mp: max_mp,
            max_mp,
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
        if ability == Ability::Intelligence {
            self.recalc_max_mp();
        } else if ability == Ability::Constitution {
            self.recalc_max_hp();
        }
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

    /// Текущая мана.
    pub fn mp(&self) -> u16 {
        self.mp
    }

    /// Максимальная мана.
    pub fn max_mp(&self) -> u16 {
        self.max_mp
    }

    /// Пытается потратить ману. Возвращает true, если удалось.
    pub fn spend_mp(&mut self, cost: u16) -> bool {
        if self.mp >= cost {
            self.mp -= cost;
            true
        } else {
            false
        }
    }

    /// Восстанавливает ману (не выше максимума).
    pub fn restore_mp(&mut self, amount: u16) -> u16 {
        let missing = self.max_mp - self.mp;
        let restored = amount.min(missing);
        self.mp += restored;
        restored
    }

    /// Полностью восстанавливает ману.
    pub fn restore_full_mp(&mut self) {
        self.mp = self.max_mp;
    }

    /// Пересчитывает максимальную ману на основе интеллекта и уровня.
    /// Вызывается при повышении уровня или изменении интеллекта.
    fn recalc_max_mp(&mut self) {
        let intelligence = self.score(Ability::Intelligence);
        let new_max = (BASE_MP_PER_INT * intelligence as u16) + (MP_PER_LEVEL * self.level as u16);
        let ratio = if self.max_mp > 0 {
            self.mp as f32 / self.max_mp as f32
        } else {
            1.0
        };
        self.max_mp = new_max;
        self.mp = (new_max as f32 * ratio).round() as u16;
    }

        /// Пересчитывает максимальное HP на основе уровня и базового Телосложения.
    /// Вызывается при повышении уровня или изменении Телосложения.
    fn recalc_max_hp(&mut self) {
        let con = self.base[Ability::Constitution.index()];
        let new_max = BASE_HP + HP_PER_LEVEL * self.level as u16 + HP_PER_CON * con as u16;
        let ratio = if self.max_hp > 0 {
            self.hp as f32 / self.max_hp as f32
        } else {
            1.0
        };
        self.max_hp = new_max;
        self.hp = (new_max as f32 * ratio).round() as u16;
    }

    /// Начисляет опыт; возвращает новый уровень, если он вырос.
    ///
    /// За каждый уровень: +1 очко характеристик, +3 HP, пересчёт маны.
    /// Максимальный уровень не ограничен.
    pub fn gain_xp(&mut self, amount: u32) -> Option<u8> {
        self.xp = self.xp.saturating_add(amount);
        let mut leveled = false;
        while self.xp >= xp_for_next_level(self.level) {
            self.level += 1;
            self.unspent_points = self.unspent_points.saturating_add(1);
            self.recalc_max_hp();
            self.recalc_max_mp();
            leveled = true;
        }
        leveled.then_some(self.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hero() -> Character {
            // Warrior с CON=13: HP = 20 + 3*1 + 5*13 = 20+3+65 = 88
            Character::with_base("Кейл", Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
                .expect("валидный герой")
        }

        #[test]
    fn new_hero_starts_at_zero() {
        let hero = Character::new("Новичок", Class::Rogue, 10).expect("герой");
        for ability in Ability::ALL {
            assert_eq!(hero.base_score(ability), 0);
            assert_eq!(hero.score(ability), 0);
        }
        assert_eq!(hero.unspent_points(), 0);
        // Rogue с CON=0: HP = 20 + 3*1 + 5*0 = 23
        assert_eq!(hero.max_hp(), 23);
    }

        #[test]
    fn constructor_rejects_invalid_values() {
        assert_eq!(
            Character::new("", Class::Warrior, 10),
            Err(CharacterError::EmptyName)
        );
        assert_eq!(
            Character::with_base("Кейл", Class::Warrior, [21, 0, 0, 0, 0, 0], 10),
            Err(CharacterError::Characteristic { value: 21 })
        );
        assert_eq!(
            Character::new("Кейл", Class::Warrior, 0),
            Err(CharacterError::ZeroArmor)
        );
    }

        #[test]
    fn damage_and_heal_are_clamped() {
        let mut hero = hero();
        assert_eq!(hero.take_damage(10), 10);
        assert_eq!(hero.hp(), 78);
        assert_eq!(hero.take_damage(100), 78);
        assert_eq!(hero.hp(), 0);
        assert!(hero.is_down());
        assert_eq!(hero.heal(100), 88);
        assert_eq!(hero.hp(), 88);
        assert_eq!(hero.heal(1), 0);
    }

        #[test]
    fn set_hp_is_clamped_to_max() {
        let mut hero = hero();
        hero.set_hp(10);
        assert_eq!(hero.hp(), 10);
        hero.set_hp(999);
        assert_eq!(hero.hp(), 88);
        hero.set_hp(0);
        assert!(hero.is_down());
    }

        #[test]
    fn xp_levels_up_and_grants_points() {
        let mut hero = hero();
        // Уровень 1 -> 2: нужно 300 XP
        assert_eq!(hero.gain_xp(299), None);
        assert_eq!(hero.level(), 1);
        assert_eq!(hero.gain_xp(1), Some(2));
        assert_eq!(hero.level(), 2);
        assert_eq!(hero.unspent_points(), 1);
        // HP на 2 уровне: 20 + 3*2 + 5*13 = 20+6+65 = 91
        assert_eq!(hero.max_hp(), 91);
        
        // Уровень 2 -> 3: нужно 600 XP (всего 900)
        // Сейчас 300 XP, даём 600 -> всего 900 = уровень 3
        assert_eq!(hero.gain_xp(600), Some(3));
        assert_eq!(hero.level(), 3);
        assert_eq!(hero.unspent_points(), 2);
    }

    #[test]
    fn xp_table_matches_spec() {
        // Проверяем таблицу XP из спецификации
        assert_eq!(xp_for_level(1), 0);
        assert_eq!(xp_for_level(2), 300);
        assert_eq!(xp_for_level(3), 900);
        assert_eq!(xp_for_level(4), 2700);
        assert_eq!(xp_for_level(5), 6500);
        assert_eq!(xp_for_level(10), 64000);
        assert_eq!(xp_for_level(20), 385000);
    }

    #[test]
    fn xp_grows_beyond_level_20() {
        // Уровень 21: прирост = 65000 + 1*15000 = 80000, всего = 385000 + 80000 = 465000
        assert_eq!(xp_for_level(21), 465000);
        // Уровень 22: прирост = 65000 + 2*15000 = 95000, всего = 465000 + 95000 = 560000
        assert_eq!(xp_for_level(22), 560000);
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
        // Уровень 1 -> 2: нужно 300 XP
        hero.gain_xp(300);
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
