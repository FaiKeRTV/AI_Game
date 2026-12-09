//! Патч состояния — объект-команда: сам проверяет легальность и применяет себя.
//!
//! `apply` работает на клоне состояния: любая отклонённая операция отменяет
//! весь блок, поэтому атомарность не требует отдельной симуляции.

use uuid::Uuid;

use super::character::Ability;
use super::class::Class;
use super::codex::CodexKind;
use super::combat::{
    ActionProposal, AvailableResources, CombatError, Combatant, DamageKind, Encounter, Outcome,
    Range, ResourcePower, SceneFacts, Side, Tag,
};
use super::diary::DiaryKind;
use super::equipment::{EquipItem, EquipmentError, Rarity, Slot, StatModifier, slot_from_name};
use super::events::SystemEvent;
use super::journal::{Attitude, NpcStatus, QuestStatus};
use super::memory::FactSource;
use super::state::GameState;
use crate::rules::{Dice, close_chapter, tags_from};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ItemSpec {
    pub name: String,
    #[serde(default = "one_u32")]
    pub qty: u32,
    #[serde(default)]
    pub weight: f32,
    /// Короткое описание предмета для всплывающей подсказки.
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StatModSpec {
    pub ability: Ability,
    #[serde(default)]
    pub amount: i8,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EquipSpec {
    pub name: String,
    #[serde(default)]
    pub slot: Slot,
    #[serde(default)]
    pub rarity: Rarity,
    #[serde(default)]
    pub unique: bool,
    #[serde(default)]
    pub modifiers: Vec<StatModSpec>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub history: String,
    #[serde(default)]
    pub restricted_to: Vec<Class>,
    /// Вес предмета.
    #[serde(default)]
    pub weight: f32,
}

impl EquipSpec {
    pub fn into_item(self) -> Result<EquipItem, EquipmentError> {
        let modifiers = self
            .modifiers
            .into_iter()
            .map(|modifier| StatModifier::new(modifier.ability, modifier.amount))
            .collect();
        EquipItem::new(
            self.name,
            self.slot,
            self.rarity,
            self.unique,
            modifiers,
            self.description,
            self.history,
            self.restricted_to,
            self.weight,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnequipSpec {
    #[serde(default)]
    pub slot: Slot,
    #[serde(default)]
    pub ring: usize,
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

/// Смена судьбы NPC: смерть и исчезновение фиксируются состоянием.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NpcUpdate {
    pub name: String,
    #[serde(default)]
    pub status: NpcStatus,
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
pub struct PowerSpec {
    pub name: String,
    #[serde(default)]
    pub damage_kind: Option<DamageKind>,
    /// Короткое описание эффекта для книги заклинаний.
    #[serde(default)]
    pub description: String,
    /// Стоимость в мане для использования.
    #[serde(default)]
    pub mana_cost: u16,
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
    #[serde(default = "default_enemy_level")]
    pub level: u8,
    #[serde(default = "default_enemy_abilities")]
    pub abilities: [u8; 6],
    #[serde(default)]
    pub damage: Option<String>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    #[serde(default = "default_enemy_range")]
    pub range: Range,
    #[serde(default)]
    pub morale: i8,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CombatSetup {
    #[serde(default)]
    pub enemies: Vec<EnemySpec>,
    #[serde(default)]
    pub scene: Option<SceneFacts>,
}

const fn default_enemy_hp() -> i16 {
    7
}

const fn default_enemy_level() -> u8 {
    1
}

const fn default_enemy_abilities() -> [u8; 6] {
    [1; 6]
}

fn default_enemy_range() -> Range {
    Range::Близко
}

/// Короткая запись дневника, которую предлагает Мастер (§2).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DiaryNoteSpec {
    #[serde(default = "default_diary_kind")]
    pub kind: DiaryKind,
    pub title: String,
    #[serde(default)]
    pub text: String,
    /// 1–5: в дневник попадают только значимые события (`>= 4`).
    #[serde(default = "default_note_importance")]
    pub importance: u8,
}

fn default_diary_kind() -> DiaryKind {
    DiaryKind::Сюжет
}

const fn default_note_importance() -> u8 {
    3
}

impl Default for DiaryNoteSpec {
    fn default() -> Self {
        Self {
            kind: default_diary_kind(),
            title: String::new(),
            text: String::new(),
            importance: default_note_importance(),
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
    /// Новое снаряжение кладётся в сумку.
    pub add_equipment: Vec<EquipSpec>,
    /// Надеть вещи из сумки по имени.
    pub equip_items: Vec<String>,
    /// Снять вещи из слотов.
    pub unequip_slots: Vec<UnequipSpec>,
    /// Потратить нераспределённые очки характеристик.
    pub allocate_points: Vec<Ability>,
    pub add_npcs: Vec<NpcSpec>,
    pub npc_updates: Vec<NpcUpdate>,
    pub quests_add: Vec<QuestSpec>,
    pub quests_update: Vec<QuestUpdate>,
    pub memory_add: Vec<FactSpec>,
    /// Новые силы героя: без этой записи он их не знает.
    pub learn_power: Vec<PowerSpec>,
    pub diary_note: Option<DiaryNoteSpec>,
    pub start_combat: Option<CombatSetup>,
    pub combat_proposal: Option<ActionProposal>,
    /// Отыграть очередь врагов: движок сам делает их ходы.
    pub combat_auto: bool,
    /// Принудительно завершить текущий бой исходом «прерван» (кнопка в панели боя).
    pub combat_force_end: bool,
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
    #[error("сила: {0}")]
    Power(String),
    #[error("персонаж: {0}")]
    Character(String),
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
            // Обычный предмет с именем уже надетого или лежащего снаряжения
            // нельзя надеть — не плодим бесполезные дубликаты.
            let duplicate = state
                .inventory()
                .equipment()
                .iter()
                .any(|equipped| equipped.name() == item.name)
                || state
                    .inventory()
                    .bag_equipment()
                    .iter()
                    .any(|equipped| equipped.name() == item.name);
            if duplicate {
                continue;
            }

            // Лут, похожий на снаряжение (сапоги, меч, щит…), делаем надеваемым.
            if let Some(slot) = slot_from_name(&item.name) {
                match EquipItem::plain_with_weight(item.name.clone(), slot, item.description.clone(), item.weight) {
                    Ok(equipment) => {
                        let mut added = 0u32;
                        for _ in 0..item.qty.max(1) {
                            if state.inventory_mut().add_equipment(equipment.clone()).is_ok() {
                                added += 1;
                            } else {
                                break;
                            }
                        }
                        if added > 0 {
                            events.push(SystemEvent::ItemAdded {
                                name: item.name,
                                qty: added,
                            });
                        } else {
                            rejects.push(PatchReject::Item(format!(
                                "сумка заполнена: {}",
                                item.name
                            )));
                        }
                    }
                    Err(error) => rejects.push(PatchReject::Item(error.to_string())),
                }
                continue;
            }

            match state.inventory_mut().add_detailed(
                item.name.clone(),
                item.qty,
                item.weight,
                item.description.clone(),
            ) {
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

        for spec in self.add_equipment {
            match spec.into_item() {
                Ok(item) => {
                    let name = item.name().to_owned();
                    match state.inventory_mut().add_equipment(item) {
                        Ok(()) => events.push(SystemEvent::ItemAdded { name, qty: 1 }),
                        Err(error) => rejects.push(PatchReject::Item(error.to_string())),
                    }
                }
                Err(error) => rejects.push(PatchReject::Item(error.to_string())),
            }
        }

        for name in self.equip_items {
            let class = state.character().class();
            if let Err(error) = state.inventory_mut().equip(&name, class) {
                rejects.push(PatchReject::Item(error.to_string()));
            }
        }

        for spec in self.unequip_slots {
            if let Err(error) = state.inventory_mut().unequip(spec.slot, spec.ring) {
                rejects.push(PatchReject::Item(error.to_string()));
            }
        }

        for ability in self.allocate_points {
            if let Err(error) = state.character_mut().allocate_point(ability) {
                rejects.push(PatchReject::Character(error.to_string()));
            }
        }

        if let Some(location) = self.location {
            let location = location.trim();
            if location.is_empty() {
                rejects.push(PatchReject::EmptyLocation);
            } else {
                // Уходя из локации, сворачиваем её события в главу хроники.
                let previous = state.location().to_owned();
                let now = state.time();
                let from = state.chronicle().cursor();
                let entries = state.diary().entries().to_vec();
                close_chapter(state.chronicle_mut(), &entries, &previous, from, now);
                state.chronicle_mut().set_cursor(now);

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

        for update in self.npc_updates {
            match state
                .journal_mut()
                .set_npc_status(&update.name, update.status)
            {
                Ok(()) => events.push(SystemEvent::NpcStatusChanged {
                    name: update.name,
                    status: update.status,
                }),
                Err(error) => rejects.push(PatchReject::Journal(error.to_string())),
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

        for power in self.learn_power {
            match state
                .powers_mut()
                .add(&power.name, power.damage_kind, &power.description, power.mana_cost)
            {
                Ok(true) => {
                    events.push(SystemEvent::PowerLearned {
                        name: power.name.clone(),
                    });
                    let at = state.time();
                    let location = state.location().to_owned();
                    state.diary_mut().push(
                        at,
                        DiaryKind::Сюжет,
                        &power.name,
                        "Новая сила",
                        Some(&location),
                        false,
                    );
                }
                Ok(false) => {}
                Err(error) => rejects.push(PatchReject::Power(error.to_string())),
            }
        }

        // Дневник — не лог: записываем только значимые события.
        if let Some(note) = self.diary_note
            && note.importance >= 4
        {
            let at = state.time();
            let location = state.location().to_owned();
            let title = note.title.clone();
            let text = note.text.clone();
            state.diary_mut().push(
                at,
                note.kind,
                &note.title,
                &note.text,
                Some(&location),
                false,
            );

            // Значимая заметка становится главой хроники: её увидит Мастер
            // даже спустя сотни ходов.
            let mut tags = tags_from(&title);
            tags.extend(tags_from(&text));
            state
                .chronicle_mut()
                .push(&title, &text, &location, tags, at, at, note.importance);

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
                    }
                    Err(error) => rejects.push(PatchReject::Combat(error.to_string())),
                }
            }
        }

        if let Some(proposal) = self.combat_proposal {
            match state.take_encounter() {
                None => rejects.push(PatchReject::Combat("бой не идёт".to_owned())),
                Some(mut encounter) => {
                    let result = {
                        let rng = state.rng_mut();
                        encounter.execute(proposal, &mut *rng)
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
            }
            settle_encounter(state, encounter, &mut events);
        }

        // Игрок сам закрывает бой: исход «прерван» без опыта и победителя.
        if self.combat_force_end {
            match state.take_encounter() {
                None => rejects.push(PatchReject::Combat("бой не идёт".to_owned())),
                Some(mut encounter) => {
                    encounter.force_end(Outcome::Прерван);
                    settle_encounter(state, encounter, &mut events);
                }
            }
        }

        state.recompute_equipment();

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
        let notable = notable_encounter(state, &encounter);

        if outcome == Outcome::Победа {
            let player_level = state.character().level();
            let mut total_xp = 0u32;
            for enemy in encounter.combatants().iter().filter(|c| c.side() == Side::Враг) {
                total_xp = total_xp.saturating_add(crate::rules::xp_for_kill(enemy.level(), state.character()));
            }
            if let Some(level) = state.character_mut().gain_xp(total_xp) {
                events.push(SystemEvent::LevelUp { level });
            }
        }

        // Дневник — не боевой лог: рядовая стычка туда не попадает.
        if notable {
            let text = match outcome {
                Outcome::Победа => "Победа",
                Outcome::Поражение => "Поражение",
                Outcome::Бегство => "Бегство",
                Outcome::Прерван => "Прерван",
            };
            state
                .diary_mut()
                .push(at, DiaryKind::Бой, "Бой", text, Some(&location), true);

            // Значимый бой остаётся в хронике глав как отдельная глава.
            let enemies: Vec<&str> = encounter
                .combatants()
                .iter()
                .filter(|combatant| combatant.side() == Side::Враг)
                .map(Combatant::name)
                .collect();
            let summary = if enemies.is_empty() {
                text.to_owned()
            } else {
                format!("{text}: {}", enemies.join(", "))
            };
            let mut tags = tags_from(&summary);
            tags.extend(tags_from(&location));
            state
                .chronicle_mut()
                .push("Бой", &summary, &location, tags, at, at, 4);
        }

        events.push(SystemEvent::CombatEnded { rounds, outcome });
    }

    // Здоровье героя в бою живёт в `Combatant`; после каждого шага переносим
    // его в персонажа, чтобы верхняя полоска и сейв были актуальны.
    if let Some(player) = encounter
        .combatants()
        .iter()
        .find(|combatant| combatant.side() == Side::Игрок)
    {
        state
            .character_mut()
            .set_hp(u16::try_from(player.hp().max(0)).unwrap_or(0));
    }

    state.set_encounter(encounter);
}

/// Значимый бой: поражение, сильный враг или превосходящие силы.
fn notable_encounter(state: &GameState, encounter: &Encounter) -> bool {
    if encounter.outcome() == Some(Outcome::Поражение) {
        return true;
    }

    let player_level = u16::from(state.character().level());
    let enemies: Vec<&Combatant> = encounter
        .combatants()
        .iter()
        .filter(|combatant| combatant.side() == Side::Враг)
        .collect();
    let total: u16 = enemies.iter().map(|enemy| u16::from(enemy.level())).sum();

    enemies
        .iter()
        .any(|enemy| u16::from(enemy.level()) >= player_level.saturating_add(2))
        || total >= player_level.saturating_add(4)
}

fn build_encounter(state: &mut GameState, setup: &CombatSetup) -> Result<Encounter, CombatError> {
    let hero = state.character().clone();
    let player = Combatant::from_character(
        Uuid::from_u128(1),
        &hero,
        Dice::new(1, 8, hero.modifier(super::character::Ability::Strength))?,
        Range::Вплотную,
    );

    let mut combatants = vec![player];
    for (index, enemy) in setup.enemies.iter().enumerate() {
        let damage = match enemy.damage.as_deref() {
            Some(text) => Dice::parse(text)?,
            None => Dice::default(),
        };
        combatants.push(
            Combatant::new(
                Uuid::from_u128(100 + index as u128),
                enemy.name.clone(),
                Side::Враг,
                enemy.hp,
                enemy.abilities,
                enemy.level,
                damage,
                enemy.range,
            )
            .with_tags(enemy.tags.clone())
            .with_morale(enemy.morale),
        );
    }

    let scene = setup
        .scene
        .clone()
        .unwrap_or_else(|| SceneFacts::new(state.location()));
    let mut resources = AvailableResources::from_inventory(state.inventory());
    for power in state.powers().all() {
        resources
            .powers
            .push(ResourcePower::new(power.name(), None, power.damage_kind()));
    }

    Encounter::new(scene, combatants, resources)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::character::Character;
    use crate::domain::inventory::Inventory;
    use crate::domain::journal::JournalError;

    fn state() -> GameState {
        let hero =
            Character::with_base("Кейл", Class::Warrior, [14, 12, 13, 10, 15, 8], 45, 15)
                .expect("валидный герой");
        GameState::new(hero, Inventory::new(20.0)).with_seed(3)
    }

    #[test]
    fn equipment_like_loot_becomes_equippable() {
        let mut state = state();
        StatePatch {
            add_items: vec![ItemSpec {
                name: "Прочные сапоги".to_owned(),
                qty: 1,
                weight: 2.0,
                description: String::new(),
            }],
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("патч валиден");

        assert!(
            state.inventory().items().is_empty(),
            "сапоги не остаются обычным предметом"
        );
        assert_eq!(state.inventory().bag_equipment().len(), 1);
        assert_eq!(state.inventory().bag_equipment()[0].slot(), Slot::Legs);
    }

    #[test]
    fn combat_starts_and_resolves_through_patch() {
        let mut state = state();
        let started = StatePatch {
            start_combat: Some(CombatSetup {
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    hp: 1,
                    level: 5,
                    ..EnemySpec::default()
                }],
                ..CombatSetup::default()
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
            let proposal = crate::rules::combat::enemy::decide(encounter, actor);
            let step = StatePatch {
                combat_proposal: Some(proposal),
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
    fn routine_combat_is_not_written_to_diary() {
        let mut state = state();
        StatePatch {
            start_combat: Some(CombatSetup {
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    hp: 1,
                    ..EnemySpec::default()
                }],
                ..CombatSetup::default()
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("бой начался");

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
            let proposal = crate::rules::combat::enemy::decide(encounter, actor);
            StatePatch {
                combat_proposal: Some(proposal),
                ..StatePatch::default()
            }
            .apply(&mut state)
            .expect("намерение легально");
        }

        assert!(
            state
                .encounter()
                .is_some_and(|encounter| encounter.is_finished())
        );
        assert!(
            state
                .diary()
                .entries()
                .iter()
                .all(|entry| entry.title() != "Бой"),
            "рядовая стычка не попадает в дневник"
        );
        assert!(
            state.chronicle().is_empty(),
            "рядовая стычка не создаёт главу хроники"
        );
    }

    #[test]
    fn leaving_a_location_closes_a_chapter() {
        let mut state = state();
        let home = state.location().to_owned();
        StatePatch {
            quests_add: vec![QuestSpec {
                title: "Найти кузнеца".to_owned(),
                objectives: Vec::new(),
            }],
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("квест принят");
        assert!(state.chronicle().is_empty());

        StatePatch {
            location: Some("Лес".to_owned()),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("переход легален");

        assert_eq!(state.chronicle().len(), 1);
        let chapter = state.chronicle().last().expect("глава закрыта");
        assert_eq!(chapter.location(), home);
        assert!(chapter.summary().contains("Найти кузнеца"));
    }

    #[test]
    fn npc_status_is_updated_through_patch() {
        let mut state = state();
        StatePatch {
            add_npcs: vec![NpcSpec {
                name: "Игнатиус".to_owned(),
                ..NpcSpec::default()
            }],
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("NPC заведён");

        let applied = StatePatch {
            npc_updates: vec![NpcUpdate {
                name: "Игнатиус".to_owned(),
                status: NpcStatus::Мёртв,
            }],
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("статус легален");

        assert!(applied.events.iter().any(
            |event| matches!(event, SystemEvent::NpcStatusChanged { name, .. } if name == "Игнатиус")
        ));
        assert_eq!(
            state.journal().npc("Игнатиус").expect("NPC есть").status(),
            NpcStatus::Мёртв
        );
    }

    #[test]
    fn unknown_invented_spell_is_rejected_until_learned() {
        let mut state = state();
        StatePatch {
            start_combat: Some(CombatSetup {
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    ..EnemySpec::default()
                }],
                ..CombatSetup::default()
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("бой начался");

        let player = state
            .encounter()
            .expect("бой на месте")
            .combatants()
            .iter()
            .find(|combatant| combatant.side() == Side::Игрок)
            .expect("герой в бою")
            .id();
        let proposal = crate::rules::combat::parse::parse(
            "применить ледяную иглу",
            player,
            state.encounter().expect("бой"),
        );

        let rejects = StatePatch {
            combat_proposal: Some(proposal),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect_err("неизвестную силу применить нельзя");
        assert!(
            rejects
                .iter()
                .any(|reject| matches!(reject, PatchReject::Combat(_))),
            "движок отклоняет силу, которой герой не знает"
        );
    }

    #[test]
    fn learned_power_is_usable_in_combat() {
        let mut state = state();
        let applied = StatePatch {
            learn_power: vec![PowerSpec {
                name: "Ледяная игла".to_owned(),
                damage_kind: Some(DamageKind::Холод),
                description: "Ледяной снаряд".to_owned(),
                mana_cost: 5,
            }],
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("сила изучена");
        assert!(applied.events.iter().any(
            |event| matches!(event, SystemEvent::PowerLearned { name } if name == "Ледяная игла")
        ));
        assert_eq!(state.powers().len(), 1);

        StatePatch {
            start_combat: Some(CombatSetup {
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    ..EnemySpec::default()
                }],
                ..CombatSetup::default()
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("бой начался");

        let encounter = state.encounter().expect("бой на месте");
        assert!(
            encounter.resources().find_power("Ледяная игла").is_some(),
            "изученная сила попадает в ресурсы боя"
        );
        let player = encounter
            .combatants()
            .iter()
            .find(|combatant| combatant.side() == Side::Игрок)
            .expect("герой в бою")
            .id();
        let proposal =
            crate::rules::combat::parse::parse("применить ледяную иглу", player, encounter);
        assert_eq!(proposal.kind, crate::domain::ActionKind::ПрименитьСилу);
        assert_eq!(proposal.damage_kind, Some(DamageKind::Холод));

        StatePatch {
            combat_proposal: Some(proposal),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("изученная сила легальна");
    }

    #[test]
    fn significant_note_becomes_a_chapter() {
        let mut state = state();
        StatePatch {
            diary_note: Some(DiaryNoteSpec {
                kind: DiaryKind::Сюжет,
                title: "Клятва у моста".to_owned(),
                text: "Герой поклялся вернуть меч стражнику".to_owned(),
                importance: 5,
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("заметка записана");

        let chapter = state.chronicle().last().expect("глава есть");
        assert_eq!(chapter.title(), "Клятва у моста");
        assert_eq!(chapter.importance(), 5);
        assert!(chapter.tags().iter().any(|tag| tag == "клятва"));
    }

    #[test]
    fn diary_keeps_only_significant_notes() {
        let mut state = state();
        StatePatch {
            diary_note: Some(DiaryNoteSpec {
                kind: DiaryKind::Находка,
                title: "Ржавый ключ".to_owned(),
                text: "Обычная находка".to_owned(),
                importance: 3,
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("патч валиден");
        assert!(
            state
                .diary()
                .entries()
                .iter()
                .all(|entry| entry.title() != "Ржавый ключ")
        );

        StatePatch {
            diary_note: Some(DiaryNoteSpec {
                kind: DiaryKind::Находка,
                title: "Клинок Зари".to_owned(),
                text: "Легендарный клинок".to_owned(),
                importance: 5,
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("патч валиден");
        assert!(
            state
                .diary()
                .entries()
                .iter()
                .any(|entry| entry.title() == "Клинок Зари")
        );
    }

    #[test]
    fn combat_auto_plays_enemy_turns() {
        let mut state = state();
        StatePatch {
            start_combat: Some(CombatSetup {
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    hp: 1,
                    ..EnemySpec::default()
                }],
                ..CombatSetup::default()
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
    fn combat_force_end_closes_fight_as_aborted() {
        let mut state = state();
        StatePatch {
            start_combat: Some(CombatSetup {
                enemies: vec![EnemySpec {
                    name: "Гоблин".to_owned(),
                    hp: 30,
                    ..EnemySpec::default()
                }],
                ..CombatSetup::default()
            }),
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("бой начался");

        let applied = StatePatch {
            combat_force_end: true,
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect("бой прерван");

        assert!(applied.events.iter().any(|event| matches!(
            event,
            SystemEvent::CombatEnded {
                outcome: Outcome::Прерван,
                ..
            }
        )));
        let encounter = state.encounter().expect("завершённый бой остаётся для UI");
        assert!(encounter.is_finished());
        assert_eq!(encounter.outcome(), Some(Outcome::Прерван));

        // Бой уже показан: пустой патч убирает его, а прерывать больше нечего.
        StatePatch::default()
            .apply(&mut state)
            .expect("пустой патч убирает завершённый бой");
        let rejects = StatePatch {
            combat_force_end: true,
            ..StatePatch::default()
        }
        .apply(&mut state)
        .expect_err("боя нет");
        assert!(matches!(rejects[0], PatchReject::Combat(_)));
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
