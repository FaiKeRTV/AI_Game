//! Построение контекста для ИИ-мастера: снимки состояния, недавние ходы, ресурсы героя.

use crate::ai::{TurnContext, CheckOutcome};
use crate::domain::GameState;
use crate::rules::codex_match::MatchOptions;

/// Максимальная длина строки последнего хода для контекста.
const RECENT_LINE_LIMIT: usize = 400;
/// Сколько последних ходов поднимать при восстановлении истории.
const RESTORED_TURNS: usize = 10;
/// Лимит недавних ходов в контексте.
const RECENT_LIMIT: usize = 12;

/// Создаёт контекст для обычного хода.
pub fn turn_context(state: &GameState, action: String, built_context: String) -> TurnContext {
    snapshot(state, action, built_context, None)
}

/// Создаёт контекст для отыгрыша последствий проверки.
pub fn outcome_context(
    state: &GameState,
    checks: String,
    built_context: String,
    outcome: CheckOutcome,
) -> TurnContext {
    snapshot(state, checks, built_context, Some(outcome))
}

/// Создаёт контекст для описания боя.
pub fn combat_context(state: &GameState, facts: String) -> TurnContext {
    let location = state
        .encounter()
        .map(|encounter| {
            let scene = encounter.scene();
            format!(
                "{} · {} · {}",
                scene.location,
                scene.lighting.label(),
                scene.terrain.label()
            )
        })
        .unwrap_or_else(|| state.location().to_owned());

    TurnContext {
        location,
        combat: Some(facts),
        ..snapshot(state, String::new(), String::new(), None)
    }
}

/// Основная функция создания снимка состояния для Мастера.
fn snapshot(
    state: &GameState,
    action: String,
    context: String,
    outcome: Option<CheckOutcome>,
) -> TurnContext {
    let repeated_count = state.history().count_repeated_action(&action);
    TurnContext {
        location: state.location().to_owned(),
        action,
        facts: state
            .memory()
            .active()
            .map(|fact| fact.statement().to_owned())
            .collect(),
        inventory: hero_resources(state),
        combat: None,
        context,
        lang: state.content_lang(),
        outcome,
        genre: state.genre().to_owned(),
        repeated_count,
    }
}

/// Инвентарь и известные силы героя для промпта.
pub fn hero_resources(state: &GameState) -> Vec<String> {
    let mut lines: Vec<String> = state
        .inventory()
        .items()
        .iter()
        .map(|item| format!("{} ×{}", item.name(), item.qty()))
        .collect();
    for item in state.inventory().equipment().iter() {
        lines.push(format!("надето: {}", item.name()));
    }
    for item in state.inventory().bag_equipment() {
        lines.push(format!("в сумке: {}", item.name()));
    }
    for power in state.powers().all() {
        lines.push(format!("сила: {}", power.name()));
    }
    lines
}

/// Строка последнего хода для контекста: длинный нарратив обрезаем.
pub fn recent_line(prefix: &str, text: &str) -> String {
    let text: String = text.trim().chars().take(RECENT_LINE_LIMIT).collect();
    if text.is_empty() {
        String::new()
    } else {
        format!("{prefix}{text}")
    }
}

/// Восстанавливает историю при загрузке сейва: поднимает последние ходы в ленту и recent_turns.
pub fn restore_history(
    state: &GameState,
    lang: crate::i18n::Lang,
) -> (crate::app::log::NarrativeLog, Vec<String>) {
    use crate::domain::history::TurnRole;

    let mut log = crate::app::log::NarrativeLog::default();
    log.push_note(crate::i18n::t(lang, crate::i18n::Key::Continue));

    let records = state.history().recent_exchanges(RESTORED_TURNS);
    if !records.is_empty() {
        log.push_note(crate::i18n::t(lang, crate::i18n::Key::EarlierTurns));
        for record in records {
            match record.role() {
                TurnRole::Игрок => log.push_player(record.text()),
                TurnRole::Мастер => {
                    let spans = state
                        .codex()
                        .find_spans(record.text(), &MatchOptions::default());
                    log.push_master(record.text(), spans);
                }
            }
        }
    }

    let mut recent: Vec<String> = records
        .iter()
        .map(|record| recent_line(&format!("{}: ", record.role().label()), record.text()))
        .filter(|line| !line.is_empty())
        .collect();
    if recent.len() > RECENT_LIMIT {
        let extra = recent.len() - RECENT_LIMIT;
        recent.drain(..extra);
    }
    (log, recent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Character, Class, GameState, Inventory};

    fn state() -> GameState {
        let hero = Character::with_base("Кейл", Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
            .expect("валидный герой");
        GameState::new(hero, Inventory::new(60.0))
    }

    #[test]
    fn snapshot_contains_location_and_action() {
        let state = state();
        let ctx = turn_context(&state, "осмотреться".to_owned(), "контекст".to_owned());
        assert_eq!(ctx.location, "Дорога");
        assert_eq!(ctx.action, "осмотреться");
        assert_eq!(ctx.context, "контекст");
    }

    #[test]
    fn snapshot_uses_content_lang_from_state() {
        let state = state();
        let ctx = turn_context(&state, "действие".to_owned(), "".to_owned());
        assert_eq!(ctx.lang, crate::i18n::Lang::Ru);
    }

    #[test]
    fn hero_resources_includes_items_and_powers() {
        let mut state = state();
        state.inventory_mut().add("Хлеб", 2, 0.5).expect("добавлено");
        state
            .powers_mut()
            .add("Сила", None, "Описание", 0)
            .expect("сила");
        let resources = hero_resources(&state);
        assert!(resources.iter().any(|r| r.contains("Хлеб")));
        assert!(resources.iter().any(|r| r.contains("сила: Сила")));
    }

    #[test]
    fn recent_line_truncates_long_text() {
        let long = "а".repeat(500);
        let line = recent_line("префикс: ", &long);
        // Функция обрезает текст до 400 символов, затем добавляет префикс
        // Проверяем количество символов, а не байтов
        assert!(line.chars().count() <= 400 + "префикс: ".chars().count());
    }

    #[test]
    fn recent_line_empty_for_whitespace() {
        assert_eq!(recent_line("префикс: ", "   "), "");
    }

    #[test]
    fn combat_context_includes_scene_facts() {
        let state = state();
        let ctx = combat_context(&state, "факты боя".to_owned());
        assert_eq!(ctx.combat, Some("факты боя".to_owned()));
        assert_eq!(ctx.location, "Дорога");
    }
}