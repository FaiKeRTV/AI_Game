//! Участник боя: HP, характеристики, теги, состояния и дистанция.
//!
//! Сетки нет: положение задаётся полосой `Range` относительно игрока.

use uuid::Uuid;

use crate::domain::character::{Ability, Character};
use crate::rules::Dice;

use super::scene::Range;
use super::tags::{Condition, DamageKind, Tag};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Игрок,
    Враг,
}

impl Side {
    pub fn is_enemy_of(self, other: Side) -> bool {
        self != other
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Игрок => "игрок",
            Self::Враг => "враг",
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Combatant {
    id: Uuid,
    name: String,
    side: Side,
    hp: i16,
    max_hp: i16,
    mp: u16,
    max_mp: u16,
    abilities: [u8; 6],
    level: u8,
    damage: Dice,
    tags: Vec<Tag>,
    conditions: Vec<Condition>,
    range: Range,
    morale: i8,
}

impl Combatant {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: Uuid,
        name: impl Into<String>,
        side: Side,
        max_hp: i16,
        abilities: [u8; 6],
        level: u8,
        damage: Dice,
        range: Range,
    ) -> Self {
        let max_hp = max_hp.max(1);
        Self {
            id,
            name: name.into(),
            side,
            hp: max_hp,
            max_hp,
            mp: 0,
            max_mp: 0,
            abilities: abilities.map(|value| value.min(20)),
            level: level.max(1),
            damage,
            tags: Vec::new(),
            conditions: Vec::new(),
            range,
            morale: 0,
        }
    }

    /// Герой входит в бой с текущим здоровьем, маной и своими характеристиками.
    pub fn from_character(id: Uuid, character: &Character, damage: Dice, range: Range) -> Self {
        let abilities = [
            character.score(Ability::Strength),
            character.score(Ability::Dexterity),
            character.score(Ability::Constitution),
            character.score(Ability::Intelligence),
            character.score(Ability::Wisdom),
            character.score(Ability::Charisma),
        ];
        let mut combatant = Self::new(
            id,
            character.name(),
            Side::Игрок,
            character.max_hp() as i16,
            abilities,
            character.level(),
            damage,
            range,
        );
        combatant.hp = i16::try_from(character.hp())
            .unwrap_or(i16::MAX)
            .clamp(0, combatant.max_hp);
        combatant.mp = character.mp();
        combatant.max_mp = character.max_mp();
        combatant
    }

    pub fn with_tags(mut self, tags: impl IntoIterator<Item = Tag>) -> Self {
        self.tags.extend(tags);
        self
    }

    pub fn with_morale(mut self, morale: i8) -> Self {
        self.morale = morale;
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

    pub fn level(&self) -> u8 {
        self.level
    }

    pub fn damage(&self) -> Dice {
        self.damage
    }

    pub fn tags(&self) -> &[Tag] {
        &self.tags
    }

    pub fn conditions(&self) -> &[Condition] {
        &self.conditions
    }

    pub fn range(&self) -> Range {
        self.range
    }

    pub fn morale(&self) -> i8 {
        self.morale
    }

    pub fn mp(&self) -> u16 {
        self.mp
    }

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

    pub fn is_alive(&self) -> bool {
        self.hp > 0
    }

    pub fn is_wounded(&self) -> bool {
        i32::from(self.hp) * 4 <= i32::from(self.max_hp)
    }

    pub fn ability_score(&self, ability: Ability) -> u8 {
        let index = match ability {
            Ability::Strength => 0,
            Ability::Dexterity => 1,
            Ability::Constitution => 2,
            Ability::Intelligence => 3,
            Ability::Wisdom => 4,
            Ability::Charisma => 5,
        };
        self.abilities[index]
    }

    /// Модификатор характеристики равен её значению (база 0 = без бонуса).
    pub fn ability_mod(&self, ability: Ability) -> i8 {
        self.ability_score(ability) as i8
    }

    pub fn has_condition(&self, condition: Condition) -> bool {
        self.conditions.contains(&condition)
    }

    pub fn add_condition(&mut self, condition: Condition) {
        if !self.has_condition(condition) {
            self.conditions.push(condition);
        }
    }

    pub fn remove_condition(&mut self, condition: Condition) {
        self.conditions.retain(|current| *current != condition);
    }

    pub fn set_range(&mut self, range: Range) {
        self.range = range;
    }

    pub fn adjust_range(&mut self, closer: bool) {
        self.range = if closer {
            self.range.closer()
        } else {
            self.range.farther()
        };
    }

    /// Наносит урон, возвращая фактически снятое здоровье.
    pub fn take_damage(&mut self, amount: u16) -> u16 {
        let amount = i16::try_from(amount).unwrap_or(i16::MAX);
        let applied = amount.min(self.hp.max(0));
        self.hp -= applied;
        applied as u16
    }

    pub fn vulnerability_bonus(&self, kind: DamageKind) -> i8 {
        self.tags
            .iter()
            .map(|tag| tag.vulnerability_bonus(kind))
            .sum()
    }

    pub fn resistance_malus(&self, kind: DamageKind) -> i8 {
        self.tags.iter().map(|tag| tag.resistance_malus(kind)).sum()
    }

    pub fn immune_to(&self, kind: DamageKind) -> bool {
        self.tags.iter().any(|tag| tag.immunity(kind))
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
            [14, 12, 13, 10, 15, 8],
            1,
            Dice::parse("1d8+2").expect("кости"),
            Range::Вплотную,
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
    fn ability_modifiers_equal_scores() {
        let hero = fighter();
        assert_eq!(hero.ability_mod(Ability::Strength), 14);
        assert_eq!(hero.ability_mod(Ability::Charisma), 8);
    }

    #[test]
    fn conditions_are_unique() {
        let mut hero = fighter();
        hero.add_condition(Condition::Ослеплён);
        hero.add_condition(Condition::Ослеплён);
        assert_eq!(hero.conditions().len(), 1);
        hero.remove_condition(Condition::Ослеплён);
        assert!(hero.conditions().is_empty());
    }

    #[test]
    fn tags_drive_damage_modifiers() {
        let golem = fighter()
            .with_tags([Tag::material(crate::domain::combat::tags::Material::Дерево)])
            .with_tags([Tag::vulnerable(DamageKind::Огонь, 5)]);
        assert_eq!(golem.vulnerability_bonus(DamageKind::Огонь), 5);
        assert_eq!(golem.resistance_malus(DamageKind::Огонь), 0);
        assert!(!golem.immune_to(DamageKind::Огонь));
    }

    #[test]
    fn range_moves_toward_and_away() {
        let mut hero = fighter();
        hero.adjust_range(false);
        assert_eq!(hero.range(), Range::Близко);
        hero.adjust_range(true);
        assert_eq!(hero.range(), Range::Вплотную);
    }
}
