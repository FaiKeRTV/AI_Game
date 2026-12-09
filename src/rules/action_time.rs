//! Простая оценка времени для фолбэка (когда ИИ не вернул time_advance_minutes).
//!
//! Основная логика — в ИИ-мастере: он видит погоду, рельеф, коня, заклинания,
//! раны, инвентарь и сам решает, сколько времени займёт действие.
//! Здесь только примитивный фолбэк для редких случаев.

use crate::domain::character::Character;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionTime {
    Instant,
    Quick,
    Standard,
    Long,
    VeryLong,
}

impl ActionTime {
    pub fn base_minutes(self) -> u64 {
        match self {
            ActionTime::Instant => 0,
            ActionTime::Quick => 1,
            ActionTime::Standard => 10,
            ActionTime::Long => 30,
            ActionTime::VeryLong => 60,
        }
    }

    pub fn estimate(self, _character: &Character, in_combat: bool) -> u64 {
        let base = self.base_minutes();
        if in_combat {
            return match self {
                ActionTime::Instant => 0,
                ActionTime::Quick => 1,
                ActionTime::Standard => 1,
                ActionTime::Long => 1,
                ActionTime::VeryLong => 2,
            };
        }
        base
    }
}

pub fn estimate_action_time(action_text: &str, character: &Character, in_combat: bool) -> u64 {
    let lower = action_text.to_lowercase();

    let action_type = if in_combat {
        if lower.contains("говорит") || lower.contains("смотрит") || lower.contains("думает") {
            ActionTime::Instant
        } else if lower.contains("пьёт") || lower.contains("кидает") || lower.contains("достаёт") {
            ActionTime::Quick
        } else {
            ActionTime::Standard
        }
    } else {
        if lower.contains("говорит") || lower.contains("спрашивает") || lower.contains("смотрит")
            || lower.contains("думает") || lower.contains("слушает") || lower.contains("ждать")
        {
            ActionTime::Instant
        } else if lower.contains("берёт") || lower.contains("кладёт") || lower.contains("открывает")
            || lower.contains("закрывает") || lower.contains("пьёт") || lower.contains("ест")
            || lower.contains("надевает") || lower.contains("снимает") || lower.contains("кидает")
        {
            ActionTime::Quick
        } else if lower.contains("идёт") || lower.contains("бежит") || lower.contains("переходит")
            || lower.contains("поднимается") || lower.contains("спускается")
            || lower.contains("идти") || lower.contains("бежать") || lower.contains("перейти")
            || lower.contains("путешествует") || lower.contains("двигается")
        {
            ActionTime::Standard
        } else if lower.contains("обыскивает") || lower.contains("ищет") || lower.contains("изучает")
            || lower.contains("читает") || lower.contains("пишет") || lower.contains("лечит")
            || lower.contains("чинит") || lower.contains("крафтит") || lower.contains("готовит")
        {
            ActionTime::Long
        } else if lower.contains("спит") || lower.contains("отдыхает") || lower.contains("медитирует")
            || lower.contains("учится") || lower.contains("тренируется") || lower.contains("путешествует")
        {
            ActionTime::VeryLong
        } else {
            ActionTime::Standard
        }
    };

    action_type.estimate(character, in_combat)
}
