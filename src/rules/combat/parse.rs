//! Детерминированный разбор свободного действия игрока в бою.
//!
//! Разбор не придумывает ресурсы: предмет или сила берутся только из снимка
//! боя. Если игрок пишет про заклинание, которого у героя нет, действие
//! становится импровизацией, а не «магией из ниоткуда».

use uuid::Uuid;

use crate::domain::character::Ability;
use crate::domain::combat::action::{ActionKind, ActionProposal, ResourceRef, Zone};
use crate::domain::combat::encounter::Encounter;
use crate::domain::combat::tags::DamageKind;
use crate::domain::powers::name_matches;

pub fn parse(text: &str, actor: Uuid, encounter: &Encounter) -> ActionProposal {
    let lower = text.to_lowercase();
    let target = pick_target(&lower, encounter, actor);

    if contains_any(
        &lower,
        &["конец хода", "пропустить", "ждать", "завершить ход"],
    ) {
        return with_goal(ActionProposal::end_turn(actor), text);
    }

    // Удар названным оружием — это атака, а не «использование предмета»:
    // предмет не тратится, а `validate` проверит, что он вообще есть.
    let attack_with_weapon = weapon_word(&lower).is_some() && contains_any(&lower, ATTACK_VERBS);

    if let Some((name, kind)) = find_power(&lower, encounter) {
        return ActionProposal {
            actor,
            kind: ActionKind::ПрименитьСилу,
            target,
            ability: Ability::Intelligence,
            zone: None,
            resource: Some(ResourceRef::Заклинание { name }),
            damage_kind: kind,
            goal: text.to_owned(),
            requires_crit: false,
        };
    }

    if !attack_with_weapon && let Some((name, kind)) = find_item(&lower, encounter) {
        return ActionProposal {
            actor,
            kind: ActionKind::ИспользоватьПредмет,
            target,
            ability: Ability::Dexterity,
            zone: None,
            resource: Some(ResourceRef::Предмет { name }),
            damage_kind: kind,
            goal: text.to_owned(),
            requires_crit: false,
        };
    }

    // Стихия без известной силы или предмета — не «магия из ниоткуда»:
    // ссылка на отсутствующую силу заставит `validate` отклонить действие.
    if let Some((name, kind)) = elemental_word(&lower) {
        return ActionProposal {
            actor,
            kind: ActionKind::ПрименитьСилу,
            target,
            ability: Ability::Intelligence,
            zone: None,
            resource: Some(ResourceRef::Заклинание {
                name: name.to_owned(),
            }),
            damage_kind: Some(kind),
            goal: text.to_owned(),
            requires_crit: false,
        };
    }

    if contains_any(&lower, &["заклин", "чар", "маги", "колду"]) {
        return ActionProposal {
            actor,
            kind: ActionKind::ПрименитьСилу,
            target,
            ability: Ability::Intelligence,
            zone: None,
            resource: Some(ResourceRef::Заклинание {
                name: "заклинание".to_owned(),
            }),
            damage_kind: None,
            goal: text.to_owned(),
            requires_crit: false,
        };
    }

    if contains_any(&lower, &["защит", "блок", "уклон", "прикры", "заслон"])
    {
        return with_goal(ActionProposal::defend(actor), text);
    }
    if contains_any(&lower, &["отступ", "отход", "беж", "отбег", "назад"]) {
        return with_goal(ActionProposal::retreat(actor), text);
    }
    if contains_any(&lower, &["сблиз", "подой", "подбег", "вплотн", "брось"])
    {
        return with_goal(ActionProposal::approach(actor), text);
    }
    if contains_any(&lower, &["переговор", "сдавай", "пощад", "сдаться", "мир"])
    {
        return with_goal(
            ActionProposal {
                kind: ActionKind::Переговоры,
                ability: Ability::Charisma,
                target,
                ..ActionProposal::end_turn(actor)
            },
            text,
        );
    }
    if contains_any(&lower, &["схват", "захват", "хватай", "держ"]) {
        return match target {
            Some(target) => with_goal(ActionProposal::grapple(actor, target), text),
            None => with_goal(ActionProposal::improvise(actor, None, text), text),
        };
    }
    if contains_any(&lower, &["толк", "пни", "опрокин", "сбей"]) {
        return match target {
            Some(target) => with_goal(ActionProposal::shove(actor, target), text),
            None => with_goal(ActionProposal::improvise(actor, None, text), text),
        };
    }

    let Some(target) = target else {
        return with_goal(ActionProposal::improvise(actor, None, text), text);
    };

    let mut proposal = match zone_of(&lower) {
        Some(zone) => ActionProposal::aimed(actor, target, zone),
        None => ActionProposal::attack(actor, target),
    };

    // Оружие, которого нет в инвентаре, — не повод бить им: ссылка на
    // несуществующий предмет заставит `validate` отклонить действие.
    // Если герой владеет таким предметом, ссылаемся на его точное имя.
    if let Some(weapon) = weapon_word(&lower) {
        let name = owned_weapon(weapon, encounter).unwrap_or_else(|| weapon.to_owned());
        proposal.resource = Some(ResourceRef::Предмет { name });
        if proposal.damage_kind.is_none() {
            proposal.damage_kind = kind_from_words(weapon);
        }
    }

    with_goal(proposal, text)
}

