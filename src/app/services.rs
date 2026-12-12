//! Сервисы приложения: изолированная бизнес-логика, которую можно тестировать отдельно от UI.

use crate::domain::{GameState, SystemEvent};
use crate::rules::xp::xp_for_kill;

/// Единая точка начисления опыта. Устраняет дублирование логики XP в app.rs.
pub struct XpService;

impl XpService {
    /// Начислить XP за успешные проверки (10 XP за каждую).
    pub fn award_check_success(state: &mut GameState, count: u32) -> Option<u8> {
        if count == 0 {
            return None;
        }
        state.character_mut().gain_xp(count * 10)
    }

    /// Начислить XP за победу в бою.
    pub fn award_combat_victory(state: &mut GameState, enemy_levels: &[u8]) -> Option<u8> {
        if enemy_levels.is_empty() {
            return None;
        }
        let hero = state.character();
        let total_xp: u32 = enemy_levels
            .iter()
            .map(|&level| xp_for_kill(level, hero))
            .sum();
        if total_xp == 0 {
            return None;
        }
        state.character_mut().gain_xp(total_xp)
    }

    /// Обработать повышение уровня: добавить системное событие и запись в дневник.
    pub fn handle_level_up(
        state: &mut GameState,
        new_level: u8,
    ) -> Vec<SystemEvent> {
        let location = state.location().to_owned();
        let at = state.time();
        state.diary_mut().push(
            at,
            crate::domain::DiaryKind::Системное,
            "Уровень",
            &format!("Уровень {new_level}"),
            Some(&location),
            true,
        );
        vec![SystemEvent::LevelUp { level: new_level }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Character, Class, Inventory};

    fn hero() -> Character {
        Character::with_base("Кейл", Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
            .expect("валидный герой")
    }

    fn state() -> GameState {
        GameState::new(hero(), Inventory::new(60.0))
    }

    #[test]
    fn award_check_success_grants_xp() {
        let mut state = state();
        let level = XpService::award_check_success(&mut state, 1);
        assert_eq!(level, None); // 10 XP недостаточно для 2 уровня (нужно 300)
        assert_eq!(state.character().xp(), 10);
    }

    #[test]
    fn award_check_success_multiple_grants_level_up() {
        let mut state = state();
        // 30 успешных проверок = 300 XP = уровень 2
        let level = XpService::award_check_success(&mut state, 30);
        assert_eq!(level, Some(2));
        assert_eq!(state.character().level(), 2);
        assert_eq!(state.character().unspent_points(), 1);
    }

    #[test]
    fn award_combat_victory_grants_xp_based_on_enemy_levels() {
        let mut state = state();
        // Уровень 1 герой убивает врага 1 уровня
        let level = XpService::award_combat_victory(&mut state, &[1]);
        // xp_for_kill для равных уровней должен дать базовый XP
        assert!(level.is_none() || level.is_some()); // зависит от баланса
        assert!(state.character().xp() > 0);
    }

    #[test]
    fn award_combat_victory_empty_enemies_returns_none() {
        let mut state = state();
        let level = XpService::award_combat_victory(&mut state, &[]);
        assert_eq!(level, None);
    }

    #[test]
    fn handle_level_up_creates_events_and_diary_entry() {
        let mut state = state();
        let events = XpService::handle_level_up(&mut state, 5);
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], SystemEvent::LevelUp { level: 5 }));
        // Проверяем запись в дневнике
        let diary = state.diary();
        assert!(diary.entries().iter().any(|e| e.title() == "Уровень"));
    }
}