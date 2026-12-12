//! Живая проверка Мастера против OpenAI-совместимого сервера.
//!
//! По умолчанию используется Google Gemini (`gemini-3.5-flash-lite`),
//! ключ берётся из `GEMINI_API_KEY` / `GOOGLE_API_KEY` / `AI_GAME_API_KEY`.
//!
//! ```text
//! cargo run --example ai_smoke
//! cargo run --example ai_smoke -- https://generativelanguage.googleapis.com/v1beta gemini-3.5-flash-lite
//! cargo run --example ai_smoke -- http://localhost:1235/v1 deepseek-r1-0528-qwen3-8b
//! ```

use std::sync::Arc;

use ai_game::ai::{
    AiConfig, GEMINI_BASE_URL, GEMINI_MODEL, GameMaster, OpenAiClient, OpenAiMaster, TurnContext,
    WorldRequest, build_context,
};
use ai_game::domain::patch::{QuestSpec, StatePatch};
use ai_game::domain::{Character, Class, GameState, Inventory};
use ai_game::i18n::Lang;

fn main() {
    let base_url = std::env::args()
        .nth(1)
        .unwrap_or_else(|| GEMINI_BASE_URL.to_owned());
    let model = std::env::args()
        .nth(2)
        .unwrap_or_else(|| GEMINI_MODEL.to_owned());
    let api_key = std::env::args()
        .nth(3)
        .or_else(AiConfig::api_key_from_env)
        .unwrap_or_default();

    let config = AiConfig {
        base_url: base_url.clone(),
        api_key: api_key.clone(),
        model: model.clone(),
        temperature: 0.6,
        context_budget_chars: 2000,
    };
    println!("Сервер: {base_url} · модель: {model}");
    if config.is_ready() {
        println!("Ключ: задан");
    } else {
        println!(
            "Ключ: НЕ задан — экспортируйте GEMINI_API_KEY (локальному серверу ключ не нужен)"
        );
    }

    let client = OpenAiClient::new(config.clone()).expect("клиент создаётся");
    let master = OpenAiMaster::new(Arc::new(client), config.clone());

    let request = WorldRequest {
        genre: "тёмное фэнтези".to_owned(),
        era: "средневековье".to_owned(),
        tone: "суровый".to_owned(),
        content_lang: Lang::Ru,
    };

    println!("\n== Генерация мира ==");
    match master.new_world(&request) {
        Ok(draft) => {
            println!("Мир: {} — {}", draft.name, draft.premise);
            println!(
                "Локация: {} · герой: {} · NPC: {} · квестов: {}",
                draft.location,
                draft.hero_name,
                draft.npcs.len(),
                draft.quests.len()
            );
        }
        Err(error) => {
            println!("ОШИБКА мира: {error}");
            return;
        }
    }

    println!("\n== Ход ==");
        let hero = Character::with_base(
        "Кейл из Тарна",
        Class::Warrior,
        [14, 12, 13, 10, 15, 8],
        15,
    )
    .expect("герой валиден");
    let mut state = GameState::new(hero, Inventory::new(60.0)).with_seed(3);
    StatePatch {
        quests_add: vec![QuestSpec {
            title: "Найти ключ".to_owned(),
            objectives: Vec::new(),
        }],
        ..StatePatch::default()
    }
    .apply(&mut state)
    .expect("стартовый квест валиден");

    let built = build_context(
        &state,
        &["Осмотреться".to_owned()],
        config.context_budget_chars,
    );
    let context = TurnContext {
        location: state.location().to_owned(),
        action: "Осмотреть таверну и расспросить трактирщика Дорна о ключе".to_owned(),
        facts: state
            .memory()
            .active()
            .map(|fact| fact.statement().to_owned())
            .collect(),
        inventory: state
            .inventory()
            .items()
            .iter()
            .map(|item| format!("{} ×{}", item.name(), item.qty()))
            .collect(),
        combat: None,
        context: built.text,
        lang: Lang::Ru,
        outcome: None,
        genre: state.genre().to_owned(),
        repeated_count: 0,
    };

    match master.take_turn(&context) {
        Ok(reply) => {
            println!("Нарратив:\n{}\n", reply.narrative);
            println!("Подсказки: {:?}", reply.suggested_actions);
            for request in &reply.dice_requests {
                println!(
                    "Проверка: {} · {:?} · DC {}",
                    request.reason, request.ability, request.dc
                );
            }
            match reply.patch {
                Some(patch) => {
                    println!(
                        "Патч: hp={:?} gold={:?} xp={:?} время={:?} локация={:?} предметов={} NPC={} квестов={} фактов={}",
                        patch.hp_delta,
                        patch.gold_delta,
                        patch.xp_delta,
                        patch.time_advance_minutes,
                        patch.location,
                        patch.add_items.len(),
                        patch.add_npcs.len(),
                        patch.quests_add.len(),
                        patch.memory_add.len()
                    );
                    match state.apply(patch) {
                        Ok(events) => println!("Патч применён, событий: {}", events.len()),
                        Err(rejects) => println!("Патч отклонён: {rejects:?}"),
                    }
                    println!(
                        "После хода: HP {}/{}, золото {}, локация {}",
                        state.character().hp(),
                        state.character().max_hp(),
                        state.inventory().gold(),
                        state.location()
                    );
                }
                None => println!("Патча нет — только нарратив."),
            }
        }
        Err(error) => println!("ОШИБКА хода: {error}"),
    }
}
