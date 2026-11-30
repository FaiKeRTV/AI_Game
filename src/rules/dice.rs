//! Кости: парсер `2d6+3` и бросок через сидированный RNG.

use super::Rng;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DiceError {
    #[error("пустая запись костей")]
    Empty,
    #[error("нет разделителя 'd' в записи: {0}")]
    NoSeparator(String),
    #[error("некорректное число костей: {0}")]
    BadCount(String),
    #[error("некорректное число граней: {0}")]
    BadSides(String),
    #[error("некорректный модификатор: {0}")]
    BadBonus(String),
    #[error("костей должно быть 1..=20, граней 2..=100")]
    OutOfRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Dice {
    count: u8,
    sides: u8,
    bonus: i8,
}

impl Dice {
    pub fn new(count: u8, sides: u8, bonus: i8) -> Result<Self, DiceError> {
        if !(1..=20).contains(&count) || !(2..=100).contains(&sides) {
            return Err(DiceError::OutOfRange);
        }
        Ok(Self {
            count,
            sides,
            bonus,
        })
    }

    /// Разбирает `2d6+3`, `d20`, `1d8-1`.
    pub fn parse(text: &str) -> Result<Self, DiceError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(DiceError::Empty);
        }

        let (count_part, rest) = text
            .split_once(['d', 'D'])
            .ok_or_else(|| DiceError::NoSeparator(text.to_owned()))?;

        let count = if count_part.trim().is_empty() {
            1
        } else {
            count_part
                .trim()
                .parse::<u8>()
                .map_err(|_| DiceError::BadCount(count_part.to_owned()))?
        };

        let (sides_part, bonus_part) = match rest.find(['+', '-']) {
            Some(index) => (&rest[..index], Some(&rest[index..])),
            None => (rest, None),
        };

        let sides = sides_part
            .trim()
            .parse::<u8>()
            .map_err(|_| DiceError::BadSides(sides_part.to_owned()))?;

        let bonus = match bonus_part {
            Some(text) => text
                .trim()
                .parse::<i8>()
                .map_err(|_| DiceError::BadBonus(text.to_owned()))?,
            None => 0,
        };

        Self::new(count, sides, bonus)
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    pub fn sides(&self) -> u8 {
        self.sides
    }

    pub fn bonus(&self) -> i8 {
        self.bonus
    }

    pub fn max(&self) -> u16 {
        u16::from(self.count) * u16::from(self.sides)
    }

    pub fn roll(&self, rng: &mut impl Rng) -> u16 {
        self.roll_with_bonus(rng, 0)
    }

    /// Бросок с дополнительным модификатором (например, от характеристики).
    pub fn roll_with_bonus(&self, rng: &mut impl Rng, extra: i8) -> u16 {
        let mut total: i32 = i32::from(self.bonus) + i32::from(extra);
        for _ in 0..self.count {
            total += rng.range(1, u32::from(self.sides) + 1) as i32;
        }
        total.max(0) as u16
    }
}

impl Default for Dice {
    fn default() -> Self {
        Self {
            count: 1,
            sides: 6,
            bonus: 0,
        }
    }
}

impl std::fmt::Display for Dice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}d{}", self.count, self.sides)?;
        match self.bonus {
            0 => Ok(()),
            bonus if bonus > 0 => write!(formatter, "+{bonus}"),
            bonus => write!(formatter, "{bonus}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::FixedRng;

    #[test]
    fn parses_common_forms() {
        let dice = Dice::parse("2d6+3").expect("2d6+3");
        assert_eq!((dice.count(), dice.sides(), dice.bonus()), (2, 6, 3));
        assert_eq!(dice.to_string(), "2d6+3");

        let dice = Dice::parse("d20").expect("d20");
        assert_eq!((dice.count(), dice.sides(), dice.bonus()), (1, 20, 0));

        let dice = Dice::parse(" 1d8-1 ").expect("1d8-1");
        assert_eq!((dice.count(), dice.sides(), dice.bonus()), (1, 8, -1));
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(Dice::parse(""), Err(DiceError::Empty));
        assert!(matches!(Dice::parse("меч"), Err(DiceError::NoSeparator(_))));
        assert!(matches!(Dice::parse("xd6"), Err(DiceError::BadCount(_))));
        assert!(matches!(Dice::parse("2dx"), Err(DiceError::BadSides(_))));
        assert!(matches!(Dice::parse("2d6+"), Err(DiceError::BadBonus(_))));
        assert_eq!(Dice::parse("0d6"), Err(DiceError::OutOfRange));
        assert_eq!(Dice::parse("2d1"), Err(DiceError::OutOfRange));
    }

    #[test]
    fn rolls_scripted_values() {
        let dice = Dice::new(2, 6, 3).expect("2d6+3");
        let mut rng = FixedRng::new([6, 6]);
        assert_eq!(dice.roll(&mut rng), 15);

        let mut rng = FixedRng::new([1]);
        assert_eq!(Dice::parse("1d8-1").expect("1d8-1").roll(&mut rng), 0);
    }
}
