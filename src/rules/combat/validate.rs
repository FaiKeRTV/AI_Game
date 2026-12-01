//! Легальность намерения и проверка ресурсов.
//!
//! Главное правило: нельзя сослаться на предмет, силу или объект сцены,
//! которого нет в состоянии. Именно здесь отсекаются «взявшиеся из ниоткуда»
//! вещи и заклинания.

use crate::domain::combat::action::{ActionKind, ActionProposal, IntentReject, ResourceRef};
use crate::domain::combat::combatant::Combatant;
use crate::domain::combat::encounter::Encounter;
use crate::domain::combat::tags::Condition;

pub fn check(encounter: &Encounter, proposal: &ActionProposal) -> Result<(), IntentReject> {
    if encounter.is_finished() {
        return Err(IntentReject::БойЗавершён);
    }

    let actor = encounter
        .combatant(proposal.actor)
        .ok_or(IntentReject::НеизвестныйУчастник)?;
    if !actor.is_alive() {
        return Err(IntentReject::УчастникМёртв);
    }
    if encounter.current().map(Combatant::id) != Some(proposal.actor) {
        return Err(IntentReject::НеТотХод);
    }
    if encounter.action_used() && proposal.kind != ActionKind::ЗавершитьХод {
        return Err(IntentReject::УжеДействовал);
    }

    if proposal.kind == ActionKind::ЗавершитьХод {
        return Ok(());
    }

    if proposal.kind == ActionKind::ПрицельныйУдар && proposal.zone.is_none() {
        return Err(IntentReject::НеУказанаЗона);
    }

    if proposal.kind.requires_target() {
        let target_id = proposal.target.ok_or(IntentReject::НеУказанаЦель)?;
        let target = encounter
            .combatant(target_id)
            .ok_or(IntentReject::НеизвестнаяЦель)?;
        if !target.is_alive() {
            return Err(IntentReject::ЦельМертва);
        }
        if target.side() == actor.side() {
            return Err(IntentReject::ЦельСвой);
        }
        let distance = actor.range().max(target.range());
        if proposal.kind.is_offensive() && !distance.in_melee() {
            return Err(IntentReject::ВнеДистанции);
        }
    }

    check_resource(encounter, proposal)?;

    if actor.has_condition(Condition::Схвачен) && proposal.kind == ActionKind::Отступить {
        return Err(IntentReject::НевозможноСостояние {
            why: "схвачен и не может отступить".to_owned(),
        });
    }

    Ok(())
}

