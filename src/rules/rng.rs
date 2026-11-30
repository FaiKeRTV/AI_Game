//! Сидированный детерминированный RNG.
//!
//! Состояние (`seed`, `counter`) живёт в сейве, поэтому загрузка не даёт
//! «переброс» и повторный прогон интервала времени даёт тот же результат.

use std::collections::VecDeque;

pub trait Rng: Send {
    fn roll_d20(&mut self) -> u8;

    /// Случайное число в полуинтервале `[lo, hi)`. При `hi <= lo` возвращает `lo`.
    fn range(&mut self, lo: u32, hi: u32) -> u32;
}

/// SplitMix64: детерминированный, без внешних крейтов.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SeededRng {
    seed: u64,
    counter: u64,
}

impl SeededRng {
    pub fn new(seed: u64) -> Self {
        Self { seed, counter: 0 }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn counter(&self) -> u64 {
        self.counter
    }

    fn next_u64(&mut self) -> u64 {
        self.counter = self.counter.wrapping_add(1);
        let mut z = self
            .seed
            .wrapping_add(self.counter.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl Rng for SeededRng {
    fn roll_d20(&mut self) -> u8 {
        (self.next_u64() % 20 + 1) as u8
    }

    fn range(&mut self, lo: u32, hi: u32) -> u32 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u64() % u64::from(hi - lo)) as u32
    }
}

/// Заданная последовательность бросков — для тестов и фикстур.
#[derive(Clone, Debug, Default)]
pub struct FixedRng {
    values: VecDeque<u8>,
    fallback: u8,
}

impl FixedRng {
    pub fn new(values: impl IntoIterator<Item = u8>) -> Self {
        Self {
            values: values.into_iter().collect(),
            fallback: 1,
        }
    }

    pub fn with_fallback(mut self, value: u8) -> Self {
        self.fallback = value.clamp(1, 20);
        self
    }
}

impl Rng for FixedRng {
    fn roll_d20(&mut self) -> u8 {
        self.values
            .pop_front()
            .unwrap_or(self.fallback)
            .clamp(1, 20)
    }

    fn range(&mut self, lo: u32, hi: u32) -> u32 {
        if hi <= lo {
            return lo;
        }
        // Скрипт задаёт значение броска, а не индекс: 8 на d8 даёт 8.
        let value = u32::from(self.values.pop_front().unwrap_or(self.fallback));
        lo + value.saturating_sub(1) % (hi - lo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = SeededRng::new(42);
        let mut b = SeededRng::new(42);
        let left: Vec<u8> = (0..32).map(|_| a.roll_d20()).collect();
        let right: Vec<u8> = (0..32).map(|_| b.roll_d20()).collect();
        assert_eq!(left, right);
        assert!(left.iter().all(|roll| (1..=20).contains(roll)));
    }

    #[test]
    fn different_seeds_differ() {
        let mut a = SeededRng::new(1);
        let mut b = SeededRng::new(2);
        let left: Vec<u8> = (0..16).map(|_| a.roll_d20()).collect();
        let right: Vec<u8> = (0..16).map(|_| b.roll_d20()).collect();
        assert_ne!(left, right);
    }

    #[test]
    fn counter_advances() {
        let mut rng = SeededRng::new(7);
        assert_eq!(rng.counter(), 0);
        rng.roll_d20();
        rng.range(0, 10);
        assert_eq!(rng.counter(), 2);
    }

    #[test]
    fn range_respects_bounds() {
        let mut rng = SeededRng::new(11);
        for _ in 0..200 {
            let value = rng.range(3, 8);
            assert!((3..8).contains(&value), "value = {value}");
        }
        assert_eq!(rng.range(5, 5), 5);
        assert_eq!(rng.range(9, 2), 9);
    }

    #[test]
    fn fixed_rng_is_scripted() {
        let mut rng = FixedRng::new([20, 1, 13]);
        assert_eq!(rng.roll_d20(), 20);
        assert_eq!(rng.roll_d20(), 1);
        assert_eq!(rng.roll_d20(), 13);
        assert_eq!(rng.roll_d20(), 1);
    }
}
