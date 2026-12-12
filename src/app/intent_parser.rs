//! Парсер намерений игрока: определяет, хочет ли игрок надеть вещь, применить силу и т.д.

use crate::domain::GameState;

/// Распознанное намерение игрока.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerIntent {
    /// Игрок хочет надеть/снять предмет.
    Equip { item_name: String },
    /// Игрок пытается применить неизвестную силу.
    UnknownPower,
    /// Обычное свободное действие (идёт к Мастеру).
    FreeAction,
    /// Действие в бою (идёт в боевой парсер).
    CombatAction,
}

/// Парсит ввод игрока и определяет тип намерения.
pub fn parse_intent(state: &GameState, action: &str, in_combat: bool) -> PlayerIntent {
    let lower = action.to_lowercase();

    // В бою всё идёт через боевой парсер.
    if in_combat {
        return PlayerIntent::CombatAction;
    }

    // Проверка на экипировку.
    if let Some(item_name) = equip_intent(state, &lower) {
        return PlayerIntent::Equip { item_name };
    }

    // Проверка на неизвестную силу.
    if casting_unknown_power(state, &lower) {
        return PlayerIntent::UnknownPower;
    }

    PlayerIntent::FreeAction
}

/// Ищет в тексте хода команду «надеть/одеть» и вещь из сумки.
fn equip_intent(state: &GameState, lower: &str) -> Option<String> {
    let verbs = ["надеть", "одеть", "экипиров", "натянуть", "обуть"];
    if !verbs.iter().any(|verb| lower.contains(verb)) {
        return None;
    }
    state
        .inventory()
        .bag_equipment()
        .iter()
        .find(|item| lower.contains(&item.name().to_lowercase()))
        .map(|item| item.name().to_owned())
}

/// Пытается ли игрок применить силу, которой герой не знает.
fn casting_unknown_power(state: &GameState, lower: &str) -> bool {
    let casts = [
        "примен",
        "произн",
        "сотвор",
        "каст",
        "налож",
        "прочти",
        "читаю",
    ];
    let magical = ["заклин", "чары", "маги", "силу", "силы", "огнен", "огонь", "шар", "бросок", "луч", "стрела", "мороз", "лёд", "лед", "молни", "электр", "кислот", "яд", "свет", "тьма", "тьму", "заклин"];
    if !casts.iter().any(|needle| lower.contains(needle))
        || !magical.iter().any(|needle| lower.contains(needle))
    {
        return false;
    }
    state.powers().find(lower).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Character, Class, GameState, Inventory};

    fn state() -> GameState {
        let hero = Character::with_base("Кейл", Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
            .expect("валидный герой");
        GameState::new(hero, Inventory::new(60.0))
    }

    #[test]
    fn equip_intent_detects_wear_command() {
        let mut state = state();
        // Добавляем предмет в сумку
        state
            .inventory_mut()
            .add_equipment(
                crate::domain::equipment::EquipItem::plain("Меч", crate::domain::equipment::Slot::MainHand)
                    .expect("меч"),
            )
            .expect("добавлен");
        let intent = parse_intent(&state, "надеть меч", false);
        assert_eq!(intent, PlayerIntent::Equip { item_name: "Меч".to_owned() });
    }

    #[test]
    fn equip_intent_ignores_non_equip_text() {
        let state = state();
        let intent = parse_intent(&state, "осмотреться", false);
        assert_eq!(intent, PlayerIntent::FreeAction);
    }

    #[test]
    fn unknown_power_detected() {
        let state = state();
        let intent = parse_intent(&state, "применить огненный шар", false);
        assert_eq!(intent, PlayerIntent::UnknownPower);
    }

    #[test]
    fn known_power_not_flagged() {
        let mut state = state();
        // Учим силу
        state
            .powers_mut()
            .add("Огненный шар", Some(crate::domain::combat::tags::DamageKind::Огонь), "Шар огня", 5)
            .expect("сила добавлена");
        let intent = parse_intent(&state, "применить огненный шар", false);
        assert_eq!(intent, PlayerIntent::FreeAction);
    }

    #[test]
    fn combat_actions_go_to_combat_parser() {
        let mut state = state();
        // Создаём бой
        use crate::domain::patch::{CombatSetup, EnemySpec, StatePatch};
        StatePatch {
            start_combat: Some(CombatSetup {
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    ..EnemySpec::default()
                }],
                ..CombatSetup::default()
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("бой начат");

        let intent = parse_intent(&state, "ударь гоблина", true);
        assert_eq!(intent, PlayerIntent::CombatAction);
    }
}