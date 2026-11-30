//! Участник боя: HP, AC, бонус атаки, кости урона и позиция.

use uuid::Uuid;

use crate::rules::Dice;

use super::grid::Pos;

pub const DEFAULT_SPEED: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Игрок,
    Враг,
}

impl Side {
    pub fn is_enemy_of(self, other: Side) -> bool {
        self != other
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Combatant {
    id: Uuid,
    name: String,
    side: Side,
    hp: i16,
    max_hp: i16,
    ac: u8,
    attack_bonus: i8,
    damage: Dice,
    speed: u8,
    pos: Pos,
    initiative: i8,
    initiative_bonus: i8,
    dodging: bool,
}

impl Combatant {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: Uuid,
        name: impl Into<String>,
        side: Side,
        max_hp: i16,
        ac: u8,
        attack_bonus: i8,
        damage: Dice,
        speed: u8,
        pos: Pos,
    ) -> Self {
        let max_hp = max_hp.max(1);
        Self {
            id,
            name: name.into(),
            side,
            hp: max_hp,
            max_hp,
            ac,
            attack_bonus,
            damage,
            speed: speed.max(1),
            pos,
            initiative: 0,
            initiative_bonus: 0,
            dodging: false,
        }
    }

    pub fn with_initiative_bonus(mut self, bonus: i8) -> Self {
        self.initiative_bonus = bonus;
        self
    }

    /// Текущее здоровье не выше максимума: герой входит в бой уже раненым.
    pub fn with_hp(mut self, hp: i16) -> Self {
        self.hp = hp.clamp(0, self.max_hp);
        self
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn side(&self) -> Side {
        self.side
    }

    pub fn hp(&self) -> i16 {
        self.hp
    }

    pub fn max_hp(&self) -> i16 {
        self.max_hp
    }

    pub fn ac(&self) -> u8 {
        self.ac
    }

    pub fn attack_bonus(&self) -> i8 {
        self.attack_bonus
    }

    pub fn damage(&self) -> Dice {
        self.damage
    }

    pub fn speed(&self) -> u8 {
        self.speed
    }

    pub fn pos(&self) -> Pos {
        self.pos
    }

    pub fn initiative(&self) -> i8 {
        self.initiative
    }

    pub fn initiative_bonus(&self) -> i8 {
        self.initiative_bonus
    }

    pub fn is_alive(&self) -> bool {
        self.hp > 0
    }

    pub fn is_dodging(&self) -> bool {
        self.dodging
    }

    pub fn is_wounded(&self) -> bool {
        i32::from(self.hp) * 4 <= i32::from(self.max_hp)
    }

    pub fn set_initiative(&mut self, initiative: i8) {
        self.initiative = initiative;
    }

    pub fn set_dodging(&mut self, dodging: bool) {
        self.dodging = dodging;
    }

    pub fn set_pos(&mut self, pos: Pos) {
        self.pos = pos;
    }

    /// Наносит урон, возвращая фактически снятое здоровье.
    pub fn take_damage(&mut self, amount: u16) -> u16 {
        let amount = i16::try_from(amount).unwrap_or(i16::MAX);
        let applied = amount.min(self.hp.max(0));
        self.hp -= applied;
        applied as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fighter() -> Combatant {
        Combatant::new(
            Uuid::from_u128(1),
            "Кейл",
            Side::Игрок,
            10,
            15,
            4,
            Dice::parse("1d8+2").expect("кости"),
            DEFAULT_SPEED,
            Pos::new(1, 1),
        )
    }

    #[test]
    fn hp_is_clamped_at_zero() {
        let mut hero = fighter();
        assert_eq!(hero.take_damage(4), 4);
        assert_eq!(hero.hp(), 6);
        assert_eq!(hero.take_damage(100), 6);
        assert_eq!(hero.hp(), 0);
        assert!(!hero.is_alive());
    }

    #[test]
    fn wounded_threshold_is_quarter() {
        let mut hero = fighter();
        assert!(!hero.is_wounded());
        hero.take_damage(8);
        assert!(hero.is_wounded());
    }

    #[test]
    fn sides_are_hostile_to_each_other() {
        assert!(Side::Игрок.is_enemy_of(Side::Враг));
        assert!(!Side::Враг.is_enemy_of(Side::Враг));
    }
}
