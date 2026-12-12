//! Бросок и градация: d20 + характеристика + модификаторы против DC.

use crate::domain::combat::action::{ActionKind, ActionProposal, Zone};
use crate::domain::combat::check::{ActionResult, CheckSpec, Grade};
use crate::domain::combat::combatant::Combatant;
use crate::domain::combat::tags::Condition;
use crate::rules::Rng;

pub fn resolve(
    actor: &Combatant,
    target: Option<&Combatant>,
    proposal: &ActionProposal,
    spec: &CheckSpec,
    rng: &mut impl Rng,
) -> ActionResult {
    let roll = match (spec.advantage, spec.disadvantage) {
        (true, false) => rng.roll_d20().max(rng.roll_d20()),
        (false, true) => rng.roll_d20().min(rng.roll_d20()),
        _ => rng.roll_d20(),
    };

    let ability_mod = actor.ability_mod(spec.ability);
    let total_mod = spec.total_modifier();
    let total = i16::from(roll) + i16::from(ability_mod) + i16::from(total_mod);
    let grade = grade_for(roll, total, spec.dc, spec.requires_crit);

    let mut conditions_applied = Vec::new();
    let damage = if grade.is_success() && proposal.kind.is_offensive() {
        damage_for(actor, target, proposal, grade, rng)
    } else {
        0
    };

    if grade.is_success() {
        match proposal.kind {
            ActionKind::Захват => conditions_applied.push(Condition::Схвачен),
            ActionKind::Толчок => conditions_applied.push(Condition::СбитСНог),
            ActionKind::ПрицельныйУдар => match proposal.zone {
                Some(Zone::Голова) if grade.is_crit() => {
                    conditions_applied.push(Condition::Оглушён)
                }
                Some(Zone::Нога) => conditions_applied.push(Condition::СбитСНог),
                _ => {}
            },
            _ => {}
        }
    }

    let resource_spent = matches!(
        proposal.kind,
        ActionKind::ИспользоватьПредмет | ActionKind::ПрименитьСилу
    ) && proposal.resource.is_some();

    ActionResult {
        roll,
        ability_mod,
        total_mod,
        total,
        dc: spec.dc,
        grade,
        damage,
        conditions_applied,
        range_change: None,
        resource_spent,
    }
}

fn grade_for(roll: u8, total: i16, dc: u8, requires_crit: bool) -> Grade {
    if roll == 20 {
        return Grade::КритУспех;
    }
    if roll == 1 {
        return Grade::КритПровал;
    }

    let difference = total - i16::from(dc);
    let base_grade = if difference >= 10 {
        Grade::КритУспех
    } else if difference >= 0 {
        Grade::Успех
    } else if difference >= -4 {
        Grade::ЧастичныйУспех
    } else if difference >= -9 {
        Grade::Провал
    } else {
        Grade::КритПровал
    };

    // Если требуется критический успех, обычный успех и частичный успех считаются провалом
    if requires_crit && !base_grade.is_crit() {
        if base_grade.is_success() {
            return Grade::Провал;
        }
    }
    base_grade
}

