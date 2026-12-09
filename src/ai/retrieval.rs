//! Сборка контекста под бюджет символов (§10.9).
//!
//! Обязательное (герой, локация, активные квесты, последние ходы) попадает
//! всегда; факты сортируются по `pinned`, важности, использованию и свежести
//! и добавляются, пока хватает бюджета. Векторный поиск не нужен.

use uuid::Uuid;

use crate::domain::Chapter;
use crate::domain::GameState;
use crate::domain::journal::QuestStatus;

pub const DEFAULT_BUDGET: usize = 6000;
pub const RECENT_TURNS: usize = 6;
const MIN_BUDGET: usize = 400;
/// Сколько символов сводки главы попадает в промпт.
const CHAPTER_LINE_CHARS: usize = 180;
/// Сколько релевантных глав подтягивать помимо последней.
const RELEVANT_CHAPTERS: usize = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuiltContext {
    pub text: String,
    /// Факты, попавшие в промпт: после успешного запроса движок отметит их.
    pub fact_ids: Vec<Uuid>,
}

pub fn build(state: &GameState, recent: &[String], budget: usize) -> BuiltContext {
    let budget = budget.max(MIN_BUDGET);
    let hero = state.character();
    let time = state.time();

    let mut lines = vec![
        format!(
            "Герой: {}, уровень {}, HP {}/{}, AC {}, опыт {}.",
            hero.name(),
            hero.level(),
            hero.hp(),
            hero.max_hp(),
            hero.ac(),
            hero.xp()
        ),
        format!(
            "Локация: {}. День {}, {:02}:{:02}.",
            state.location(),
            time.day(),
            time.hour(),
            time.minute()
        ),
    ];

    let quests: Vec<_> = state
        .journal()
        .quests()
        .iter()
        .filter(|quest| quest.status() == QuestStatus::Активен)
        .collect();
    if !quests.is_empty() {
        lines.push("Активные квесты:".to_owned());
        for quest in quests {
            let mut line = format!("- {}", quest.title());
            for objective in quest.objectives() {
                line.push_str(&format!(
                    " · {} {}/{}",
                    objective.text(),
                    objective.current(),
                    objective.target()
                ));
            }
            lines.push(line);
        }
    }

    // Хроника: последняя глава всегда, релевантные — по локации и последней реплике.
    let chronicle = state.chronicle();
    let query = recent.last().map(String::as_str).unwrap_or_default();
    let mut chapters: Vec<&Chapter> = Vec::new();
    if let Some(last) = chronicle.last() {
        chapters.push(last);
    }
    for chapter in chronicle.relevant(state.location(), query, RELEVANT_CHAPTERS) {
        if chapters.iter().any(|picked| picked.id() == chapter.id()) {
            continue;
        }
        chapters.push(chapter);
    }
    if !chapters.is_empty() {
        lines.push("Хроника:".to_owned());
        for chapter in chapters {
            lines.push(format!(
                "- [день {}] {}: {}",
                chapter.from().day(),
                chapter.title(),
                clip(chapter.summary(), CHAPTER_LINE_CHARS)
            ));
        }
    }

    if !recent.is_empty() {
        lines.push("Последние ходы:".to_owned());
        let start = recent.len().saturating_sub(RECENT_TURNS);
        for line in &recent[start..] {
            let line = line.trim();
            if !line.is_empty() {
                lines.push(format!("- {line}"));
            }
        }
    }

    let mut text = lines.join("\n");
    let mut fact_ids = Vec::new();

    let mut facts: Vec<_> = state.memory().active().collect();
    facts.sort_by(|left, right| {
        (
            right.pinned(),
            right.importance(),
            right.uses(),
            right.created_at(),
        )
            .cmp(&(
                left.pinned(),
                left.importance(),
                left.uses(),
                left.created_at(),
            ))
    });

    for fact in facts {
        let line = format!("\n[день {}] {}", fact.created_at().day(), fact.statement());
        if text.chars().count() + line.chars().count() > budget {
            continue;
        }
        text.push_str(&line);
        fact_ids.push(fact.id());
    }

    BuiltContext { text, fact_ids }
}

fn clip(text: &str, limit: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= limit {
        return trimmed.to_owned();
    }
    trimmed.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::patch::{QuestSpec, StatePatch};
    use crate::domain::{Character, FactSource, Inventory};

    fn state() -> GameState {
            let hero =
                Character::with_base("Кейл", crate::domain::Class::Warrior, [14, 12, 13, 10, 15, 8], 15)
                    .expect("герой");
        let mut state = GameState::new(hero, Inventory::new(30.0));
        StatePatch {
            quests_add: vec![QuestSpec {
                title: "Найти ключ".to_owned(),
                objectives: Vec::new(),
            }],
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("квест добавлен");
        state
    }

    fn add_fact(state: &mut GameState, key: &str, statement: &str, importance: u8) -> Uuid {
        let at = state.time();
        state
            .memory_mut()
            .record(key, statement, importance, FactSource::Игрок, at)
            .expect("факт записан")
    }

    #[test]
    fn mandatory_parts_are_always_present() {
        let mut state = state();
        add_fact(&mut state, "факт", "Дорн ждёт ответа", 3);
        let built = build(&state, &["Осмотреться".to_owned()], MIN_BUDGET);
        assert!(built.text.contains("Кейл"));
        assert!(built.text.contains("Найти ключ"));
        assert!(built.text.contains("Осмотреться"));
    }

    #[test]
    fn facts_fit_the_budget() {
        let mut state = state();
        for index in 0..50 {
            add_fact(
                &mut state,
                &format!("факт {index}"),
                &format!("Длинное утверждение номер {index} о мире и его делах"),
                3,
            );
        }

        let roomy = build(&state, &[], 20_000);
        assert!(
            roomy.fact_ids.len() > 10,
            "при большом бюджете фактов много"
        );

        let tight = build(&state, &[], MIN_BUDGET);
        assert!(
            tight.text.chars().count() <= MIN_BUDGET,
            "контекст не превышает бюджет"
        );
        assert!(tight.fact_ids.len() < roomy.fact_ids.len());
    }

    #[test]
    fn pinned_and_important_facts_come_first() {
        let mut state = state();
        let pinned = add_fact(&mut state, "закреплённый", "Ключевой факт кампании", 1);
        add_fact(&mut state, "обычный", "Обычный факт", 2);
        state.memory_mut().pin("закреплённый");

        let built = build(&state, &[], 20_000);
        assert_eq!(built.fact_ids.first(), Some(&pinned));
    }

    #[test]
    fn chronicle_reaches_the_master() {
        let mut state = state();
        let note = crate::domain::patch::DiaryNoteSpec {
            kind: crate::domain::DiaryKind::Сюжет,
            title: "Клятва у моста".to_owned(),
            text: "Герой поклялся вернуть меч стражнику".to_owned(),
            importance: 5,
        };
        StatePatch {
            diary_note: Some(note),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("заметка записана");

        let built = build(&state, &["Вернуться к мосту".to_owned()], DEFAULT_BUDGET);
        assert!(built.text.contains("Хроника"));
        assert!(built.text.contains("Клятва у моста"));
    }

    #[test]
    fn context_is_deterministic() {
        let mut state = state();
        add_fact(&mut state, "один", "Первый факт", 4);
        add_fact(&mut state, "два", "Второй факт", 2);
        let first = build(&state, &["Идти".to_owned()], 2000);
        let second = build(&state, &["Идти".to_owned()], 2000);
        assert_eq!(first, second);
    }
}
