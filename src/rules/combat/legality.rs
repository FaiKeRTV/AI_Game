//! Проверка легальности намерения без мутации состояния.

use crate::domain::combat::encounter::Encounter;
use crate::domain::combat::intent::{ActionKind, CombatIntent, IntentReject};
use crate::rules::combat::movement;

pub fn check(encounter: &Encounter, intent: &CombatIntent) -> Result<(), IntentReject> {
    if encounter.is_finished() {
        return Err(IntentReject::CombatFinished);
    }

    let current = encounter.current().ok_or(IntentReject::CombatFinished)?;
    if current.id() != intent.actor {
        return Err(IntentReject::NotCurrentActor);
    }
    if encounter.action_used() && intent.action != ActionKind::ЗавершитьХод {
        return Err(IntentReject::AlreadyActed);
    }

    let actor = encounter
        .combatant(intent.actor)
        .ok_or(IntentReject::UnknownActor)?;

    match intent.action {
        ActionKind::Атака => {
            let target_id = intent.target.ok_or(IntentReject::MissingTarget)?;
            let target = encounter
                .combatant(target_id)
                .ok_or(IntentReject::UnknownTarget)?;
            if !target.is_alive() {
                return Err(IntentReject::TargetDead);
            }
            if !actor.side().is_enemy_of(target.side()) {
                return Err(IntentReject::TargetIsAlly);
            }
            if actor.pos().distance(target.pos()) > 1 {
                return Err(IntentReject::OutOfRange);
            }
            if !movement::line_of_sight(encounter.grid(), actor.pos(), target.pos()) {
                return Err(IntentReject::NoLineOfSight);
            }
        }
        ActionKind::Рывок => {
            let destination = intent.destination.ok_or(IntentReject::MissingTarget)?;
            if encounter.combatant_at(destination).is_some() {
                return Err(IntentReject::Occupied);
            }
            let budget = encounter.movement_left().saturating_mul(2);
            let reachable = movement::reachable(encounter.grid(), actor.pos(), budget);
            if !reachable.iter().any(|(pos, _)| *pos == destination) {
                return Err(IntentReject::Unreachable);
            }
        }
        ActionKind::Отход => {
            let destination = intent.destination.ok_or(IntentReject::MissingTarget)?;
            if encounter.combatant_at(destination).is_some() {
                return Err(IntentReject::Occupied);
            }
            if actor.pos().distance(destination) != 1 || !encounter.grid().is_passable(destination)
            {
                return Err(IntentReject::Unreachable);
            }
        }
        ActionKind::Уклонение | ActionKind::ЗавершитьХод => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::combatant::{Combatant, Side};
    use crate::domain::combat::grid::{Grid, Pos};
    use crate::domain::combat::intent::ActionKind;
    use crate::rules::{Dice, FixedRng};
    use uuid::Uuid;

    fn encounter() -> Encounter {
        let grid = Grid::new(16, 3).expect("арена");
        let hero = Combatant::new(
            Uuid::from_u128(1),
            "Кейл",
            Side::Игрок,
            10,
            12,
            3,
            Dice::default(),
            6,
            Pos::new(1, 1),
        );
        let goblin = Combatant::new(
            Uuid::from_u128(2),
            "Гоблин",
            Side::Враг,
            5,
            10,
            1,
            Dice::default(),
            6,
            Pos::new(4, 1),
        );
        let mut rng = FixedRng::new([15, 5]);
        Encounter::new(grid, vec![hero, goblin], &mut rng).expect("бой")
    }

    #[test]
    fn only_current_actor_may_act() {
        let encounter = encounter();
        let other = encounter.combatants()[1].id();
        let reject = CombatIntent::end_turn(other)
            .is_legal(&encounter)
            .expect_err("не его ход");
        assert_eq!(reject, IntentReject::NotCurrentActor);
    }

    #[test]
    fn melee_requires_adjacency() {
        let encounter = encounter();
        let actor = encounter.current().expect("есть ход").id();
        let target = encounter.combatants()[1].id();
        let reject = CombatIntent::attack(actor, target)
            .is_legal(&encounter)
            .expect_err("далеко");
        assert_eq!(reject, IntentReject::OutOfRange);
    }

    #[test]
    fn dash_beyond_budget_is_rejected() {
        let encounter = encounter();
        let actor = encounter.current().expect("есть ход").id();
        let reject = CombatIntent::dash(actor, Pos::new(15, 1))
            .is_legal(&encounter)
            .expect_err("слишком далеко");
        assert_eq!(reject, IntentReject::Unreachable);
    }

    #[test]
    fn end_turn_is_always_legal_for_current_actor() {
        let encounter = encounter();
        let actor = encounter.current().expect("есть ход").id();
        assert_eq!(
            CombatIntent {
                actor,
                action: ActionKind::ЗавершитьХод,
                target: None,
                destination: None,
            }
            .is_legal(&encounter),
            Ok(())
        );
    }
}
