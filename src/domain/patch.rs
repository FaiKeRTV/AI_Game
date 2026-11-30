//! Патч состояния — объект-команда: сам проверяет легальность и применяет себя.
//!
//! `apply` работает на клоне состояния: любая отклонённая операция отменяет
//! весь блок, поэтому атомарность не требует отдельной симуляции.

use std::collections::HashSet;

use uuid::Uuid;

use super::character::Ability;
use super::codex::CodexKind;
use super::combat::grid::{MAX_HEIGHT, MAX_WIDTH};
use super::combat::{
    CombatError, CombatIntent, Combatant, DEFAULT_SPEED, Encounter, Grid, Outcome, Pos, Side,
    Terrain,
};
use super::diary::DiaryKind;
use super::events::SystemEvent;
use super::journal::{Attitude, QuestStatus};
use super::memory::FactSource;
use super::state::GameState;
use crate::rules::Dice;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ItemSpec {
    pub name: String,
    #[serde(default = "one_u32")]
    pub qty: u32,
    #[serde(default)]
    pub weight: f32,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NpcSpec {
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub attitude: Attitude,
    #[serde(default)]
    pub location: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObjectiveSpec {
    pub text: String,
    #[serde(default = "one_u32")]
    pub target: u32,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct QuestSpec {
    pub title: String,
    #[serde(default)]
    pub objectives: Vec<ObjectiveSpec>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObjectiveProgress {
    pub text: String,
    #[serde(default)]
    pub current: u32,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct QuestUpdate {
    pub title: String,
    #[serde(default)]
    pub status: Option<QuestStatus>,
    #[serde(default)]
    pub objectives: Vec<ObjectiveProgress>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FactSpec {
    pub key: String,
    pub statement: String,
    #[serde(default = "three_u8")]
    pub importance: u8,
}

const fn one_u32() -> u32 {
    1
}

const fn three_u8() -> u8 {
    3
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnemySpec {
    pub name: String,
    #[serde(default = "default_enemy_hp")]
    pub hp: i16,
    #[serde(default = "default_enemy_ac")]
    pub ac: u8,
    #[serde(default)]
    pub attack_bonus: i8,
    #[serde(default)]
    pub damage: Option<String>,
    #[serde(default = "default_enemy_speed")]
    pub speed: u8,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CombatSetup {
    #[serde(default = "default_arena_width")]
    pub width: u16,
    #[serde(default = "default_arena_height")]
    pub height: u16,
    #[serde(default)]
    pub enemies: Vec<EnemySpec>,
    #[serde(default)]
    pub walls: Vec<Pos>,
}

const fn default_enemy_hp() -> i16 {
    7
}

const fn default_enemy_ac() -> u8 {
    12
}

const fn default_enemy_speed() -> u8 {
    DEFAULT_SPEED
}

const fn default_arena_width() -> u16 {
    8
}

const fn default_arena_height() -> u16 {
    6
}

/// Короткая запись дневника, которую предлагает Мастер (§2).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DiaryNoteSpec {
    #[serde(default = "default_diary_kind")]
    pub kind: DiaryKind,
    pub title: String,
    #[serde(default)]
    pub text: String,
}

fn default_diary_kind() -> DiaryKind {
    DiaryKind::Сюжет
}

impl Default for DiaryNoteSpec {
    fn default() -> Self {
        Self {
            kind: default_diary_kind(),
            title: String::new(),
            text: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StatePatch {
    pub hp_delta: Option<i16>,
    pub gold_delta: Option<i64>,
    pub xp_delta: Option<u32>,
    pub time_advance_minutes: Option<u64>,
    pub location: Option<String>,
    pub add_items: Vec<ItemSpec>,
    pub remove_items: Vec<ItemSpec>,
    pub add_npcs: Vec<NpcSpec>,
    pub quests_add: Vec<QuestSpec>,
    pub quests_update: Vec<QuestUpdate>,
    pub memory_add: Vec<FactSpec>,
    pub diary_note: Option<DiaryNoteSpec>,
    pub start_combat: Option<CombatSetup>,
    pub combat_intent: Option<CombatIntent>,
    /// Отыграть очередь врагов по фолбэку: движок сам делает их ходы.
    pub combat_auto: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PatchReject {
    #[error("золото: {0}")]
    Gold(String),
    #[error("предмет: {0}")]
    Item(String),
    #[error("журнал: {0}")]
    Journal(String),
    #[error("память: {0}")]
    Memory(String),
    #[error("бой: {0}")]
    Combat(String),
    #[error("локация не может быть пустой")]
    EmptyLocation,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppliedPatch {
    pub events: Vec<SystemEvent>,
}

/// Максимум игрового времени за один ход.
pub const MAX_TIME_ADVANCE: u64 = 1440;

impl StatePatch {
    /// Проверяет патч, не трогая исходное состояние.
    pub fn validate(&self, state: &GameState) -> Result<(), Vec<PatchReject>> {
        self.clone().apply_to(&mut state.clone()).map(|_| ())
    }

    /// Применяет патч атомарно: либо всё, либо ничего.
    pub fn apply(self, state: &mut GameState) -> Result<AppliedPatch, Vec<PatchReject>> {
        let mut draft = state.clone();
        let applied = self.apply_to(&mut draft)?;
        *state = draft;
        Ok(applied)
    }

    fn apply_to(self, state: &mut GameState) -> Result<AppliedPatch, Vec<PatchReject>> {
        let mut events = Vec::new();
        let mut rejects = Vec::new();

        // Завершённый бой уже показан игроку: следующий патч его убирает.
        if state.encounter().is_some_and(Encounter::is_finished) {
            state.take_encounter();
        }

        if let Some(delta) = self.hp_delta {
            if delta < 0 {
                state.character_mut().take_damage(delta.unsigned_abs());
            } else {
                state.character_mut().heal(delta as u16);
            }
        }

        if let Some(minutes) = self.time_advance_minutes {
            let minutes = minutes.min(MAX_TIME_ADVANCE);
            state.advance_time(minutes);
            events.push(SystemEvent::TimeAdvanced { minutes });
        }

        if let Some(delta) = self.gold_delta {
            let inventory = state.inventory_mut();
            if delta < 0 {
                match inventory.pay(delta.saturating_abs()) {
                    Ok(()) => events.push(SystemEvent::GoldChanged { delta }),
                    Err(error) => rejects.push(PatchReject::Gold(error.to_string())),
                }
            } else if delta > 0 {
                inventory.earn(delta);
                events.push(SystemEvent::GoldChanged { delta });
            }
        }

        for item in self.add_items {
            match state
                .inventory_mut()
                .add(item.name.clone(), item.qty, item.weight)
            {
                Ok(()) => events.push(SystemEvent::ItemAdded {
                    name: item.name,
                    qty: item.qty,
                }),
                Err(error) => rejects.push(PatchReject::Item(error.to_string())),
            }
        }

        for item in self.remove_items {
            match state.inventory_mut().remove(&item.name, item.qty) {
                Ok(()) => events.push(SystemEvent::ItemRemoved {
                    name: item.name,
                    qty: item.qty,
                }),
                Err(error) => rejects.push(PatchReject::Item(error.to_string())),
            }
        }

        if let Some(location) = self.location {
            let location = location.trim();
            if location.is_empty() {
                rejects.push(PatchReject::EmptyLocation);
            } else {
                state.set_location(location);
                events.push(SystemEvent::MovedTo {
                    location: location.to_owned(),
                });
                let at = state.time();
                state.diary_mut().push(
                    at,
                    DiaryKind::Путешествие,
                    "Переход",
                    location,
                    Some(location),
                    true,
                );
            }
        }

        for npc in self.add_npcs {
            let location = state.location().to_owned();
            match state.journal_mut().meet_npc(
                &npc.name,
                &npc.role,
                npc.attitude,
                npc.location.as_deref().or(Some(location.as_str())),
            ) {
                Ok(_) => {
                    events.push(SystemEvent::NpcMet {
                        name: npc.name.clone(),
                    });
                    let at = state.time();
                    let codex = state.codex_mut();
                    let _ = codex.add_entry(CodexKind::Npc, &npc.name, &npc.role, "");
                    let _ = codex.reveal(&npc.name, at, Some(&location));
                }
                Err(error) => rejects.push(PatchReject::Journal(error.to_string())),
            }
        }

        for quest in self.quests_add {
            let objectives: Vec<(String, u32)> = quest
                .objectives
                .iter()
                .map(|objective| (objective.text.clone(), objective.target))
                .collect();
            match state.journal_mut().accept_quest(&quest.title, objectives) {
                Ok(_) => {
                    events.push(SystemEvent::QuestAccepted {
                        title: quest.title.clone(),
                    });
                    let at = state.time();
                    let location = state.location().to_owned();
                    state.diary_mut().push(
                        at,
                        DiaryKind::Задание,
                        &quest.title,
                        "",
                        Some(&location),
                        true,
                    );
                }
                Err(error) => rejects.push(PatchReject::Journal(error.to_string())),
            }
        }

        for update in self.quests_update {
            if let Some(status) = update.status {
                match state
                    .journal_mut()
                    .update_quest_status(&update.title, status)
                {
                    Ok(()) => {
                        events.push(SystemEvent::QuestUpdated {
                            title: update.title.clone(),
                            status,
                        });
                        if status.is_terminal() {
                            let location = state.location().to_owned();
                            let at = state.time();
                            state.diary_mut().push(
                                at,
                                DiaryKind::Задание,
                                &update.title,
                                "",
                                Some(&location),
                                true,
                            );
                        }
                    }
                    Err(error) => rejects.push(PatchReject::Journal(error.to_string())),
                }
            }
            for objective in update.objectives {
                if let Err(error) = state.journal_mut().update_objective(
                    &update.title,
                    &objective.text,
                    objective.current,
                ) {
                    rejects.push(PatchReject::Journal(error.to_string()));
                }
            }
        }

        if let Some(xp) = self.xp_delta
            && let Some(level) = state.character_mut().gain_xp(xp)
        {
            events.push(SystemEvent::LevelUp { level });
            let location = state.location().to_owned();
            let at = state.time();
            state.diary_mut().push(
                at,
                DiaryKind::Системное,
                "Уровень",
                &format!("Уровень {level}"),
                Some(&location),
                true,
            );
        }

        if let Some(note) = self.diary_note {
            let at = state.time();
            let location = state.location().to_owned();
            let title = note.title.clone();
            state.diary_mut().push(
                at,
                note.kind,
                &note.title,
                &note.text,
                Some(&location),
                false,
            );
            events.push(SystemEvent::DiaryEntry { title });
        }

        for fact in self.memory_add {
            let at = state.time();
            match state.memory_mut().record(
                &fact.key,
                &fact.statement,
                fact.importance,
                FactSource::ИИ,
                at,
            ) {
                Ok(_) => events.push(SystemEvent::FactRecorded { key: fact.key }),
                Err(error) => rejects.push(PatchReject::Memory(error.to_string())),
            }
        }

        if let Some(setup) = self.start_combat {
            if state.encounter().is_some() {
                rejects.push(PatchReject::Combat("бой уже идёт".to_owned()));
            } else if setup.enemies.is_empty() {
                rejects.push(PatchReject::Combat("в бою нет врагов".to_owned()));
            } else {
                let enemy_count = u8::try_from(setup.enemies.len()).unwrap_or(u8::MAX);
                match build_encounter(state, &setup) {
                    Ok(encounter) => {
                        state.set_encounter(encounter);
                        events.push(SystemEvent::CombatStarted {
                            enemies: enemy_count,
                        });
                        let location = state.location().to_owned();
                        let at = state.time();
                        state.diary_mut().push(
                            at,
                            DiaryKind::Бой,
                            "Бой",
                            "Бой начался",
                            Some(&location),
                            true,
                        );
                    }
                    Err(error) => rejects.push(PatchReject::Combat(error.to_string())),
                }
            }
        }

        if let Some(intent) = self.combat_intent {
            match state.take_encounter() {
                None => rejects.push(PatchReject::Combat("бой не идёт".to_owned())),
                Some(mut encounter) => {
                    let result = {
                        let rng = state.rng_mut();
                        encounter.execute(intent, &mut *rng)
                    };

                    match result {
                        Ok(_) => settle_encounter(state, encounter, &mut events),
                        Err(reject) => {
                            state.set_encounter(encounter);
                            rejects.push(PatchReject::Combat(reject.to_string()));
                        }
                    }
                }
            }
        }

        if self.combat_auto
            && let Some(mut encounter) = state.take_encounter()
        {
            let mut steps = 0u16;
            while !encounter.is_finished()
                && encounter.current().is_some_and(|c| c.side() == Side::Враг)
                && steps < MAX_AUTO_STEPS
            {
                steps += 1;
                let turn = {
                    let rng = state.rng_mut();
                    encounter.auto_turn(&mut *rng)
                };
                if let Err(reject) = turn {
                    rejects.push(PatchReject::Combat(reject.to_string()));
                    break;
                }

                // Фолбэк может не завершить ход сам — двигаем очередь вручную.
                if !encounter.is_finished()
                    && let Some(actor) = encounter.current().map(Combatant::id)
                {
                    let rng = state.rng_mut();
                    if let Err(reject) = encounter.execute(CombatIntent::end_turn(actor), &mut *rng)
                    {
                        rejects.push(PatchReject::Combat(reject.to_string()));
                        break;
                    }
                }
            }
            settle_encounter(state, encounter, &mut events);
        }

        if rejects.is_empty() {
            Ok(AppliedPatch { events })
        } else {
            Err(rejects)
        }
    }
}

/// Сколько ходов врагов отыграть за один патч, чтобы не зациклиться.
const MAX_AUTO_STEPS: u16 = 64;

/// Закрывает бой: опыт, дневник и событие; завершённый `Encounter` остаётся
/// в состоянии, чтобы UI показал итог и боевой лог.
fn settle_encounter(state: &mut GameState, encounter: Encounter, events: &mut Vec<SystemEvent>) {
    if let Some(outcome) = encounter.outcome() {
        let rounds = encounter.round();
        let enemy_count = encounter
            .combatants()
            .iter()
            .filter(|combatant| combatant.side() == Side::Враг)
            .count();
        let location = state.location().to_owned();
        let at = state.time();
        match outcome {
            Outcome::Победа => {
                let xp = 25 * u32::try_from(enemy_count).unwrap_or(0);
                if let Some(level) = state.character_mut().gain_xp(xp) {
                    events.push(SystemEvent::LevelUp { level });
                }
                state
                    .diary_mut()
                    .push(at, DiaryKind::Бой, "Бой", "Победа", Some(&location), true);
            }
            Outcome::Поражение => {
                state.diary_mut().push(
                    at,
                    DiaryKind::Бой,
                    "Бой",
                    "Поражение",
                    Some(&location),
                    true,
                );
            }
        }
        events.push(SystemEvent::CombatEnded { rounds, outcome });
    }
    state.set_encounter(encounter);
}

fn build_encounter(state: &mut GameState, setup: &CombatSetup) -> Result<Encounter, CombatError> {
    let hero = state.character().clone();
    let width = setup.width.clamp(3, MAX_WIDTH);
    let height = setup.height.clamp(3, MAX_HEIGHT);
    let mut grid = Grid::arena(width, height)?;
    for wall in &setup.walls {
        if grid.contains(*wall) {
            grid.set(*wall, Terrain::Стена)?;
        }
    }

    let cells = grid.passable_cells();
    let mut used = HashSet::new();
    let player_pos = *cells.first().ok_or(CombatError::BadPosition {
        pos: Pos::new(0, 0),
    })?;
    used.insert(player_pos);

    let dexterity = hero.modifier(Ability::Dexterity);
    let strength = hero.modifier(Ability::Strength);
    let max_hp = i16::try_from(hero.max_hp()).unwrap_or(i16::MAX);
    let player = Combatant::new(
        Uuid::from_u128(1),
        hero.name(),
        Side::Игрок,
        max_hp,
        hero.ac(),
        strength.max(dexterity),
        Dice::new(1, 8, strength)?,
        DEFAULT_SPEED,
        player_pos,
    )
    .with_initiative_bonus(dexterity)
    .with_hp(i16::try_from(hero.hp()).unwrap_or(0));

    let mut combatants = vec![player];
    for (index, enemy) in setup.enemies.iter().enumerate() {
        let pos = *cells.iter().rev().find(|pos| !used.contains(pos)).ok_or(
            CombatError::BadPosition {
                pos: Pos::new(0, 0),
            },
        )?;
        used.insert(pos);

        let damage = match enemy.damage.as_deref() {
            Some(text) => Dice::parse(text)?,
            None => Dice::default(),
        };
        combatants.push(Combatant::new(
            Uuid::from_u128(100 + index as u128),
            enemy.name.clone(),
            Side::Враг,
            enemy.hp,
            enemy.ac,
            enemy.attack_bonus,
            damage,
            enemy.speed,
            pos,
        ));
    }

    let rng = state.rng_mut();
    Encounter::new(grid, combatants, &mut *rng)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::character::Character;
    use crate::domain::inventory::Inventory;
    use crate::domain::journal::JournalError;

    fn state() -> GameState {
        let hero = Character::new("Кейл", [14, 12, 13, 10, 15, 8], 45, 15).expect("валидный герой");
        GameState::new(hero, Inventory::new(20.0)).with_seed(3)
    }

    #[test]
    fn combat_starts_and_resolves_through_patch() {
        let mut state = state();
        let started = StatePatch {
            start_combat: Some(CombatSetup {
                width: 8,
                height: 5,
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    hp: 1,
                    ..EnemySpec::default()
                }],
                walls: Vec::new(),
            }),
            ..StatePatch::default()
        };
        let applied = started.apply(&mut state).expect("бой начался");
        assert!(
            applied
                .events
                .iter()
                .any(|event| matches!(event, SystemEvent::CombatStarted { enemies: 1 }))
        );
        assert!(state.encounter().is_some());

        for _ in 0..60 {
            let Some(encounter) = state.encounter() else {
                break;
            };
            if encounter.is_finished() {
                break;
            }
            let Some(actor) = encounter.current().map(|combatant| combatant.id()) else {
                break;
            };
            let intent = crate::rules::combat::ai_fallback::decide(encounter, actor);
            let step = StatePatch {
                combat_intent: Some(intent),
                ..StatePatch::default()
            };
            step.apply(&mut state).expect("намерение легально");
        }

        let encounter = state.encounter().expect("завершённый бой остаётся для UI");
        assert!(encounter.is_finished(), "бой должен завершиться");
        assert_eq!(encounter.outcome(), Some(Outcome::Победа));
        assert!(
            state
                .diary()
                .entries()
                .iter()
                .any(|entry| entry.title() == "Бой" && entry.text() == "Победа")
        );

        // Следующий патч убирает завершённый бой из состояния.
        StatePatch::default()
            .apply(&mut state)
            .expect("пустой патч валиден");
        assert!(state.encounter().is_none(), "бой убирается после показа");
    }

    #[test]
    fn combat_auto_plays_enemy_turns() {
        let mut state = state();
        StatePatch {
            start_combat: Some(CombatSetup {
                width: 8,
                height: 5,
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    hp: 1,
                    ..EnemySpec::default()
                }],
                walls: Vec::new(),
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("бой начался");

        // Один патч отыгрывает очередь врагов до хода игрока или до исхода.
        StatePatch {
            combat_auto: true,
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("ход врагов легален");

        let encounter = state.encounter().expect("бой на месте");
        let current = encounter.current().map(|c| c.side());
        assert!(
            encounter.is_finished() || current == Some(Side::Игрок),
            "после автобоя очередь возвращается игроку"
        );
    }

    #[test]
    fn damage_and_time_are_applied() {
        let mut state = state();
        let patch = StatePatch {
            hp_delta: Some(-10),
            time_advance_minutes: Some(30),
            ..StatePatch::default()
        };
        let applied = patch.apply(&mut state).expect("патч валиден");
        assert_eq!(state.character().hp(), 35);
        assert_eq!(state.time().minutes(), 480 + 30);
        assert!(
            applied
                .events
                .contains(&SystemEvent::TimeAdvanced { minutes: 30 })
        );
    }

    #[test]
    fn time_is_clamped_to_one_day() {
        let mut state = state();
        let patch = StatePatch {
            time_advance_minutes: Some(10_000),
            ..StatePatch::default()
        };
        patch.apply(&mut state).expect("патч валиден");
        assert_eq!(state.time().minutes(), 480 + MAX_TIME_ADVANCE);
    }

    #[test]
    fn invalid_gold_rejects_whole_patch() {
        let mut state = state();
        let before = state.clone();
        let patch = StatePatch {
            gold_delta: Some(-100),
            hp_delta: Some(-5),
            ..StatePatch::default()
        };
        let rejects = patch.apply(&mut state).expect_err("золота не хватает");
        assert!(matches!(rejects[0], PatchReject::Gold(_)));
        assert_eq!(state, before, "состояние не должно измениться");
    }

    #[test]
    fn quest_and_npc_are_recorded() {
        let mut state = state();
        let patch = StatePatch {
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
            ..StatePatch::default()
        };
        patch.apply(&mut state).expect("патч валиден");

        assert!(state.journal().npc("Дорн").is_some());
        assert!(state.codex().entry("Дорн").is_some());
        assert!(state.codex().entry("Дорн").expect("запись").revealed());
        assert_eq!(state.journal().quests().len(), 1);
        assert!(!state.diary().is_empty());
    }

    #[test]
    fn illegal_quest_transition_rejects_patch() {
        let mut state = state();
        let patch = StatePatch {
            quests_update: vec![QuestUpdate {
                title: "Нет такого".to_owned(),
                status: Some(QuestStatus::Завершён),
                objectives: vec![],
            }],
            ..StatePatch::default()
        };
        let rejects = patch.apply(&mut state).expect_err("квеста нет");
        assert!(matches!(rejects[0], PatchReject::Journal(_)));
        assert!(matches!(
            JournalError::QuestNotFound("Нет такого".to_owned()),
            JournalError::QuestNotFound(_)
        ));
    }

    #[test]
    fn validate_does_not_mutate_state() {
        let state = state();
        let patch = StatePatch {
            hp_delta: Some(-5),
            ..StatePatch::default()
        };
        patch.validate(&state).expect("патч валиден");
        assert_eq!(state.character().hp(), 45);
    }

    #[test]
    fn memory_facts_are_recorded() {
        let mut state = state();
        let patch = StatePatch {
            memory_add: vec![FactSpec {
                key: "найден_ключ".to_owned(),
                statement: "Игрок нашёл ключ в подвале".to_owned(),
                importance: 4,
            }],
            ..StatePatch::default()
        };
        patch.apply(&mut state).expect("патч валиден");
        assert_eq!(
            state
                .memory()
                .find("найден_ключ")
                .expect("факт")
                .statement(),
            "Игрок нашёл ключ в подвале"
        );
    }
}
