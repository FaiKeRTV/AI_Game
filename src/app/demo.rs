//! Демо-кампания с заготовленными ответами: кодекс, журнал, дневник и бой.
//!
//! Контент демо — на языке мира (русский), интерфейс переводится отдельно.

use crate::domain::diary::DiaryKind;
use crate::domain::journal::Attitude;
use crate::domain::patch::{CombatSetup, EnemySpec, PowerSpec, StatePatch};
use crate::domain::{Character, Class, CodexKind, DamageKind, FactSource, GameState, Inventory};

/// Вступительный нарратив: в нём есть имена из кодекса, чтобы маркеры было видно.
pub const INTRO: &str = "Трактирщик Дорн встречает вас у Таверны Ключ. Он говорит, \
что ключ от подвала пропал, и просит помощи. Из леса вышли два гоблина.";

pub fn suggestions() -> Vec<String> {
    vec![
        "Осмотреть таверну".to_owned(),
        "Спросить Дорна о ключе".to_owned(),
        "Идти к лесу".to_owned(),
    ]
}

pub fn demo_state() -> GameState {
    let class = Class::Warrior;
    let hero = Character::new(
        "Кейл из Тарна",
        class,
        class.max_hp_level1(),
        class.base_ac(),
    )
    .expect("демо-герой всегда валиден");
    let mut inventory = Inventory::new(60.0);
    inventory.earn(12);
    inventory
        .equip_starting(class)
        .expect("демо-снаряжение надевается");
    inventory
        .add("Ключ", 1, 0.2)
        .expect("демо-инвентарь валиден");

    let mut state = GameState::new(hero, inventory).with_seed(7);
    let at = state.time();
    let location = "Таверна Ключ".to_owned();

    // Кодекс: записи и псевдонимы, все уже открыты игроку.
    let dorn = {
        let codex = state.codex_mut();
        let dorn = codex
            .add_entry(CodexKind::Npc, "Дорн", "Трактирщик у восточных ворот", "")
            .expect("демо-кодекс валиден");
        codex
            .add_alias("Дорн", "трактирщик Дорн")
            .expect("псевдоним свободен");
        codex
            .add_entry(
                CodexKind::Location,
                "Таверна Ключ",
                "Таверна у восточных ворот Тарна",
                "Двухэтажный дом с дубовой дверью и стойкой из тёмного дерева.",
            )
            .expect("демо-кодекс валиден");
        codex
            .add_entry(
                CodexKind::Item,
                "Ключ",
                "Ключ от подвала таверны",
                "Железный ключ с меткой в виде ключа на головке.",
            )
            .expect("демо-кодекс валиден");
        codex
            .add_entry(
                CodexKind::Faction,
                "Гильдия воров",
                "Теневая гильдия Тарна",
                "",
            )
            .expect("демо-кодекс валиден");
        codex
            .add_entry(CodexKind::Quest, "Найти ключ", "Ключ пропал из таверны", "")
            .expect("демо-кодекс валиден");

        for title in [
            "Дорн",
            "Таверна Ключ",
            "Ключ",
            "Гильдия воров",
            "Найти ключ",
        ] {
            codex.reveal(title, at, Some(&location));
        }
        dorn
    };

    // Факт, известный игроку, привязывается к карточке Дорна.
    let fact = state
        .memory_mut()
        .record(
            "долг дорна",
            "Дорн должен два золотых трактирщику из Соляного порта",
            4,
            FactSource::Игрок,
            at,
        )
        .expect("демо-факт валиден");
    state.codex_mut().attach_fact("Дорн", fact);
    let _ = dorn;

    let journal = state.journal_mut();
    journal
        .accept_quest("Найти ключ", vec![("Обыскать таверну".to_owned(), 3)])
        .expect("демо-квест валиден");
    journal
        .meet_npc("Дорн", "Трактирщик", Attitude::Friendly, Some(&location))
        .expect("демо-NPC валиден");

    state.diary_mut().push(
        at,
        DiaryKind::Сюжет,
        "Начало",
        "Дорн просит найти ключ от подвала.",
        Some(&location),
        false,
    );

    let setup = StatePatch {
        learn_power: vec![PowerSpec {
            name: "Ледяная игла".to_owned(),
            damage_kind: Some(DamageKind::Холод),
            description: "Ледяной снаряд пробивает броню и сковывает движение.".to_owned(),
            mana_cost: 5,
        }],
        start_combat: Some(CombatSetup {
            enemies: vec![
                EnemySpec {
                    name: "Гоблин-разведчик".to_owned(),
                    hp: 7,
                    damage: Some("1d6".to_owned()),
                    ..EnemySpec::default()
                },
                EnemySpec {
                    name: "Гоблин-лучник".to_owned(),
                    hp: 5,
                    damage: Some("1d6+1".to_owned()),
                    ..EnemySpec::default()
                },
            ],
            ..CombatSetup::default()
        }),
        ..StatePatch::default()
    };
    setup.apply(&mut state).expect("демо-бой начинается");

    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_has_codex_journal_diary_and_combat() {
        let state = demo_state();
        assert_eq!(state.character().name(), "Кейл из Тарна");
        assert_eq!(state.inventory().gold(), 12);
        assert_eq!(state.journal().quests().len(), 1);
        assert_eq!(state.journal().npcs().len(), 1);
        assert!(!state.diary().is_empty());
        assert!(state.encounter().is_some(), "демо начинается с боя");

        let revealed = state
            .codex()
            .entries()
            .iter()
            .filter(|entry| entry.revealed())
            .count();
        assert_eq!(revealed, 5);
        assert!(state.codex().entry("Дорн").is_some());
    }

    #[test]
    fn demo_is_deterministic() {
        let first = demo_state();
        let second = demo_state();
        assert_eq!(first, second);
    }

    #[test]
    fn intro_mentions_known_entities() {
        let state = demo_state();
        let spans = state
            .codex()
            .find_spans(INTRO, &crate::rules::codex_match::MatchOptions::default());
        assert!(spans.len() >= 2, "во вступлении есть маркеры");
    }
}
