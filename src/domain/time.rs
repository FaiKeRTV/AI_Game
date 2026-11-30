//! Игровое время: минуты от начала кампании, день, час, время суток.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeOfDay {
    ГлубокаяНочь,
    Рассвет,
    Утро,
    Полдень,
    День,
    Закат,
    Вечер,
}

pub const MINUTES_PER_DAY: u64 = 24 * 60;
pub const START_MINUTES: u64 = 8 * 60;

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct GameTime {
    total_minutes: u64,
}

impl GameTime {
    pub fn from_minutes(total_minutes: u64) -> Self {
        Self { total_minutes }
    }

    /// Старт кампании: первый день, 08:00.
    pub fn start() -> Self {
        Self {
            total_minutes: START_MINUTES,
        }
    }

    pub fn minutes(&self) -> u64 {
        self.total_minutes
    }

    /// Номер дня, начиная с единицы.
    pub fn day(&self) -> u64 {
        self.total_minutes / MINUTES_PER_DAY + 1
    }

    pub fn hour(&self) -> u8 {
        ((self.total_minutes % MINUTES_PER_DAY) / 60) as u8
    }

    pub fn minute(&self) -> u8 {
        (self.total_minutes % 60) as u8
    }

    pub fn advance(&mut self, minutes: u64) {
        self.total_minutes = self.total_minutes.saturating_add(minutes);
    }

    pub fn time_of_day(&self) -> TimeOfDay {
        match self.hour() {
            5..=6 => TimeOfDay::Рассвет,
            7..=10 => TimeOfDay::Утро,
            11..=12 => TimeOfDay::Полдень,
            13..=16 => TimeOfDay::День,
            17..=19 => TimeOfDay::Закат,
            20..=22 => TimeOfDay::Вечер,
            _ => TimeOfDay::ГлубокаяНочь,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_on_first_day_at_eight() {
        let time = GameTime::start();
        assert_eq!(time.day(), 1);
        assert_eq!(time.hour(), 8);
        assert_eq!(time.minute(), 0);
        assert_eq!(time.time_of_day(), TimeOfDay::Утро);
    }

    #[test]
    fn crossing_midnight_bumps_day() {
        let mut time = GameTime::from_minutes(23 * 60 + 30);
        assert_eq!(time.day(), 1);
        time.advance(45);
        assert_eq!(time.day(), 2);
        assert_eq!(time.hour(), 0);
        assert_eq!(time.minute(), 15);
        assert_eq!(time.time_of_day(), TimeOfDay::ГлубокаяНочь);
    }

    #[test]
    fn time_of_day_boundaries() {
        let at = |hour: u64| GameTime::from_minutes(hour * 60).time_of_day();
        assert_eq!(at(4), TimeOfDay::ГлубокаяНочь);
        assert_eq!(at(5), TimeOfDay::Рассвет);
        assert_eq!(at(11), TimeOfDay::Полдень);
        assert_eq!(at(17), TimeOfDay::Закат);
        assert_eq!(at(20), TimeOfDay::Вечер);
        assert_eq!(at(23), TimeOfDay::ГлубокаяНочь);
    }
}
