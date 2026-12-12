//! Вывод ситуативных модификаторов из тегов, состояний и сцены.
//!
//! ИИ не называет модификаторы: он лишь выбирает вид действия и цель.
//! Всё остальное считается здесь и объясняется человекочитаемой причиной.

use crate::domain::combat::action::{ActionKind, ActionProposal, Zone};
use crate::domain::combat::check::{CheckSpec, Modifier, ModifierSource};
use crate::domain::combat::encounter::Encounter;
use crate::domain::combat::scene::{Lighting, TerrainKind};
use crate::domain::combat::tags::Condition;

pub fn build_check(encounter: &Encounter, proposal: &ActionProposal) -> CheckSpec {
    let actor = encounter.combatant(proposal.actor);
    let target = proposal.target.and_then(|id| encounter.combatant(id));

    let mut spec = CheckSpec::new(proposal.ability, proposal.kind.base_dc());
    
    // Определяем, требуется ли критический успех
    if proposal.requires_crit {
        spec.requires_crit = true;
    } else {
        // Автоматически определяем "невозможные" действия:
        // 1. Убийство незаметно врага, превосходящего по уровню на 5+
        // 2. Использование силы воскрешения (если есть такая)
        if let Some(target) = target {
            let level_diff = i16::from(target.level()) - i16::from(
                actor.map(|a| a.level()).unwrap_or(1)
            );
            // Убийство незаметно (grapple/shove/improvise) или прицельный удар в голову
            // против гораздо сильнеего врага
            if level_diff >= 5
                && (proposal.kind == ActionKind::Захват
                    || proposal.kind == ActionKind::Толчок
                    || proposal.kind == ActionKind::Импровизация
                    || (proposal.kind == ActionKind::ПрицельныйУдар
                        && proposal.zone == Some(Zone::Голова)))
            {
                spec.requires_crit = true;
            }
        }
        // Воскрешение через силу/предмет - проверяем по имени ресурса
        if proposal.kind == ActionKind::ПрименитьСилу
            || proposal.kind == ActionKind::ИспользоватьПредмет
        {
            if let Some(resource) = &proposal.resource {
                let name = resource.name().to_lowercase();
                if name.contains("воскрес") || name.contains("resurrect") || name.contains("raise dead") {
                    spec.requires_crit = true;
                }
            }
        }
    }

    if let Some(zone) = proposal.zone {
        spec.add(Modifier::new(
            zone.penalty(),
            format!("прицельный удар в {}", zone.label()),
            ModifierSource::ЗонаУдара,
        ));
    }

    if let (Some(actor), Some(target)) = (actor, target) {
        let difference = i16::from(target.level()) - i16::from(actor.level());
        if difference != 0 {
            let value = (-2 * difference).clamp(-12, 6) as i8;
            let reason = if difference > 0 {
                format!("цель на {difference} уровней сильнее")
            } else {
                format!("цель на {} уровней слабее", -difference)
            };
            spec.add(Modifier::new(value, reason, ModifierSource::СложностьЦели));
        }
    }

    if let (Some(target), Some(kind)) = (target, proposal.damage_kind) {
        let bonus = target.vulnerability_bonus(kind);
        if bonus != 0 {
            spec.add(Modifier::new(
                bonus,
                format!("уязвимость к {}", kind.label()),
                ModifierSource::Уязвимость,
            ));
        }

        let malus = target.resistance_malus(kind);
        if malus != 0 {
            spec.add(Modifier::new(
                -malus,
                format!("сопротивление {}", kind.label()),
                ModifierSource::Сопротивление,
            ));
        }

        if target.immune_to(kind) {
            spec.add(Modifier::new(
                -8,
                format!("иммунитет к {}", kind.label()),
                ModifierSource::Иммунитет,
            ));
        }
    }

    if let Some(target) = target {
        for (condition, value) in [
            (Condition::СбитСНог, 3),
            (Condition::Схвачен, 2),
            (Condition::Ослеплён, 4),
        ] {
            if target.has_condition(condition) {
                spec.add(Modifier::new(
                    value,
                    format!("цель {}", condition.label()),
                    ModifierSource::Состояние,
                ));
            }
        }
        if target.has_condition(Condition::Защищается) {
            spec.disadvantage = true;
        }
    }

    if let Some(actor) = actor {
        for (condition, value) in [
            (Condition::Ослеплён, -4),
            (Condition::Отравлен, -2),
            (Condition::Истощён, -2),
            (Condition::Оглушён, -2),
        ] {
            if actor.has_condition(condition) {
                spec.add(Modifier::new(
                    value,
                    format!("действующий {}", condition.label()),
                    ModifierSource::Состояние,
                ));
            }
        }
    }

    let scene = encounter.scene();
    if scene.lighting != Lighting::Светло {
        spec.add(Modifier::new(
            scene.lighting.penalty(),
            format!("освещение: {}", scene.lighting.label()),
            ModifierSource::Окружение,
        ));
    }
    if scene.terrain != TerrainKind::Открыто {
        spec.add(Modifier::new(
            scene.terrain.modifier(),
            format!("местность: {}", scene.terrain.label()),
            ModifierSource::Окружение,
        ));
    }

    if proposal.kind == crate::domain::combat::action::ActionKind::Импровизация {
        spec.add(Modifier::new(
            -2,
            "нестандартное действие",
            ModifierSource::Импровизация,
        ));
    }

    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::action::{ActionKind, ActionProposal, Zone};
    use crate::domain::combat::combatant::{Combatant, Side};
    use crate::domain::combat::resources::AvailableResources;
    use crate::domain::combat::scene::{Range, SceneFacts};
    use crate::domain::combat::tags::{DamageKind, Material, Tag};
    use crate::rules::Dice;
    use uuid::Uuid;

    fn combatant(id: u128, side: Side, level: u8, tags: Vec<Tag>) -> Combatant {
        Combatant::new(
            Uuid::from_u128(id),
            format!("боец {id}"),
            side,
            10,
            [12; 6],
            level,
            Dice::parse("1d6").expect("кости"),
            Range::Вплотную,
        )
        .with_tags(tags)
    }

    fn encounter(scene: SceneFacts, hero: Combatant, enemy: Combatant) -> Encounter {
        Encounter::new(scene, vec![hero, enemy], AvailableResources::new()).expect("бой")
    }

    #[test]
    fn stronger_target_gives_negative_modifier() {
        let hero = combatant(1, Side::Игрок, 1, vec![]);
        let boss = combatant(2, Side::Враг, 6, vec![]);
        let encounter = encounter(SceneFacts::new("Арена"), hero, boss);

        let spec = build_check(
            &encounter,
            &ActionProposal::attack(Uuid::from_u128(1), Uuid::from_u128(2)),
        );

        let penalty = spec
            .modifiers
            .iter()
            .find(|modifier| modifier.source == ModifierSource::СложностьЦели)
            .expect("модификатор силы цели");
        assert_eq!(penalty.value, -10);
        assert!(penalty.reason.contains("сильнее"));
    }

    #[test]
    fn aimed_shot_adds_zone_penalty() {
        let hero = combatant(1, Side::Игрок, 1, vec![]);
        let enemy = combatant(2, Side::Враг, 1, vec![]);
        let encounter = encounter(SceneFacts::new("Арена"), hero, enemy);

        let spec = build_check(
            &encounter,
            &ActionProposal::aimed(Uuid::from_u128(1), Uuid::from_u128(2), Zone::Голова),
        );
        assert_eq!(
            spec.modifiers
                .iter()
                .find(|modifier| modifier.source == ModifierSource::ЗонаУдара)
                .expect("зона")
                .value,
            -6
        );
    }

    #[test]
    fn wooden_golem_is_vulnerable_to_fire() {
        let hero = combatant(1, Side::Игрок, 1, vec![]);
        let golem = combatant(
            2,
            Side::Враг,
            1,
            vec![
                Tag::material(Material::Дерево),
                Tag::vulnerable(DamageKind::Огонь, 5),
            ],
        );
        let encounter = encounter(SceneFacts::new("Арена"), hero, golem);

        let proposal = ActionProposal {
            damage_kind: Some(DamageKind::Огонь),
            ..ActionProposal::attack(Uuid::from_u128(1), Uuid::from_u128(2))
        };
        let spec = build_check(&encounter, &proposal);
        assert!(
            spec.modifiers.iter().any(|modifier| modifier.source
                == ModifierSource::Уязвимость
                && modifier.value == 5)
        );
    }

    #[test]
    fn darkness_and_cramped_space_penalize() {
        let hero = combatant(1, Side::Игрок, 1, vec![]);
        let enemy = combatant(2, Side::Враг, 1, vec![]);
        let scene = SceneFacts::new("Пещера")
            .with_lighting(Lighting::Темнота)
            .with_terrain(TerrainKind::Тесно);
        let encounter = encounter(scene, hero, enemy);

        let spec = build_check(
            &encounter,
            &ActionProposal::attack(Uuid::from_u128(1), Uuid::from_u128(2)),
        );
        let total: i8 = spec.modifiers.iter().map(|modifier| modifier.value).sum();
        assert_eq!(total, -6);
    }

    #[test]
    fn defending_target_gives_disadvantage() {
        let mut hero = combatant(1, Side::Игрок, 1, vec![]);
        hero.add_condition(Condition::Защищается);
        let enemy = combatant(2, Side::Враг, 1, vec![]);
        let encounter = encounter(SceneFacts::new("Арена"), enemy, hero);

        let spec = build_check(
            &encounter,
            &ActionProposal::attack(Uuid::from_u128(2), Uuid::from_u128(1)),
        );
        assert!(spec.disadvantage);
    }

    #[test]
    fn improvisation_is_penalized() {
        let hero = combatant(1, Side::Игрок, 1, vec![]);
        let enemy = combatant(2, Side::Враг, 1, vec![]);
        let encounter = encounter(SceneFacts::new("Арена"), hero, enemy);

        let spec = build_check(
            &encounter,
            &ActionProposal::improvise(Uuid::from_u128(1), None, "опрокинуть жаровню"),
        );
        assert!(
            spec.modifiers
                .iter()
                .any(|modifier| modifier.source == ModifierSource::Импровизация)
        );
        assert_eq!(spec.dc, ActionKind::Импровизация.base_dc());
    }
}
