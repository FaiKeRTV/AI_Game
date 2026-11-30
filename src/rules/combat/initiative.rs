//! Инициатива: d20 + бонус, ничьи в пользу игрока.

use uuid::Uuid;

use crate::domain::combat::combatant::{Combatant, Side};
use crate::rules::Rng;

pub fn roll(combatants: &mut [Combatant], rng: &mut impl Rng) {
    for combatant in combatants.iter_mut() {
        let roll = rng.roll_d20();
        combatant.set_initiative((roll as i8).saturating_add(combatant.initiative_bonus()));
    }
}

/// Порядок ходов: инициатива по убыванию, при равенстве первым идёт игрок.
pub fn order(combatants: &[Combatant]) -> Vec<Uuid> {
    let mut alive: Vec<&Combatant> = combatants.iter().filter(|c| c.is_alive()).collect();
    alive.sort_by(|a, b| {
        b.initiative()
            .cmp(&a.initiative())
            .then_with(|| side_rank(a.side()).cmp(&side_rank(b.side())))
            .then_with(|| a.name().cmp(b.name()))
    });
    alive.iter().map(|combatant| combatant.id()).collect()
}

fn side_rank(side: Side) -> u8 {
    match side {
        Side::Игрок => 0,
        Side::Враг => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::grid::Pos;
    use crate::rules::{Dice, FixedRng};

    fn combatant(id: u128, side: Side) -> Combatant {
        Combatant::new(
            Uuid::from_u128(id),
            format!("боец-{id}"),
            side,
            5,
            10,
            0,
            Dice::default(),
            6,
            Pos::new(1, 1),
        )
    }

    #[test]
    fn ties_favor_player() {
        let mut hero = combatant(1, Side::Игрок);
        let mut goblin = combatant(2, Side::Враг);
        hero.set_initiative(12);
        goblin.set_initiative(12);
        let order = order(&[goblin, hero]);
        assert_eq!(order, vec![Uuid::from_u128(1), Uuid::from_u128(2)]);
    }

    #[test]
    fn initiative_uses_bonus() {
        let mut hero = combatant(1, Side::Игрок);
        hero = hero.with_initiative_bonus(3);
        let mut rng = FixedRng::new([10]);
        roll(std::slice::from_mut(&mut hero), &mut rng);
        assert_eq!(hero.initiative(), 13);
    }
}
