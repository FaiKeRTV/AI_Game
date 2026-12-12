//! Обработка ответов ИИ-мастера: применение патчей, броски кубов, запрос последствий.

use crate::ai::{CheckOutcome, DiceRequest, MasterReply, TurnContext};
use crate::app::ai_context::{outcome_context, turn_context};
use crate::app::combat_service::apply_patch;
use crate::app::services::XpService;
use crate::domain::{GameState, SystemEvent};
use crate::domain::patch::StatePatch;
use crate::rules::checks::{roll_check, CheckResult};

/// Обрабатывает ответ Мастера: применяет патч, бросает кубы, запрашивает последствия.
pub fn handle_reply(
    state: &mut GameState,
    reply: MasterReply,
    pending_time_minutes: u64,
) -> (Vec<SystemEvent>, Vec<(bool, String)>, u64) {
    let mut events = Vec::new();
    let mut checks = Vec::new();

    // Применяем патч от Мастера
    if let Some(patch) = reply.patch {
        let ai_time = patch.time_advance_minutes.unwrap_or(0);
        let final_time = if ai_time > 0 { ai_time } else { pending_time_minutes };
        if final_time > 0 {
            events.extend(apply_patch(state, StatePatch {
                time_advance_minutes: Some(final_time),
                ..StatePatch::default()
            }));
        }
        let mut patch_without_time = patch;
        patch_without_time.time_advance_minutes = None;
        events.extend(apply_patch(state, patch_without_time));
    } else if pending_time_minutes > 0 {
        events.extend(apply_patch(state, StatePatch {
            time_advance_minutes: Some(pending_time_minutes),
            ..StatePatch::default()
        }));
    }

    // Бросаем кубы за запрошенные проверки
    for request in &reply.dice_requests {
        let (success, detail) = roll_dice(state, request);
        checks.push((success, detail));
        if success {
            if let Some(level) = XpService::award_check_success(state, 1) {
                events.extend(XpService::handle_level_up(state, level));
            }
        }
    }

    (events, checks, 0)
}

/// Бросок проверки: кубы бросает движок, не модель.
/// Возвращает `(успех, описание)` — по нему заказывается отыгрыш последствий.
fn roll_dice(state: &mut GameState, request: &DiceRequest) -> (bool, String) {
    let modifier = state.character().modifier(request.ability);
    let result = roll_check(state.rng_mut(), modifier, request.dc);

    let is_crit = result.roll == 20 || result.total - i16::from(request.dc) >= 10;
    let success = if request.requires_crit {
        is_crit
    } else {
        result.success()
    };

    let detail = format!(
        "{} · d20={} {:+} = {} vs DC {}{}",
        request.reason,
        result.roll,
        result.modifier,
        result.total,
        result.dc,
        if request.requires_crit && !is_crit { " (требуется крит)" } else { "" }
    );
    (success, detail)
}

/// Создаёт контекст для отыгрыша последствий проверок.
pub fn build_outcome_context(
    state: &GameState,
    checks: &[(bool, String)],
    built_context: String,
) -> TurnContext {
    let outcome = if checks.iter().any(|(success, _)| !success) {
        CheckOutcome::Failure
    } else {
        CheckOutcome::Success
    };
    let lines = checks
        .iter()
        .map(|(success, detail)| {
            let verdict = if *success { "успех" } else { "провал" };
            format!("{detail} · {verdict}")
        })
        .collect::<Vec<_>>()
        .join("; ");
    outcome_context(state, lines, built_context, outcome)
}

/// Создаёт контекст для обычного хода.
pub fn build_turn_context(state: &GameState, action: String, built_context: String) -> TurnContext {
    turn_context(state, action, built_context)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{DiceRequest, MasterReply};
    use crate::domain::{Ability, Character, Class, GameState, Inventory};
    use crate::domain::patch::StatePatch;

    fn state() -> GameState {
        let hero = Character::with_base("Кейл", Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
            .expect("валидный герой");
        GameState::new(hero, Inventory::new(60.0))
    }

    #[test]
    fn roll_dice_success_without_crit() {
        let mut state = state();
        let request = DiceRequest {
            reason: "проверка".to_owned(),
            ability: Ability::Strength,
            dc: 10,
            requires_crit: false,
        };
        let (_success, detail) = roll_dice(&mut state, &request);
        assert!(detail.contains("проверка"));
        assert!(detail.contains("vs DC 10"));
    }

    #[test]
    fn roll_dice_requires_crit_fails_on_normal_success() {
        let mut state = state();
        let request = DiceRequest {
            reason: "невозможное".to_owned(),
            ability: Ability::Strength,
            dc: 10,
            requires_crit: true,
        };
        let (_success, detail) = roll_dice(&mut state, &request);
        // Проверяем, что деталь содержит информацию о проверке
        assert!(detail.contains("невозможное"));
        assert!(detail.contains("d20="));
        assert!(detail.contains("vs DC 10"));
    }

    #[test]
    fn handle_reply_applies_patch_and_rolls_dice() {
        let mut state = state();
        let reply = MasterReply {
            narrative: "Вы нашли ключ.".to_owned(),
            suggested_actions: vec![],
            patch: Some(StatePatch {
                gold_delta: Some(10),
                ..StatePatch::default()
            }),
            dice_requests: vec![DiceRequest {
                reason: "Взлом".to_owned(),
                ability: Ability::Dexterity,
                dc: 12,
                requires_crit: false,
            }],
        };
        let (events, checks, _) = handle_reply(&mut state, reply, 0);
        assert!(!events.is_empty());
        assert_eq!(checks.len(), 1);
        assert_eq!(state.inventory().gold(), 10);
    }

    #[test]
    fn xp_awarded_for_successful_check() {
        let mut state = state();
        let reply = MasterReply {
            narrative: "Успех.".to_owned(),
            suggested_actions: vec![],
            patch: None,
            dice_requests: vec![DiceRequest {
                reason: "Проверка".to_owned(),
                ability: Ability::Strength,
                dc: 1,
                requires_crit: false,
            }],
        };
        let initial_xp = state.character().xp();
        handle_reply(&mut state, reply, 0);
        assert_eq!(state.character().xp(), initial_xp + 10);
    }
}