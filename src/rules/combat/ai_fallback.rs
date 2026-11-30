//! Фолбэк без сети: атаковать, если рядом, иначе идти к ближайшему врагу, отходить при HP < 25%.

use uuid::Uuid;

use crate::domain::combat::encounter::Encounter;
use crate::domain::combat::intent::CombatIntent;
use crate::rules::combat::movement;

pub fn decide(encounter: &Encounter, actor: Uuid) -> CombatIntent {
    let Some(actor_ref) = encounter.combatant(actor) else {
        return CombatIntent::end_turn(actor);
    };
    if encounter.action_used() || !actor_ref.is_alive() {
        return CombatIntent::end_turn(actor);
    }

    let Some(nearest) = encounter
        .combatants()
        .iter()
        .filter(|other| other.is_alive() && other.side().is_enemy_of(actor_ref.side()))
        .min_by_key(|other| other.pos().distance(actor_ref.pos()))
    else {
        return CombatIntent::end_turn(actor);
    };

    if actor_ref.pos().distance(nearest.pos()) <= 1 && !actor_ref.is_wounded() {
        return CombatIntent::attack(actor, nearest.id());
    }

    let reachable: Vec<_> =
        movement::reachable(encounter.grid(), actor_ref.pos(), encounter.movement_left())
            .into_iter()
            .filter(|(pos, _)| encounter.combatant_at(*pos).is_none() && *pos != actor_ref.pos())
            .collect();

    if actor_ref.is_wounded() {
        let retreat = reachable
            .iter()
            .filter(|(pos, _)| pos.distance(actor_ref.pos()) == 1)
            .max_by_key(|(pos, _)| pos.distance(nearest.pos()));
        if let Some((pos, _)) = retreat
            && pos.distance(nearest.pos()) > actor_ref.pos().distance(nearest.pos())
        {
            return CombatIntent::retreat(actor, *pos);
        }
    }

    if actor_ref.pos().distance(nearest.pos()) <= 1 {
        return CombatIntent::attack(actor, nearest.id());
    }

    let closest = reachable
        .iter()
        .min_by_key(|(pos, _)| pos.distance(nearest.pos()));
    if let Some((pos, _)) = closest
        && pos.distance(nearest.pos()) < actor_ref.pos().distance(nearest.pos())
    {
        return CombatIntent::dash(actor, *pos);
    }

    CombatIntent::end_turn(actor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::combatant::{Combatant, Side};
    use crate::domain::combat::grid::{Grid, Pos};
    use crate::domain::combat::intent::ActionKind;
    use crate::rules::{Dice, FixedRng};

    fn combat(goblin_hp: i16, goblin_pos: Pos, hero_pos: Pos) -> Encounter {
        let grid = Grid::new(8, 3).expect("арена");
        let hero = Combatant::new(
            Uuid::from_u128(1),
            "Кейл",
            Side::Игрок,
            10,
            12,
            3,
            Dice::default(),
            6,
            hero_pos,
        )
        .with_initiative_bonus(10);
        let goblin = Combatant::new(
            Uuid::from_u128(2),
            "Гоблин",
            Side::Враг,
            goblin_hp,
            10,
            1,
            Dice::default(),
            6,
            goblin_pos,
        );
        let mut rng = FixedRng::new([10, 1]);
        Encounter::new(grid, vec![hero, goblin], &mut rng).expect("бой")
    }

    #[test]
    fn enemy_advances_toward_player() {
        let encounter = combat(8, Pos::new(6, 1), Pos::new(1, 1));
        let goblin = Uuid::from_u128(2);
        let intent = decide(&encounter, goblin);
        assert_eq!(intent.action, ActionKind::Рывок);
    }

    #[test]
    fn adjacent_enemy_attacks() {
        let encounter = combat(8, Pos::new(2, 1), Pos::new(1, 1));
        let goblin = Uuid::from_u128(2);
        let intent = decide(&encounter, goblin);
        assert_eq!(intent.action, ActionKind::Атака);
    }

    #[test]
    fn wounded_enemy_retreats() {
        let mut encounter = combat(8, Pos::new(3, 1), Pos::new(1, 1));
        let goblin = Uuid::from_u128(2);
        if let Some(combatant) = encounter.combatant_mut(goblin) {
            combatant.take_damage(6);
        }
        assert!(encounter.combatant(goblin).expect("гоблин").is_wounded());
        let intent = decide(&encounter, goblin);
        assert_eq!(intent.action, ActionKind::Отход);
    }

    #[test]
    fn fallback_never_hangs() {
        let mut encounter = combat(8, Pos::new(6, 1), Pos::new(1, 1));
        for _ in 0..40 {
            if encounter.is_finished() {
                break;
            }
            encounter
                .auto_turn(&mut FixedRng::new([]))
                .expect("фолбэк всегда легален");
        }
        assert!(encounter.is_finished() || encounter.round() > 1);
    }
}
