//! Демо текстового боя без GUI и без сети.
//!
//! Обе стороны действуют по простой тактике, движок сам считает проверки,
//! модификаторы, урон и исход. Повторный запуск с тем же сидом даёт тот же бой.

use ai_game::domain::combat::{ActionProposal, DamageKind, Material, Range, Tag};
use ai_game::domain::patch::{CombatSetup, EnemySpec, StatePatch};
use ai_game::domain::{Character, Class, GameState, Inventory};
use ai_game::rules::combat::enemy;

fn main() -> anyhow::Result<()> {
    let hero =
        Character::with_base("Кейл из Тарна", Class::Warrior, [14, 12, 13, 10, 15, 8], 45, 15)?;
    let mut state = GameState::new(hero, Inventory::new(30.0)).with_seed(11);

    let setup = StatePatch {
        start_combat: Some(CombatSetup {
            enemies: vec![
                EnemySpec {
                    name: "Деревянный голем".to_owned(),
                    hp: 12,
                    level: 2,
                    damage: Some("1d8".to_owned()),
                    tags: vec![
                        Tag::material(Material::Дерево),
                        Tag::vulnerable(DamageKind::Огонь, 5),
                    ],
                    range: Range::Близко,
                    ..EnemySpec::default()
                },
                EnemySpec {
                    name: "Гоблин-разведчик".to_owned(),
                    hp: 7,
                    damage: Some("1d6".to_owned()),
                    range: Range::Близко,
                    ..EnemySpec::default()
                },
            ],
            ..CombatSetup::default()
        }),
        ..StatePatch::default()
    };

    state
        .apply(setup)
        .map_err(|rejects| anyhow::anyhow!("бой не начался: {rejects:?}"))?;

    println!("Бой начался. Сцена:");
    if let Some(encounter) = state.encounter() {
        println!(
            "  {} · {} · {}",
            encounter.scene().location,
            encounter.scene().lighting.label(),
            encounter.scene().terrain.label()
        );
        for combatant in encounter.combatants() {
            println!(
                "  {} · {} HP · {} · теги: {:?}",
                combatant.name(),
                combatant.hp(),
                combatant.range().label(),
                combatant.tags()
            );
        }
    }

    for _ in 0..200 {
        let Some(encounter) = state.encounter() else {
            break;
        };
        if encounter.is_finished() {
            break;
        }
        let Some(actor) = encounter.current().map(|combatant| combatant.id()) else {
            break;
        };
        let name = encounter
            .combatant(actor)
            .map(|combatant| combatant.name().to_owned())
            .unwrap_or_default();
        let proposal = if encounter.action_used() {
            ActionProposal::end_turn(actor)
        } else {
            enemy::decide(encounter, actor)
        };
        println!(
            "Раунд {} · {} · {}",
            encounter.round(),
            name,
            proposal.kind.label()
        );

        let step = StatePatch {
            combat_proposal: Some(proposal),
            ..StatePatch::default()
        };
        state
            .apply(step)
            .map_err(|rejects| anyhow::anyhow!("ход отклонён: {rejects:?}"))?;
    }

    if let Some(encounter) = state.encounter() {
        for event in encounter.log() {
            println!("  {event:?}");
        }
    }

    println!(
        "Итог: {:?} · опыт {} · HP {}/{}",
        state.encounter().and_then(|encounter| encounter.outcome()),
        state.character().xp(),
        state.character().hp(),
        state.character().max_hp()
    );
    for entry in state.diary().entries() {
        println!("Дневник: {} — {}", entry.title(), entry.text());
    }

    Ok(())
}