/// Глаголы удара: с ними упоминание оружия означает атаку, а не применение.
const ATTACK_VERBS: &[&str] = &[
    "удар",
    "бить",
    "бью",
    "бей",
    "реж",
    "руб",
    "кол",
    "атак",
    "стрел",
    "ткн",
    "пронз",
    "замах",
    "напад",
    "порез",
];

/// Канонические названия оружия, упоминание которого требует предмета.
const WEAPONS: &[(&str, &str)] = &[
    ("меч", "меч"),
    ("топор", "топор"),
    ("кинжал", "кинжал"),
    ("нож", "нож"),
    ("тесак", "тесак"),
    ("клинок", "клинок"),
    ("шпаг", "шпага"),
    ("глеф", "глефа"),
    ("алебард", "алебарда"),
    ("копь", "копьё"),
    ("лук", "лук"),
    ("стрел", "стрелы"),
    ("дубин", "дубина"),
    ("молот", "молот"),
    ("секир", "секира"),
    ("рапир", "рапира"),
    ("сабл", "сабля"),
    ("палаш", "палаш"),
    ("серп", "серп"),
    ("палиц", "палица"),
    ("булав", "булава"),
    ("кувалд", "кувалда"),
    ("пращ", "праща"),
    ("арбалет", "арбалет"),
    ("дротик", "дротик"),
    ("гарпун", "гарпун"),
    ("рогат", "рогатина"),
    ("кистен", "кистень"),
    ("факел", "факел"),
    ("масл", "масло"),
];

fn weapon_word(lower: &str) -> Option<&'static str> {
    WEAPONS
        .iter()
        .find(|(needle, _)| lower.contains(needle))
        .map(|(_, canonical)| *canonical)
}

/// Точное имя предмета из инвентаря, если герой владеет таким оружием.
fn owned_weapon(weapon: &str, encounter: &Encounter) -> Option<String> {
    encounter
        .resources()
        .items
        .iter()
        .filter(|item| item.qty > 0)
        .find(|item| item.name.to_lowercase().contains(weapon))
        .map(|item| item.name.clone())
}

fn with_goal(mut proposal: ActionProposal, text: &str) -> ActionProposal {
    if proposal.goal.is_empty() {
        proposal.goal = text.to_owned();
    }
    proposal
}

fn zone_of(lower: &str) -> Option<Zone> {
    if lower.contains("голов") {
        Some(Zone::Голова)
    } else if lower.contains("колен") || lower.contains("ног") {
        Some(Zone::Нога)
    } else if lower.contains("рук") {
        Some(Zone::Рука)
    } else if lower.contains("корпус") || lower.contains("живот") {
        Some(Zone::Корпус)
    } else {
        None
    }
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

fn pick_target(lower: &str, encounter: &Encounter, actor: Uuid) -> Option<Uuid> {
    let Some(actor_ref) = encounter.combatant(actor) else {
        return None;
    };

    let mut candidates: Vec<_> = encounter
        .combatants()
        .iter()
        .filter(|candidate| candidate.is_alive() && candidate.side() != actor_ref.side())
        .collect();

    let named = candidates
        .iter()
        .find(|candidate| name_mentioned(lower, candidate.name()))
        .map(|candidate| candidate.id());
    if named.is_some() {
        return named;
    }

    candidates.sort_by_key(|candidate| candidate.range());
    candidates.first().map(|candidate| candidate.id())
}

fn name_mentioned(lower: &str, name: &str) -> bool {
    name.to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| token.chars().count() >= 4)
        .any(|token| lower.contains(token))
}

