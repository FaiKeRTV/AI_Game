//! Демо фазы 1: кампания без GUI и без сети.
//!
//! Создаёт героя, применяет 20 патчей, сохраняет, загружает и печатает
//! дневник с фактами. Второй прогон даёт тот же результат.

use ai_game::domain::journal::QuestStatus;
use ai_game::domain::patch::{
    FactSpec, ItemSpec, NpcSpec, ObjectiveProgress, ObjectiveSpec, QuestSpec, QuestUpdate,
    StatePatch,
};
use ai_game::domain::{Character, Class, GameState, Inventory};
use ai_game::persistence::{InMemorySaveRepository, SaveRepository, SlotId};
use ai_game::rules::Rng;

fn main() -> anyhow::Result<()> {
        let hero =
        Character::with_base("Кейл из Тарна", Class::Warrior, [14, 12, 13, 10, 15, 8], 15)?;
    let mut state = GameState::new(hero, Inventory::new(60.0)).with_seed(7);

    for step in 0..20 {
        let roll = state.rng_mut().roll_d20();
        let patch = scripted_patch(step, roll);
        state
            .apply(patch)
            .map_err(|rejects| anyhow::anyhow!("патч отклонён на шаге {step}: {rejects:?}"))?;
    }

    let repo = InMemorySaveRepository::new();
    repo.save(SlotId(1), &state)?;
    let loaded = repo.load(SlotId(1))?;
    assert_eq!(loaded, state, "сейв должен быть эквивалентен состоянию");

    println!(
        "День {} · {} · HP {}/{} · золото {}",
        loaded.time().day(),
        loaded.location(),
        loaded.character().hp(),
        loaded.character().max_hp(),
        loaded.inventory().gold()
    );
    println!("Квесты: {}", loaded.journal().quests().len());
    println!("Дневник:");
    for entry in loaded.diary().entries() {
        println!(
            "  [{}] {} — {}",
            entry.at().day(),
            entry.title(),
            entry.text()
        );
    }
    println!("Факты мира:");
    for fact in loaded.memory().facts() {
        println!("  ({}) {}", fact.importance(), fact.statement());
    }
    println!("Кодекс:");
    for entry in loaded.codex().entries() {
        println!("  {} · упоминаний {}", entry.title(), entry.mentions());
    }

    Ok(())
}

fn scripted_patch(step: u64, roll: u8) -> StatePatch {
    match step {
        0 => StatePatch {
            location: Some("Таверна «Ключ»".to_owned()),
            add_npcs: vec![NpcSpec {
                name: "Дорн".to_owned(),
                role: "трактирщик".to_owned(),
                ..NpcSpec::default()
            }],
            quests_add: vec![QuestSpec {
                title: "Найти ключ".to_owned(),
                objectives: vec![ObjectiveSpec {
                    text: "Обыскать подвал".to_owned(),
                    target: 1,
                }],
            }],
            gold_delta: Some(5),
            ..StatePatch::default()
        },
        1 => StatePatch {
            add_items: vec![ItemSpec {
                name: "Хлеб".to_owned(),
                qty: 2,
                weight: 0.5,
                description: "Свежая краюха.".to_owned(),
            }],
            ..StatePatch::default()
        },
        2 => StatePatch {
            time_advance_minutes: Some(30),
            ..StatePatch::default()
        },
        3 => StatePatch {
            hp_delta: Some(-3),
            ..StatePatch::default()
        },
        4 => StatePatch {
            xp_delta: Some(120),
            ..StatePatch::default()
        },
        5 => StatePatch {
            quests_update: vec![QuestUpdate {
                title: "Найти ключ".to_owned(),
                status: Some(QuestStatus::Завершён),
                objectives: vec![ObjectiveProgress {
                    text: "Обыскать подвал".to_owned(),
                    current: 1,
                }],
            }],
            ..StatePatch::default()
        },
        6 => StatePatch {
            memory_add: vec![FactSpec {
                key: "найден_ключ".to_owned(),
                statement: "Игрок нашёл ржавый ключ в подвале таверны".to_owned(),
                importance: 4,
            }],
            ..StatePatch::default()
        },
        _ => match step % 3 {
            0 => StatePatch {
                time_advance_minutes: Some(u64::from(roll) * 5),
                ..StatePatch::default()
            },
            1 => StatePatch {
                gold_delta: Some(1),
                ..StatePatch::default()
            },
            _ => StatePatch {
                memory_add: vec![FactSpec {
                    key: format!("слух_{step}"),
                    statement: format!("Слух номер {step} обошёл таверну"),
                    importance: 1,
                }],
                ..StatePatch::default()
            },
        },
    }
}