fn check_resource(encounter: &Encounter, proposal: &ActionProposal) -> Result<(), IntentReject> {
    match &proposal.resource {
        Some(ResourceRef::Предмет { name }) => {
            let item = encounter
                .resources()
                .find_item(name)
                .ok_or_else(|| IntentReject::НетРесурса { what: name.clone() })?;
            if item.qty == 0 {
                return Err(IntentReject::РесурсИсчерпан { what: name.clone() });
            }
        }
        Some(ResourceRef::Заклинание { name }) => {
            if encounter.resources().find_power(name).is_none() {
                return Err(IntentReject::НетРесурса { what: name.clone() });
            }
        }
        Some(ResourceRef::ОбъектСцены { name }) => {
            if !encounter.scene().has_object(name) {
                return Err(IntentReject::НетРесурса { what: name.clone() });
            }
        }
        None => {
            if matches!(
                proposal.kind,
                ActionKind::ИспользоватьПредмет | ActionKind::ПрименитьСилу
            ) {
                return Err(IntentReject::НетРесурса {
                    what: "не указан предмет или сила".to_owned(),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::action::ActionProposal;
    use crate::domain::combat::combatant::{Combatant, Side};
    use crate::domain::combat::resources::{AvailableResources, ResourceItem, ResourcePower};
    use crate::domain::combat::scene::{Range, SceneFacts, SceneObject};
    use crate::domain::combat::tags::Condition;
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

    fn encounter() -> Encounter {
        let mut scene = SceneFacts::new("Арена");
        scene.add_object(SceneObject::new("barrel", "Бочка"));
        let mut resources = AvailableResources::new();
        resources.items.push(ResourceItem::new("Зелье", 1));
        resources.powers.push(ResourcePower::new("Огненный шар", None, None));
        Encounter::new(
            scene,
            vec![
                combatant(1, Side::Игрок, Range::Вплотную),
                combatant(2, Side::Враг, Range::Вплотную),
            ],
            resources,
        )
        .expect("бой")
    }

    fn hero() -> Uuid {
        Uuid::from_u128(1)
    }

    fn enemy() -> Uuid {
        Uuid::from_u128(2)
    }

    #[test]
    fn attack_is_legal_on_turn() {
        let encounter = encounter();
        assert!(check(&encounter, &ActionProposal::attack(hero(), enemy())).is_ok());
    }

    #[test]
    fn out_of_range_attack_is_rejected() {
        let encounter = Encounter::new(
            SceneFacts::new("Арена"),
            vec![
                combatant(1, Side::Игрок, Range::Вплотную),
                combatant(2, Side::Враг, Range::Далеко),
            ],
            AvailableResources::new(),
        )
        .expect("бой");
        assert_eq!(
            check(&encounter, &ActionProposal::attack(hero(), enemy())),
            Err(IntentReject::ВнеДистанции)
        );
    }

    #[test]
    fn missing_item_is_rejected() {
        let encounter = encounter();
        assert_eq!(
            check(
                &encounter,
                &ActionProposal::use_item(hero(), "Меч героя", Some(enemy()))
            ),
            Err(IntentReject::НетРесурса {
                what: "Меч героя".to_owned()
            })
        );
    }

    #[test]
    fn attack_with_missing_weapon_is_rejected() {
        let encounter = encounter();
        let proposal = ActionProposal {
            resource: Some(ResourceRef::Предмет {
                name: "меч".to_owned(),
            }),
            ..ActionProposal::attack(hero(), enemy())
        };
        assert_eq!(
            check(&encounter, &proposal),
            Err(IntentReject::НетРесурса {
                what: "меч".to_owned()
            })
        );
    }

    #[test]
    fn existing_item_and_power_are_allowed() {
        let encounter = encounter();
        assert!(
            check(
                &encounter,
                &ActionProposal::use_item(hero(), "Зелье", None)
            )
            .is_ok()
        );
        assert!(
            check(
                &encounter,
                &ActionProposal::cast(hero(), "Огненный шар", Some(enemy()), None)
            )
            .is_ok()
        );
    }

    #[test]
    fn unknown_spell_is_rejected() {
        let encounter = encounter();
        assert_eq!(
            check(
                &encounter,
                &ActionProposal::cast(hero(), "Метеор", Some(enemy()), None)
            ),
            Err(IntentReject::НетРесурса {
                what: "Метеор".to_owned()
            })
        );
    }

    #[test]
    fn scene_object_must_exist() {
        let encounter = encounter();
        let mut proposal = ActionProposal::improvise(hero(), None, "опрокинуть бочку");
        proposal.resource = Some(ResourceRef::ОбъектСцены {
            name: "Бочка".to_owned(),
        });
        assert!(check(&encounter, &proposal).is_ok());

        proposal.resource = Some(ResourceRef::ОбъектСцены {
            name: "Жаровня".to_owned(),
        });
        assert!(matches!(
            check(&encounter, &proposal),
            Err(IntentReject::НетРесурса { .. })
        ));
    }

    #[test]
    fn wrong_turn_and_spent_action_are_rejected() {
        let mut encounter = encounter();
        let enemy_proposal = ActionProposal::end_turn(enemy());
        assert_eq!(
            check(&encounter, &enemy_proposal),
            Err(IntentReject::НеТотХод)
        );

        encounter
            .execute(ActionProposal::defend(hero()), &mut crate::rules::FixedRng::new([15]))
            .expect("защита");
        assert_eq!(
            check(&encounter, &ActionProposal::attack(hero(), enemy())),
            Err(IntentReject::УжеДействовал)
        );
    }

    #[test]
    fn grappled_actor_cannot_retreat() {
        let mut encounter = encounter();
        if let Some(hero_combatant) = encounter.combatant_mut(hero()) {
            hero_combatant.add_condition(Condition::Схвачен);
        }
        assert!(matches!(
            check(&encounter, &ActionProposal::retreat(hero())),
            Err(IntentReject::НевозможноСостояние { .. })
        ));
    }

    #[test]
    fn aimed_shot_requires_zone() {
        let encounter = encounter();
        let proposal = ActionProposal {
            kind: ActionKind::ПрицельныйУдар,
            zone: None,
            ..ActionProposal::attack(hero(), enemy())
        };
        assert_eq!(
            check(&encounter, &proposal),
            Err(IntentReject::НеУказанаЗона)
        );
    }
}
