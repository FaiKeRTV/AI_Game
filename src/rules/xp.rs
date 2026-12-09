//! Начисление опыта за победу в бою по системе Challenge Rating (CR).
//!
//! CR = уровень врага - уровень игрока.
//! Таблица соответствует D&D 5e (CR 0..30).

use crate::domain::character::Character;

/// Challenge Rating: разница уровней (враг - игрок).
/// Может быть отрицательным (враг слабее игрока).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cr(pub i8);

impl Cr {
    /// Создаёт CR из разницы уровней.
    pub fn from_levels(enemy_level: u8, player_level: u8) -> Self {
        Cr(enemy_level as i8 - player_level as i8)
    }

    /// Целое значение CR.
    pub fn value(self) -> i8 {
        self.0
    }
}

/// Возвращает XP за победу над врагом с данным CR.
///
/// Таблица соответствует D&D 5e (SRD) с адаптацией:
/// - CR <= -1: 10 XP (минимум, даже слабые враги дают немного опыта)
/// - CR 0: 10 XP
/// - CR 1: 200 XP
/// ... по таблице ...
/// - CR 30: 155000 (Тиамат и подобные)
pub fn xp_for_cr(cr: Cr) -> u32 {
    let v = cr.0;
    if v <= -1 {
        return 10; // минимум XP за любого врага
    }
    if v > 30 {
        return 155000 + (v - 30) as u32 * 20000;
    }
    match v {
        0 => 10,
        1 => 200,
        2 => 450,
        3 => 700,
        4 => 1100,
        5 => 1800,
        6 => 2300,
        7 => 2900,
        8 => 3900,
        9 => 5000,
        10 => 5900,
        11 => 7200,
        12 => 8400,
        13 => 10000,
        14 => 11500,
        15 => 13000,
        16 => 15000,
        17 => 18000,
        18 => 20000,
        19 => 22000,
        20 => 25000,
        21 => 33000,
        22 => 41000,
        23 => 51000,
        24 => 62000,
        25 => 75000,
        26 => 90000,
        27 => 110000,
        28 => 130000,
        29 => 145000,
        30 => 155000,
        _ => 10, // fallback
    }
}

/// Удобная функция: XP за убийство врага.
/// Считает CR как `enemy_level - player_level`.
pub fn xp_for_kill(enemy_level: u8, player: &Character) -> u32 {
    let cr = Cr::from_levels(enemy_level, player.level());
    xp_for_cr(cr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Character, Class};

    fn hero(level: u8) -> Character {
            let mut c = Character::with_base("Test", Class::Warrior, [10; 6], 10)
                .expect("valid");
            // Добавляем XP для достижения нужного уровня
            for _ in 1..level {
                let needed = crate::domain::character::xp_for_next_level(c.level());
                c.gain_xp(needed);
            }
            c
    }

    #[test]
    fn cr_zero_gives_10_xp() {
        assert_eq!(xp_for_cr(Cr(0)), 10);
    }

    #[test]
    fn cr_negative_gives_minimum() {
        assert_eq!(xp_for_cr(Cr(-1)), 10);
        assert_eq!(xp_for_cr(Cr(-5)), 10);
    }

    #[test]
    fn cr_fractional_equivalents() {
        // CR 1/8, 1/4, 1/2 не представлены как целые числа,
        // они используются только если CR вычисляется как дробь.
        // В нашей системе CR — целое число (разница уровней).
        assert_eq!(xp_for_cr(Cr(1)), 200);
        assert_eq!(xp_for_cr(Cr(2)), 450);
    }

    #[test]
    fn cr_table_matches_spec() {
        assert_eq!(xp_for_cr(Cr(1)), 200);
        assert_eq!(xp_for_cr(Cr(2)), 450);
        assert_eq!(xp_for_cr(Cr(3)), 700);
        assert_eq!(xp_for_cr(Cr(4)), 1100);
        assert_eq!(xp_for_cr(Cr(5)), 1800);
        assert_eq!(xp_for_cr(Cr(10)), 5900);
        assert_eq!(xp_for_cr(Cr(20)), 25000);
        assert_eq!(xp_for_cr(Cr(30)), 155000);
    }

    #[test]
    fn xp_for_kill_uses_level_difference() {
        let player = hero(5); // level 5
        // Враг того же уровня (CR 0)
        assert_eq!(xp_for_kill(5, &player), 10);
        // Враг на 1 уровень выше (CR 1)
        assert_eq!(xp_for_kill(6, &player), 200);
        // Враг на 5 уровней выше (CR 5)
        assert_eq!(xp_for_kill(10, &player), 1800);
        // Враг ниже уровня (CR -2) - теперь минимум 10 XP
        assert_eq!(xp_for_kill(3, &player), 10);
    }

    #[test]
    fn hero_creation_sets_level() {
        let h = hero(5);
        assert_eq!(h.level(), 5);
    }
}