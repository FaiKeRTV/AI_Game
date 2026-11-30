//! Демо фазы 2: бой на сетке без GUI и без сети.
//!
//! Обе стороны ходят по фолбэку, движок сам считает инициативу, попадания,
//! урон и исход. Повторный запуск с тем же сидом даёт тот же бой.

use ai_game::domain::patch::{CombatSetup, EnemySpec, StatePatch};
use ai_game::domain::{Character, GameState, Inventory};
use ai_game::rules::combat::ai_fallback;

fn main() -> anyhow::Result<()> {
    let hero = Character::new("Кейл из Тарна", [14, 12, 13, 10, 15, 8], 45, 15)?;
    let mut state = GameState::new(hero, Inventory::new(30.0)).with_seed(11);

    let setup = StatePatch {
        start_combat: Some(CombatSetup {
            width: 10,
            height: 6,
            enemies: vec![
                EnemySpec {
                    name: "Гоблин-разведчик".to_owned(),
                    hp: 7,
                    ac: 12,
                    attack_bonus: 2,
                    damage: Some("1d6".to_owned()),
                    speed: 6,
                },
                EnemySpec {
                    name: "Гоблин-лучник".to_owned(),
                    ..EnemySpec::default()
                },
            ],
            walls: Vec::new(),
        }),
        ..StatePatch::default()
    };

    state
        .apply(setup)
        .map_err(|rejects| anyhow::anyhow!("бой не начался: {rejects:?}"))?;

    println!("Бой начался. Порядок ходов:");
    if let Some(encounter) = state.encounter() {
        for id in encounter.order() {
            if let Some(combatant) = encounter.combatant(*id) {
                println!(
                    "  {} · инициатива {} · {}/{} HP",
                    combatant.name(),
                    combatant.initiative(),
                    combatant.hp(),
                    combatant.max_hp()
                );
            }
        }
    }

    for _ in 0..200 {
        let Some(encounter) = state.encounter() else {
            break;
        };
        let Some(actor) = encounter.current().map(|combatant| combatant.id()) else {
            break;
        };
        let name = encounter
            .combatant(actor)
            .map(|combatant| combatant.name().to_owned())
            .unwrap_or_default();
        let intent = ai_fallback::decide(encounter, actor);
        println!(
            "Раунд {} · {} · {:?}",
            encounter.round(),
            name,
            intent.action
        );

        let step = StatePatch {
            combat_intent: Some(intent),
            ..StatePatch::default()
        };
        state
            .apply(step)
            .map_err(|rejects| anyhow::anyhow!("ход отклонён: {rejects:?}"))?;
    }

    println!(
        "Итог: {} · опыт {} · HP {}/{}",
        if state.encounter().is_none() {
            "бой завершён"
        } else {
            "бой прерван"
        },
        state.character().xp(),
        state.character().hp(),
        state.character().max_hp()
    );
    for entry in state.diary().entries() {
        println!("Дневник: {} — {}", entry.title(), entry.text());
    }

    Ok(())
}
