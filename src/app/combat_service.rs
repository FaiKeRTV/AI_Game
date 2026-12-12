//! Сервис боя: обработка боевых действий, синхронизация лога, запрос нарратива.

use crate::ai::{TurnContext, CheckOutcome};
use crate::app::ai_context::combat_context;
use crate::domain::{ActionProposal, GameState, Side, SystemEvent};
use crate::domain::events::CombatEvent;
use crate::domain::patch::{StatePatch, settle_encounter};
use crate::rules::combat::parse::parse;
use uuid::Uuid;

const MAX_AUTO_STEPS: u16 = 64;

/// Обрабатывает действие игрока в бою.
pub fn submit_combat(
    state: &mut GameState,
    action: String,
) -> (Vec<SystemEvent>, Option<ActionProposal>, usize) {
    let prepared = state.encounter().and_then(|encounter| {
        if encounter.is_finished() || encounter.action_used() {
            return None;
        }
        let player = encounter
            .combatants()
            .iter()
            .find(|c| c.side() == Side::Игрок && c.is_alive())?;
        if encounter.current().map(|c| c.id()) != Some(player.id()) {
            return None;
        }
        let proposal = parse(&action, player.id(), encounter);
        Some((player.id(), proposal, encounter.log().len()))
    });

    let Some((player_id, proposal, from)) = prepared else {
        return (Vec::new(), None, 0);
    };

    state.record_action(&action);
    let mut events = apply_patch(state, StatePatch {
        combat_proposal: Some(proposal.clone()),
        ..StatePatch::default()
    });

    // Синхронизируем лог
    let combat_events = sync_combat_log(state, from);

    let acted = state
        .encounter()
        .is_some_and(|encounter| encounter.action_used() && !encounter.is_finished());
    if acted {
        events.extend(apply_patch(state, StatePatch {
            combat_proposal: Some(ActionProposal::end_turn(player_id)),
            ..StatePatch::default()
        }));
        // Ответ врагов отыгрывается сразу
        let (auto_sys_events, auto_combat_events) = auto_turns(state);
        events.extend(auto_sys_events);
        let new_from = state.encounter().map(|e| e.log().len()).unwrap_or(0);
        let _ = sync_combat_log(state, new_from);
    }

    (events, Some(proposal), from)
}

/// Применяет патч и возвращает системные события.
pub fn apply_patch(state: &mut GameState, patch: StatePatch) -> Vec<SystemEvent> {
    match state.apply(patch) {
        Ok(events) => events,
        Err(_rejects) => Vec::new(),
    }
}

/// Отыгрывает очередь врагов по фолбэку.
pub fn auto_turns(state: &mut GameState) -> (Vec<SystemEvent>, Vec<CombatEvent>) {
    let mut all_events = Vec::new();
    let mut all_combat_events = Vec::new();
    let mut steps = 0u16;

    while let Some(mut encounter) = state.take_encounter() {
        if encounter.is_finished() {
            state.set_encounter(encounter);
            break;
        }
        if !encounter.current().is_some_and(|c| c.side() == Side::Враг) {
            state.set_encounter(encounter);
            break;
        }
        if steps >= MAX_AUTO_STEPS {
            state.set_encounter(encounter);
            break;
        }
        steps += 1;

        let turn = {
            let rng = state.rng_mut();
            encounter.auto_turn(&mut *rng)
        };
        if let Err(_reject) = turn {
            state.set_encounter(encounter);
            break;
        }
        state.set_encounter(encounter);
    }

    // Собираем события из завершённого боя
    if let Some(encounter) = state.take_encounter() {
        if encounter.is_finished() {
            settle_encounter(state, encounter.clone(), &mut all_events);
            // Собираем финальные боевые события
            all_combat_events.extend(sync_combat_log(state, 0));
        }
        state.set_encounter(encounter);
    }

    (all_events, all_combat_events)
}

/// Синхронизирует боевой лог с состоянием - возвращает боевые события для логирования.
pub fn sync_combat_log(
    state: &mut GameState,
    from: usize,
) -> Vec<CombatEvent> {
    let Some(encounter) = state.encounter() else {
        return Vec::new();
    };
    let events_log: Vec<CombatEvent> = encounter.log().to_vec();
    let combatants: Vec<(Uuid, String, Side)> = encounter
        .combatants()
        .iter()
        .map(|c| (c.id(), c.name().to_owned(), c.side()))
        .collect();

    let log_len = events_log.len();
    if log_len < from {
        return Vec::new();
    }
    if log_len == from {
        return Vec::new();
    }

    let names: Vec<(Uuid, String)> = combatants
        .iter()
        .map(|(id, name, _)| (*id, name.clone()))
        .collect();
    let name_of = |id: Uuid| {
        names
            .iter()
            .find(|(combatant_id, _)| *combatant_id == id)
            .map(|(_, name)| name.clone())
            .unwrap_or_default()
    };

    let player_id = combatants
        .iter()
        .find(|(_, _, side)| *side == Side::Игрок)
        .map(|(id, _, _)| *id);

    let mut successful_checks = 0u32;
    let mut combat_events = Vec::new();
    for event in &events_log[from..] {
        combat_events.push(event.clone());

        if let Some(pid) = player_id
            && let CombatEvent::Check { actor, grade, .. } = event
            && *actor == pid
            && grade.is_success()
        {
            successful_checks += 1;
        }
    }

    // Начисляем XP за успешные проверки (10 XP за каждую)
    use crate::app::services::XpService;
    for _ in 0..successful_checks {
        if let Some(level) = state.character_mut().gain_xp(10) {
            // XP события уже добавлены через apply_patch в вызывающем коде
        }
    }
    combat_events
}