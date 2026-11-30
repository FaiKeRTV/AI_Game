//! Перевод доменных значений и событий в текст интерфейса.
//!
//! Панели не содержат литералов: любая подпись приходит из `i18n`, а здесь
//! лежат чистые функции, которые собирают строки из ключей и данных движка.

use uuid::Uuid;

use crate::domain::character::Ability;
use crate::domain::codex::CodexKind;
use crate::domain::combat::encounter::Outcome;
use crate::domain::events::{CombatEvent, SystemEvent};
use crate::domain::journal::{Attitude, QuestStatus};
use crate::domain::time::TimeOfDay;
use crate::i18n::{self, Key, Lang};

pub fn time_of_day(lang: Lang, value: TimeOfDay) -> &'static str {
    let key = match value {
        TimeOfDay::ГлубокаяНочь => Key::TimeNight,
        TimeOfDay::Рассвет => Key::TimeDawn,
        TimeOfDay::Утро => Key::TimeMorning,
        TimeOfDay::Полдень => Key::TimeNoon,
        TimeOfDay::День => Key::TimeDay,
        TimeOfDay::Закат => Key::TimeSunset,
        TimeOfDay::Вечер => Key::TimeEvening,
    };
    i18n::t(lang, key)
}

pub fn quest_status(lang: Lang, value: QuestStatus) -> &'static str {
    let key = match value {
        QuestStatus::Активен => Key::QuestActive,
        QuestStatus::Завершён => Key::QuestDone,
        QuestStatus::Провален => Key::QuestFailed,
        QuestStatus::Заброшен => Key::QuestAbandoned,
    };
    i18n::t(lang, key)
}

pub fn attitude(lang: Lang, value: Attitude) -> &'static str {
    let key = match value {
        Attitude::Friendly => Key::AttitudeFriendly,
        Attitude::Neutral => Key::AttitudeNeutral,
        Attitude::Hostile => Key::AttitudeHostile,
    };
    i18n::t(lang, key)
}

pub fn ability(lang: Lang, value: Ability) -> &'static str {
    let key = match value {
        Ability::Strength => Key::AbilityStrength,
        Ability::Dexterity => Key::AbilityDexterity,
        Ability::Constitution => Key::AbilityConstitution,
        Ability::Intelligence => Key::AbilityIntelligence,
        Ability::Wisdom => Key::AbilityWisdom,
        Ability::Charisma => Key::AbilityCharisma,
    };
    i18n::t(lang, key)
}

pub fn codex_kind(lang: Lang, value: CodexKind) -> &'static str {
    let key = match value {
        CodexKind::Npc => Key::CodexNpc,
        CodexKind::Faction => Key::CodexFaction,
        CodexKind::Location => Key::CodexLocation,
        CodexKind::Item => Key::CodexItem,
        CodexKind::Holding => Key::CodexHolding,
        CodexKind::Quest => Key::CodexQuest,
        CodexKind::Deity => Key::CodexDeity,
        CodexKind::Lore => Key::CodexLore,
    };
    i18n::t(lang, key)
}

pub fn outcome(lang: Lang, value: Outcome) -> &'static str {
    match value {
        Outcome::Победа => i18n::t(lang, Key::CombatVictory),
        Outcome::Поражение => i18n::t(lang, Key::CombatDefeat),
    }
}

/// Строка системного события для общей ленты.
pub fn system_event(lang: Lang, event: &SystemEvent) -> String {
    match event {
        SystemEvent::TimeAdvanced { minutes } => {
            format!("{}: {minutes}", i18n::t(lang, Key::EventTimeAdvanced))
        }
        SystemEvent::MovedTo { location } => {
            format!("{}: {location}", i18n::t(lang, Key::EventMovedTo))
        }
        SystemEvent::GoldChanged { delta } => {
            format!("{}: {delta:+}", i18n::t(lang, Key::EventGoldChanged))
        }
        SystemEvent::ItemAdded { name, qty } => {
            format!("{}: {name} ×{qty}", i18n::t(lang, Key::EventItemAdded))
        }
        SystemEvent::ItemRemoved { name, qty } => {
            format!("{}: {name} ×{qty}", i18n::t(lang, Key::EventItemRemoved))
        }
        SystemEvent::QuestAccepted { title } => {
            format!("{}: {title}", i18n::t(lang, Key::EventQuestAccepted))
        }
        SystemEvent::QuestUpdated { title, status } => format!(
            "{}: {title} · {}",
            i18n::t(lang, Key::EventQuestUpdated),
            quest_status(lang, *status)
        ),
        SystemEvent::NpcMet { name } => {
            format!("{}: {name}", i18n::t(lang, Key::EventNpcMet))
        }
        SystemEvent::LevelUp { level } => {
            format!("{}: {level}", i18n::t(lang, Key::EventLevelUp))
        }
        SystemEvent::FactRecorded { key } => {
            format!("{}: {key}", i18n::t(lang, Key::EventFactRecorded))
        }
        SystemEvent::DiaryEntry { title } => {
            format!("{}: {title}", i18n::t(lang, Key::EventDiaryEntry))
        }
        SystemEvent::CombatStarted { enemies } => format!(
            "{} · {}: {enemies}",
            i18n::t(lang, Key::EventCombatStarted),
            i18n::t(lang, Key::CombatEnemies)
        ),
        SystemEvent::CombatEnded { rounds, outcome } => format!(
            "{} · {} {rounds} · {}",
            i18n::t(lang, Key::EventCombatEnded),
            i18n::t(lang, Key::CombatRound),
            self::outcome(lang, *outcome)
        ),
        SystemEvent::CombatRejected { reason } => {
            format!("{}: {reason}", i18n::t(lang, Key::EventCombatRejected))
        }
    }
}

