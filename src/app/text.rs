//! Перевод доменных значений и событий в текст интерфейса.
//!
//! Панели не содержат литералов: любая подпись приходит из `i18n`, а здесь
//! лежат чистые функции, которые собирают строки из ключей и данных движка.

use uuid::Uuid;

use crate::domain::character::Ability;
use crate::domain::codex::CodexKind;
use crate::domain::combat::encounter::Outcome;
use crate::domain::events::{CombatEvent, SystemEvent};
use crate::domain::journal::{Attitude, NpcStatus, QuestStatus};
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

pub fn npc_status(lang: Lang, value: NpcStatus) -> &'static str {
    let key = match value {
        NpcStatus::Жив => Key::NpcAlive,
        NpcStatus::Мёртв => Key::NpcDead,
        NpcStatus::Пропал => Key::NpcMissing,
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
        Outcome::Бегство => i18n::t(lang, Key::CombatFled),
        Outcome::Прерван => i18n::t(lang, Key::CombatAborted),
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
        SystemEvent::NpcStatusChanged { name, status } => format!(
            "{}: {name} · {}",
            i18n::t(lang, Key::EventNpcStatus),
            npc_status(lang, *status)
        ),
        SystemEvent::LevelUp { level } => {
            format!("{}: {level}", i18n::t(lang, Key::EventLevelUp))
        }
        SystemEvent::FactRecorded { key } => {
            format!("{}: {key}", i18n::t(lang, Key::EventFactRecorded))
        }
        SystemEvent::PowerLearned { name } => {
            format!("{}: {name}", i18n::t(lang, Key::EventPowerLearned))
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
        CombatEvent::Check {
            actor,
            target,
            roll,
            ability_mod,
            total_mod,
            total,
            dc,
            grade,
        } => {
            let suffix = match target {
                Some(target) => format!(" → {}", name_of(*target)),
                None => String::new(),
            };
            format!(
                "{} {} · d20 {roll} {:+#} {:+#} = {total} vs {dc} · {}{suffix}",
                name_of(*actor),
                match lang {
                    Lang::Ru => "проверка",
                    Lang::En => "check",
                },
                ability_mod,
                total_mod,
                grade_text(lang, *grade)
            )
        }
        CombatEvent::Damage {
            actor,
            target,
            amount,
            kind,
        } => {
            let kind = match kind {
                Some(kind) => match lang {
                    Lang::Ru => format!(" ({})", kind.label()),
                    Lang::En => format!(" ({kind:?})"),
                },
                None => String::new(),
            };
            format!(
                "{} → {}: −{amount}{kind}",
                name_of(*actor),
                name_of(*target)
            )
        }
        CombatEvent::Condition {
            target,
            condition,
            applied,
        } => format!(
            "{}: {} {}",
            name_of(*target),
            condition_text(lang, *condition),
            match (lang, applied) {
                (Lang::Ru, true) => "наложено",
                (Lang::Ru, false) => "снято",
                (Lang::En, true) => "applied",
                (Lang::En, false) => "removed",
            }
        ),
        CombatEvent::RangeChanged { actor, range } => format!(
            "{}: {} {}",
            name_of(*actor),
            match lang {
                Lang::Ru => "дистанция",
                Lang::En => "range",
            },
            range_label(lang, *range)
        ),
        CombatEvent::ResourceSpent { actor, what } => format!(
            "{} {}: {what}",
            name_of(*actor),
            match lang {
                Lang::Ru => "использовал",
                Lang::En => "used",
            }
        ),
        CombatEvent::TurnEnded { actor } => {
            format!("{} {}", name_of(*actor), i18n::t(lang, Key::EventTurnEnded))
        }
        CombatEvent::Down { actor } => {
            format!("{} {}", name_of(*actor), i18n::t(lang, Key::EventDown))
        }
        CombatEvent::Fled { actor } => format!(
            "{} {}",
            name_of(*actor),
            match lang {
                Lang::Ru => "сбежал",
                Lang::En => "fled",
            }
        ),
        CombatEvent::Finished { outcome } => format!(
            "{}: {}",
            i18n::t(lang, Key::EventCombatFinished),
            self::outcome(lang, *outcome)
        ),
    }
}

fn grade_text(lang: Lang, grade: crate::domain::combat::check::Grade) -> &'static str {
    match lang {
        Lang::Ru => grade.label(),
        Lang::En => match grade {
            crate::domain::combat::check::Grade::КритУспех => "critical success",
            crate::domain::combat::check::Grade::Успех => "success",
            crate::domain::combat::check::Grade::ЧастичныйУспех => "partial success",
            crate::domain::combat::check::Grade::Провал => "failure",
            crate::domain::combat::check::Grade::КритПровал => "critical failure",
        },
    }
}

fn condition_text(lang: Lang, condition: crate::domain::combat::tags::Condition) -> &'static str {
    match lang {
        Lang::Ru => condition.label(),
        Lang::En => match condition {
            crate::domain::combat::tags::Condition::СбитСНог => "knocked down",
            crate::domain::combat::tags::Condition::Ослеплён => "blinded",
            crate::domain::combat::tags::Condition::Схвачен => "grappled",
            crate::domain::combat::tags::Condition::Оглушён => "stunned",
            crate::domain::combat::tags::Condition::Отравлен => "poisoned",
            crate::domain::combat::tags::Condition::Истощён => "exhausted",
            crate::domain::combat::tags::Condition::Защищается => "defending",
        },
    }
}

fn range_label(lang: Lang, range: crate::domain::combat::scene::Range) -> &'static str {
    match lang {
        Lang::Ru => range.label(),
        Lang::En => match range {
            crate::domain::combat::scene::Range::Вплотную => "melee",
            crate::domain::combat::scene::Range::Близко => "close",
            crate::domain::combat::scene::Range::Далеко => "far",
            crate::domain::combat::scene::Range::ВнеДосягаемости => "out of reach",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let check = CombatEvent::Check {
            actor: Uuid::from_u128(1),
            target: Some(Uuid::from_u128(2)),
            roll: 17,
            ability_mod: 3,
            total_mod: -6,
            total: 14,
            dc: 16,
            grade: crate::domain::combat::check::Grade::Провал,
        };
        let text = combat_event(Lang::Ru, &check, &name);
        assert!(text.contains("Кейл"));
        assert!(text.contains("Гоблин"));
        assert!(text.contains("17"));
        assert!(text.contains("16"));

        let damage = CombatEvent::Damage {
            actor: Uuid::from_u128(1),
            target: Uuid::from_u128(2),
            amount: 5,
            kind: Some(crate::domain::combat::tags::DamageKind::Огонь),
        };
        assert!(combat_event(Lang::Ru, &damage, &name).contains('5'));
        assert_ne!(
            combat_event(Lang::Ru, &damage, &name),
            combat_event(Lang::En, &damage, &name)
        );

        let finished = CombatEvent::Finished {
            outcome: Outcome::Поражение,
        };
        assert_ne!(
            combat_event(Lang::Ru, &finished, &name),
            combat_event(Lang::En, &finished, &name)
        );
    }
}