fn find_item(lower: &str, encounter: &Encounter) -> Option<(String, Option<DamageKind>)> {
    encounter
        .resources()
        .items
        .iter()
        .filter(|item| item.qty > 0)
        .find(|item| name_matches(&item.name, lower))
        .map(|item| {
            (
                item.name.clone(),
                item.damage_kind
                    .or_else(|| kind_from_words(&item.name.to_lowercase())),
            )
        })
}

fn find_power(lower: &str, encounter: &Encounter) -> Option<(String, Option<DamageKind>)> {
    encounter
        .resources()
        .powers
        .iter()
        .find(|power| name_matches(&power.name, lower))
        .map(|power| (power.name.clone(), power.damage_kind))
}

fn elemental_word(lower: &str) -> Option<(&'static str, DamageKind)> {
    const WORDS: &[(&str, &str, DamageKind)] = &[
        ("огн", "огонь", DamageKind::Огонь),
        ("пламя", "огонь", DamageKind::Огонь),
        ("пламени", "огонь", DamageKind::Огонь),
        ("холод", "холод", DamageKind::Холод),
        ("мороз", "холод", DamageKind::Холод),
        ("лёд", "холод", DamageKind::Холод),
        ("лед", "холод", DamageKind::Холод),
        ("молни", "молния", DamageKind::Электричество),
        ("электр", "электричество", DamageKind::Электричество),
        ("кислот", "кислота", DamageKind::Яд),
        ("яд", "яд", DamageKind::Яд),
        ("сияни", "свет", DamageKind::Свет),
    ];
    WORDS
        .iter()
        .find(|(needle, _, _)| lower.contains(needle))
        .map(|(_, name, kind)| (*name, *kind))
}