/// Строка боевого события; имена участников подставляет вызывающий.
pub fn combat_event(lang: Lang, event: &CombatEvent, name_of: &dyn Fn(Uuid) -> String) -> String {
    match event {
        CombatEvent::Attack {
            actor,
            target,
            roll,
            ac,
            hit,
            crit,
            damage,
        } => {
            let verdict = if *hit {
                i18n::t(lang, Key::EventHit)
            } else {
                i18n::t(lang, Key::EventMiss)
            };
            let crit = if *crit {
                format!(", {}", i18n::t(lang, Key::EventCrit))
            } else {
                String::new()
            };
            format!(
                "{} {} → {} · {roll} vs AC {ac} · {verdict}{crit} · −{damage}",
                name_of(*actor),
                i18n::t(lang, Key::EventAttack),
                name_of(*target)
            )
        }
        CombatEvent::Moved { actor, from, to } => format!(
            "{} {}: ({}, {}) → ({}, {})",
            name_of(*actor),
            i18n::t(lang, Key::EventMoved),
            from.x,
            from.y,
            to.x,
            to.y
        ),
        CombatEvent::Dodged { actor } => {
            format!("{} {}", name_of(*actor), i18n::t(lang, Key::EventDodged))
        }
        CombatEvent::TurnEnded { actor } => {
            format!("{} {}", name_of(*actor), i18n::t(lang, Key::EventTurnEnded))
        }
        CombatEvent::Down { actor } => {
            format!("{} {}", name_of(*actor), i18n::t(lang, Key::EventDown))
        }
        CombatEvent::Finished { outcome } => format!(
            "{}: {}",
            i18n::t(lang, Key::EventCombatFinished),
            self::outcome(lang, *outcome)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::grid::Pos;

    #[test]
    fn domain_values_are_localized() {
        for lang in [Lang::Ru, Lang::En] {
            assert!(!time_of_day(lang, TimeOfDay::Полдень).is_empty());
            assert!(!quest_status(lang, QuestStatus::Завершён).is_empty());
            assert!(!attitude(lang, Attitude::Hostile).is_empty());
            assert!(!ability(lang, Ability::Wisdom).is_empty());
            assert!(!codex_kind(lang, CodexKind::Location).is_empty());
            assert!(!outcome(lang, Outcome::Победа).is_empty());
        }
        assert_ne!(
            time_of_day(Lang::Ru, TimeOfDay::Вечер),
            time_of_day(Lang::En, TimeOfDay::Вечер)
        );
    }

    #[test]
    fn system_events_render_on_both_languages() {
        let events = [
            SystemEvent::TimeAdvanced { minutes: 10 },
            SystemEvent::MovedTo {
                location: "Тарн".to_owned(),
            },
            SystemEvent::GoldChanged { delta: -3 },
            SystemEvent::ItemAdded {
                name: "Ключ".to_owned(),
                qty: 1,
            },
            SystemEvent::ItemRemoved {
                name: "Ключ".to_owned(),
                qty: 1,
            },
            SystemEvent::QuestAccepted {
                title: "Найти ключ".to_owned(),
            },
            SystemEvent::QuestUpdated {
                title: "Найти ключ".to_owned(),
                status: QuestStatus::Завершён,
            },
            SystemEvent::NpcMet {
                name: "Дорн".to_owned(),
            },
            SystemEvent::LevelUp { level: 2 },
            SystemEvent::FactRecorded {
                key: "долг дорна".to_owned(),
            },
            SystemEvent::DiaryEntry {
                title: "Бой".to_owned(),
            },
            SystemEvent::CombatStarted { enemies: 2 },
            SystemEvent::CombatEnded {
                rounds: 3,
                outcome: Outcome::Победа,
            },
            SystemEvent::CombatRejected {
                reason: "нет линии видимости".to_owned(),
            },
        ];

        for event in &events {
            let ru = system_event(Lang::Ru, event);
            let en = system_event(Lang::En, event);
            assert!(!ru.trim().is_empty(), "пустая строка для {event:?}");
            assert!(!en.trim().is_empty(), "пустая строка для {event:?}");
            assert_ne!(ru, en, "языки не различаются для {event:?}");
        }
    }

    #[test]
    fn combat_events_render_names_and_numbers() {
        let name = |id: Uuid| {
            if id == Uuid::from_u128(1) {
                "Кейл".to_owned()
            } else {
                "Гоблин".to_owned()
            }
        };
        let hit = CombatEvent::Attack {
            actor: Uuid::from_u128(1),
            target: Uuid::from_u128(2),
            roll: 17,
            ac: 12,
            hit: true,
            crit: false,
            damage: 5,
        };
        let text = combat_event(Lang::Ru, &hit, &name);
        assert!(text.contains("Кейл"));
        assert!(text.contains("Гоблин"));
        assert!(text.contains("17"));

        let moved = CombatEvent::Moved {
            actor: Uuid::from_u128(1),
            from: Pos::new(1, 1),
            to: Pos::new(3, 2),
        };
        assert!(combat_event(Lang::En, &moved, &name).contains("(3, 2)"));
        assert!(combat_event(Lang::Ru, &moved, &name).contains("(1, 1)"));

        let finished = CombatEvent::Finished {
            outcome: Outcome::Поражение,
        };
        assert_ne!(
            combat_event(Lang::Ru, &finished, &name),
            combat_event(Lang::En, &finished, &name)
        );
    }
}