fn damage_for(
    actor: &Combatant,
    target: Option<&Combatant>,
    proposal: &ActionProposal,
    grade: Grade,
    rng: &mut impl Rng,
) -> u16 {
    let Some(target) = target else {
        return 0;
    };

    if let Some(kind) = proposal.damage_kind
        && target.immune_to(kind)
    {
        return 0;
    }

    let dice = actor.damage();
    let bonus = i16::from(actor.ability_mod(proposal.ability));

    let mut value = match grade {
        Grade::КритУспех => dice.roll(rng) as i16 + dice.roll(rng) as i16 + bonus,
        Grade::ЧастичныйУспех => (dice.roll(rng) as i16 + bonus) / 2,
        _ => dice.roll(rng) as i16 + bonus,
    };

    if let Some(kind) = proposal.damage_kind {
        value += i16::from(target.vulnerability_bonus(kind));
    }

    value.max(0) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::action::ActionKind;
    use crate::domain::combat::check::{CheckSpec, Modifier, ModifierSource};
    use crate::domain::combat::combatant::Side;
    use crate::domain::combat::scene::Range;
    use crate::domain::combat::tags::{DamageKind, Tag};
    use crate::rules::{Dice, FixedRng};
    use uuid::Uuid;

    fn combatant(id: u128, side: Side) -> Combatant {
        // Значения характеристик равны их модификаторам (база 0 = без бонуса).
        Combatant::new(
            Uuid::from_u128(id),
            format!("боец {id}"),
            side,
            20,
            [3, 1, 2, 0, 5, 0],
            1,
            Dice::parse("1d8").expect("кости"),
            Range::Вплотную,
        )
    }

    fn spec() -> CheckSpec {
        CheckSpec::new(crate::domain::character::Ability::Strength, 12)
    }

    #[test]
    fn natural_twenty_is_crit_success() {
        let hero = combatant(1, Side::Игрок);
        let enemy = combatant(2, Side::Враг);
        let mut rng = FixedRng::new([20, 5, 5]);
        let result = resolve(
            &hero,
            Some(&enemy),
            &ActionProposal::attack(hero.id(), enemy.id()),
            &spec(),
            &mut rng,
        );
        assert_eq!(result.grade, Grade::КритУспех);
        assert!(result.damage > 0);
    }

    #[test]
    fn natural_one_is_crit_failure() {
        let hero = combatant(1, Side::Игрок);
        let enemy = combatant(2, Side::Враг);
        let mut rng = FixedRng::new([1]);
        let result = resolve(
            &hero,
            Some(&enemy),
            &ActionProposal::attack(hero.id(), enemy.id()),
            &spec(),
            &mut rng,
        );
        assert_eq!(result.grade, Grade::КритПровал);
        assert_eq!(result.damage, 0);
    }

    #[test]
    fn grade_thresholds_are_monotonic() {
        assert_eq!(grade_for(10, 22, 12, false), Grade::КритУспех);
        assert_eq!(grade_for(10, 12, 12, false), Grade::Успех);
        assert_eq!(grade_for(10, 9, 12, false), Grade::ЧастичныйУспех);
        assert_eq!(grade_for(10, 5, 12, false), Grade::Провал);
        assert_eq!(grade_for(10, 1, 12, false), Grade::КритПровал);
    }

    #[test]
    fn immunity_blocks_damage() {
        let hero = combatant(1, Side::Игрок);
        let elemental = combatant(2, Side::Враг).with_tags([Tag::immune(DamageKind::Огонь)]);
        let proposal = ActionProposal {
            damage_kind: Some(DamageKind::Огонь),
            ..ActionProposal::attack(hero.id(), elemental.id())
        };
        let mut rng = FixedRng::new([20, 5, 5]);
        let result = resolve(&hero, Some(&elemental), &proposal, &spec(), &mut rng);
        assert_eq!(result.damage, 0);
    }

    #[test]
    fn vulnerability_adds_damage() {
        let hero = combatant(1, Side::Игрок);
        let golem = combatant(2, Side::Враг).with_tags([Tag::vulnerable(DamageKind::Огонь, 5)]);
        let proposal = ActionProposal {
            damage_kind: Some(DamageKind::Огонь),
            ..ActionProposal::attack(hero.id(), golem.id())
        };
        let mut rng = FixedRng::new([20, 1, 1]);
        let result = resolve(&hero, Some(&golem), &proposal, &spec(), &mut rng);
        // 1 + 1 кости + 3 СИЛ + 5 уязвимость.
        assert_eq!(result.damage, 10);
    }

    #[test]
    fn grapple_applies_condition() {
        let hero = combatant(1, Side::Игрок);
        let enemy = combatant(2, Side::Враг);
        let mut rng = FixedRng::new([15]);
        let result = resolve(
            &hero,
            Some(&enemy),
            &ActionProposal::grapple(hero.id(), enemy.id()),
            &spec(),
            &mut rng,
        );
        assert!(result.grade.is_success());
        assert_eq!(result.conditions_applied, vec![Condition::Схвачен]);
    }

    #[test]
    fn modifiers_change_the_total() {
        let hero = combatant(1, Side::Игрок);
        let enemy = combatant(2, Side::Враг);
        let mut with_penalty = spec();
        with_penalty.add(Modifier::new(-6, "сильнее", ModifierSource::СложностьЦели));

        let mut rng = FixedRng::new([12]);
        let result = resolve(
            &hero,
            Some(&enemy),
            &ActionProposal::attack(hero.id(), enemy.id()),
            &with_penalty,
            &mut rng,
        );
        // 12 + 3 СИЛ − 6 = 9 против 12 — частичный успех.
        assert_eq!(result.total, 9);
        assert_eq!(result.grade, Grade::ЧастичныйУспех);
    }

    #[test]
    fn defensive_actions_do_not_deal_damage() {
        let hero = combatant(1, Side::Игрок);
        let mut rng = FixedRng::new([15]);
        let result = resolve(
            &hero,
            None,
            &ActionProposal {
                kind: ActionKind::Защита,
                ..ActionProposal::defend(hero.id())
            },
            &spec(),
            &mut rng,
        );
        assert_eq!(result.damage, 0);
        assert!(result.grade.is_success());
    }
}
