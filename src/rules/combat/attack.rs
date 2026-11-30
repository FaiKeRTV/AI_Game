//! Атака: d20 + бонус против AC с укрытием, крит на натуральной 20.

use crate::domain::combat::combatant::Combatant;
use crate::rules::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackResult {
    pub roll: u8,
    pub total: i16,
    pub ac: i16,
    pub hit: bool,
    pub crit: bool,
    pub damage: u16,
}

pub fn resolve(
    attacker: &Combatant,
    target: &Combatant,
    cover_bonus: i16,
    advantage: bool,
    disadvantage: bool,
    rng: &mut impl Rng,
) -> AttackResult {
    let roll = match (advantage, disadvantage) {
        (true, false) => rng.roll_d20().max(rng.roll_d20()),
        (false, true) => rng.roll_d20().min(rng.roll_d20()),
        _ => rng.roll_d20(),
    };

    let ac = i16::from(target.ac()) + cover_bonus;
    let total = i16::from(roll) + i16::from(attacker.attack_bonus());
    let crit = roll == 20;
    let hit = roll != 1 && (crit || total >= ac);

    let damage = if hit {
        let dice = attacker.damage();
        if crit {
            // Удваиваются кости, модификатор добавляется один раз.
            let bonus = i32::from(dice.bonus());
            let twice = i32::from(dice.roll(rng)) + i32::from(dice.roll(rng)) - bonus;
            twice.max(0) as u16
        } else {
            dice.roll(rng)
        }
    } else {
        0
    };

    AttackResult {
        roll,
        total,
        ac,
        hit,
        crit,
        damage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::combatant::Side;
    use crate::domain::combat::grid::Pos;
    use crate::rules::{Dice, FixedRng};
    use uuid::Uuid;

    fn attacker() -> Combatant {
        Combatant::new(
            Uuid::from_u128(1),
            "Кейл",
            Side::Игрок,
            12,
            15,
            4,
            Dice::parse("1d6+2").expect("кости"),
            6,
            Pos::new(1, 1),
        )
    }

    fn target() -> Combatant {
        Combatant::new(
            Uuid::from_u128(2),
            "Гоблин",
            Side::Враг,
            7,
            12,
            2,
            Dice::parse("1d4").expect("кости"),
            6,
            Pos::new(2, 1),
        )
    }

    #[test]
    fn natural_twenty_is_crit() {
        let mut rng = FixedRng::new([20, 5, 5]);
        let result = resolve(&attacker(), &target(), 0, false, false, &mut rng);
        assert!(result.hit);
        assert!(result.crit);
        assert_eq!(result.damage, 12);
    }

    #[test]
    fn natural_one_misses() {
        let mut rng = FixedRng::new([1]);
        let result = resolve(&attacker(), &target(), 0, false, false, &mut rng);
        assert!(!result.hit);
        assert_eq!(result.damage, 0);
    }

    #[test]
    fn cover_raises_ac() {
        let mut rng = FixedRng::new([10]);
        let without = resolve(&attacker(), &target(), 0, false, false, &mut rng);
        let mut rng = FixedRng::new([10]);
        let with = resolve(&attacker(), &target(), 2, false, false, &mut rng);
        assert_eq!(without.total, 14);
        assert!(without.hit);
        assert_eq!(with.ac, 14);
        assert!(with.hit);
        assert!(with.total >= with.ac);
    }

    #[test]
    fn advantage_picks_higher_roll() {
        let mut rng = FixedRng::new([3, 18]);
        let result = resolve(&attacker(), &target(), 0, true, false, &mut rng);
        assert_eq!(result.roll, 18);
    }
}
