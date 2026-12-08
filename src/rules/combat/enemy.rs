//! Тактика врагов без сетки: сблизиться, ударить, отступить при ранении.

use uuid::Uuid;

use crate::domain::combat::action::ActionProposal;
use crate::domain::combat::encounter::Encounter;

pub fn decide(encounter: &Encounter, actor: Uuid) -> ActionProposal {
    let Some(actor_ref) = encounter.combatant(actor) else {
        return ActionProposal::end_turn(actor);
    };
    if !actor_ref.is_alive() {
        return ActionProposal::end_turn(actor);
    }

    let Some(target) = encounter
        .combatants()
        .iter()
        .filter(|candidate| candidate.is_alive() && candidate.side() != actor_ref.side())
        .min_by_key(|candidate| candidate.range())
    else {
        return ActionProposal::end_turn(actor);
    };

    if actor_ref.is_wounded() && actor_ref.morale() <= -1 {
        return ActionProposal::retreat(actor);
    }

    // Дистанция хранится у каждого бойца относительно игрока: берём большую.
    let distance = actor_ref.range().max(target.range());
    if !distance.in_melee() {
        return ActionProposal::approach(actor);
    }

    ActionProposal::attack(actor, target.id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::combatant::{Combatant, Side};
    use crate::domain::combat::resources::AvailableResources;
    use crate::domain::combat::scene::{Range, SceneFacts};
    use crate::rules::Dice;
    use uuid::Uuid;

    fn combatant(id: u128, side: Side, range: Range) -> Combatant {
        Combatant::new(
            Uuid::from_u128(id),
            format!("боец {id}"),
            side,
            10,
            [12; 6],
            1,
            Dice::parse("1d6").expect("кости"),
            range,
        )
    }

    fn encounter(enemy_range: Range) -> Encounter {
        Encounter::new(
            SceneFacts::new("Арена"),
            vec![
                combatant(1, Side::Игрок, Range::Вплотную),
                combatant(2, Side::Враг, enemy_range),
            ],
            AvailableResources::new(),
        )
        .expect("бой")
    }

    #[test]
    fn distant_enemy_approaches() {
        let encounter = encounter(Range::Далеко);
        let proposal = decide(&encounter, Uuid::from_u128(2));
        assert_eq!(
            proposal.kind,
            crate::domain::combat::action::ActionKind::Сблизиться
        );
    }

    #[test]
    fn adjacent_enemy_attacks() {
        let encounter = encounter(Range::Вплотную);
        let proposal = decide(&encounter, Uuid::from_u128(2));
        assert_eq!(
            proposal.kind,
            crate::domain::combat::action::ActionKind::Атака
        );
        assert_eq!(proposal.target, Some(Uuid::from_u128(1)));
    }

    #[test]
    fn wounded_low_morale_enemy_retreats() {
        let mut encounter = encounter(Range::Вплотную);
        if let Some(enemy) = encounter.combatant_mut(Uuid::from_u128(2)) {
            enemy.take_damage(8);
            // Мораль задаётся при создании; для теста берём бойца с -1.
        }
        let mut battle = Encounter::new(
            SceneFacts::new("Арена"),
            vec![combatant(1, Side::Игрок, Range::Вплотную), {
                let mut enemy = combatant(2, Side::Враг, Range::Вплотную);
                enemy = enemy.with_morale(-1);
                enemy.take_damage(8);
                enemy
            }],
            AvailableResources::new(),
        )
        .expect("бой");
        let proposal = decide(&battle, Uuid::from_u128(2));
        assert_eq!(
            proposal.kind,
            crate::domain::combat::action::ActionKind::Отступить
        );
        let _ = &mut encounter;
        let _ = &mut battle;
    }

    #[test]
    fn enemy_never_panics_without_targets() {
        let encounter = encounter(Range::Вплотную);
        let proposal = decide(&encounter, Uuid::from_u128(99));
        assert_eq!(
            proposal.kind,
            crate::domain::combat::action::ActionKind::ЗавершитьХод
        );
    }
}