fn kind_from_words(text: &str) -> Option<DamageKind> {
    if contains_any(text, &["огн", "факел", "пламя", "масл"]) {
        Some(DamageKind::Огонь)
    } else if contains_any(text, &["яд", "отрав"]) {
        Some(DamageKind::Яд)
    } else if contains_any(text, &["холод", "лёд", "лед"]) {
        Some(DamageKind::Холод)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::combatant::{Combatant, Side};
    use crate::domain::combat::resources::{AvailableResources, ResourceItem};
    use crate::domain::combat::scene::{Range, SceneFacts};
    use crate::rules::Dice;

    fn combatant(id: u128, name: &str, side: Side, range: Range) -> Combatant {
        Combatant::new(
            Uuid::from_u128(id),
            name,
            side,
            10,
            [12; 6],
            1,
            Dice::parse("1d6").expect("кости"),
            range,
        )
    }

    fn encounter(items: Vec<ResourceItem>) -> Encounter {
        let mut resources = AvailableResources::new();
        resources.items = items;
        Encounter::new(
            SceneFacts::new("Арена"),
            vec![
                combatant(1, "Кейл", Side::Игрок, Range::Вплотную),
                combatant(2, "Гоблин-разведчик", Side::Враг, Range::Вплотную),
            ],
            resources,
        )
        .expect("бой")
    }

    fn actor() -> Uuid {
        Uuid::from_u128(1)
    }

    #[test]
    fn aimed_strike_targets_zone() {
        let encounter = encounter(Vec::new());
        let proposal = parse("срубить голову гоблину", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::ПрицельныйУдар);
        assert_eq!(proposal.zone, Some(Zone::Голова));
        assert_eq!(proposal.target, Some(Uuid::from_u128(2)));
        assert!(proposal.resource.is_none());
    }

    #[test]
    fn knee_strike_uses_leg_zone() {
        let encounter = encounter(Vec::new());
        let proposal = parse("ударить в колено", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::ПрицельныйУдар);
        assert_eq!(proposal.zone, Some(Zone::Нога));
    }

    #[test]
    fn movement_and_defense_need_no_target() {
        let encounter = encounter(Vec::new());
        assert_eq!(
            parse("отступить", actor(), &encounter).kind,
            ActionKind::Отступить
        );
        assert_eq!(
            parse("прикрыться", actor(), &encounter).kind,
            ActionKind::Защита
        );
        assert_eq!(
            parse("сблизиться", actor(), &encounter).kind,
            ActionKind::Сблизиться
        );
    }

    #[test]
    fn known_item_becomes_resource_with_kind() {
        let encounter = encounter(vec![ResourceItem::new("Факел", 1)]);
        let proposal = parse("бросить факел в гоблина", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::ИспользоватьПредмет);
        assert_eq!(proposal.damage_kind, Some(DamageKind::Огонь));
        assert!(matches!(
            proposal.resource,
            Some(ResourceRef::Предмет { .. })
        ));
    }

    #[test]
    fn missing_weapon_is_flagged_as_resource() {
        let encounter = encounter(Vec::new());
        let proposal = parse("ударить гоблина мечом", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::Атака);
        assert_eq!(
            proposal.resource,
            Some(ResourceRef::Предмет {
                name: "меч".to_owned()
            })
        );
    }

    #[test]
    fn knife_without_item_is_flagged_as_resource() {
        let encounter = encounter(Vec::new());
        let proposal = parse("ударить ножом", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::Атака);
        assert_eq!(
            proposal.resource,
            Some(ResourceRef::Предмет {
                name: "нож".to_owned()
            }),
            "нож из ниоткуда не появляется"
        );
    }

    #[test]
    fn owned_weapon_is_an_attack_not_item_use() {
        let encounter = encounter(vec![ResourceItem::new("Ржавый меч", 1)]);
        let proposal = parse("ударить мечом гоблина", actor(), &encounter);
        assert_eq!(
            proposal.kind,
            ActionKind::Атака,
            "оружие не тратится как предмет"
        );
        assert_eq!(
            proposal.resource,
            Some(ResourceRef::Предмет {
                name: "Ржавый меч".to_owned()
            })
        );
    }

    #[test]
    fn bare_hands_need_no_resource() {
        let encounter = encounter(Vec::new());
        let proposal = parse("ударить кулаком", actor(), &encounter);
        assert!(proposal.resource.is_none());
    }

    #[test]
    fn unknown_spell_is_rejected_as_missing_power() {
        let encounter = encounter(Vec::new());
        let proposal = parse("заклинание огненный шар", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::ПрименитьСилу);
        assert!(matches!(
            proposal.resource,
            Some(ResourceRef::Заклинание { .. })
        ));
    }

    #[test]
    fn learned_power_is_found_in_any_case() {
        let mut resources = AvailableResources::new();
        resources
            .powers
            .push(crate::domain::combat::resources::ResourcePower::new(
                "Ледяная игла",
                None,
                Some(DamageKind::Холод),
            ));
        let encounter = Encounter::new(
            SceneFacts::new("Арена"),
            vec![
                combatant(1, "Кейл", Side::Игрок, Range::Вплотную),
                combatant(2, "Гоблин-разведчик", Side::Враг, Range::Вплотную),
            ],
            resources,
        )
        .expect("бой");

        let proposal = parse("применить ледяную иглу", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::ПрименитьСилу);
        assert_eq!(proposal.damage_kind, Some(DamageKind::Холод));
        assert_eq!(
            proposal.resource,
            Some(ResourceRef::Заклинание {
                name: "Ледяная игла".to_owned()
            })
        );
    }

    #[test]
    fn fire_without_source_is_rejected() {
        let encounter = encounter(Vec::new());
        let proposal = parse("ударить огнём", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::ПрименитьСилу);
        assert_eq!(proposal.damage_kind, Some(DamageKind::Огонь));
        assert_eq!(
            proposal.resource,
            Some(ResourceRef::Заклинание {
                name: "огонь".to_owned()
            })
        );
    }

    #[test]
    fn target_is_picked_by_name() {
        let encounter = encounter(Vec::new());
        let proposal = parse("пни разведчика", actor(), &encounter);
        assert_eq!(proposal.kind, ActionKind::Толчок);
        assert_eq!(proposal.target, Some(Uuid::from_u128(2)));
    }
}
