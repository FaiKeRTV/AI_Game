//! Бой как агрегат: сетка, участники, очередь ходов, лог и исход.
//!
//! Инварианты: в очереди только живые, `turn_index` в границах, исход
//! выставляется один раз и закрывает бой для новых намерений.

use std::collections::HashSet;

use uuid::Uuid;

use crate::domain::events::CombatEvent;
use crate::rules::Rng;
use crate::rules::combat::{ai_fallback, attack, initiative, legality};

use super::combatant::{Combatant, Side};
use super::grid::{Grid, GridError, Pos};
use super::intent::{ActionKind, CombatIntent, IntentReject};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    Победа,
    Поражение,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    ИгрокХодит,
    ВрагХодит,
    Завершён { outcome: Outcome },
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CombatError {
    #[error("нет участников боя")]
    NoCombatants,
    #[error("нет бойца на стороне игрока")]
    NoPlayer,
    #[error("нет врагов")]
    NoEnemy,
    #[error("повторяющийся id участника")]
    DuplicateId,
    #[error("клетка {pos:?} занята или непроходима")]
    BadPosition { pos: Pos },
    #[error("карта несвязна")]
    Disconnected,
    #[error("карта: {0}")]
    Grid(#[from] GridError),
    #[error("кости: {0}")]
    Dice(#[from] crate::rules::dice::DiceError),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Encounter {
    grid: Grid,
    combatants: Vec<Combatant>,
    order: Vec<Uuid>,
    turn_index: usize,
    round: u32,
    phase: Phase,
    log: Vec<CombatEvent>,
    movement_left: u16,
    action_used: bool,
}

impl Encounter {
    pub fn new(
        grid: Grid,
        mut combatants: Vec<Combatant>,
        rng: &mut impl Rng,
    ) -> Result<Self, CombatError> {
        if combatants.is_empty() {
            return Err(CombatError::NoCombatants);
        }
        if !combatants.iter().any(|c| c.side() == Side::Игрок) {
            return Err(CombatError::NoPlayer);
        }
        if !combatants.iter().any(|c| c.side() == Side::Враг) {
            return Err(CombatError::NoEnemy);
        }

        let mut ids = HashSet::new();
        let mut positions = HashSet::new();
        for combatant in &combatants {
            if !ids.insert(combatant.id()) {
                return Err(CombatError::DuplicateId);
            }
            if !grid.is_passable(combatant.pos()) || !positions.insert(combatant.pos()) {
                return Err(CombatError::BadPosition {
                    pos: combatant.pos(),
                });
            }
        }

        if !grid.is_connected() {
            return Err(CombatError::Disconnected);
        }

        initiative::roll(&mut combatants, rng);
        let order = initiative::order(&combatants);
        let phase = match combatants
            .iter()
            .find(|c| Some(&c.id()) == order.first())
            .map(Combatant::side)
        {
            Some(Side::Враг) => Phase::ВрагХодит,
            _ => Phase::ИгрокХодит,
        };
        let movement_left = combatants
            .iter()
            .find(|c| Some(&c.id()) == order.first())
            .map_or(0, |c| u16::from(c.speed()));

        Ok(Self {
            grid,
            combatants,
            order,
            turn_index: 0,
            round: 1,
            phase,
            log: Vec::new(),
            movement_left,
            action_used: false,
        })
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn combatants(&self) -> &[Combatant] {
        &self.combatants
    }

    pub fn order(&self) -> &[Uuid] {
        &self.order
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn log(&self) -> &[CombatEvent] {
        &self.log
    }

    pub fn movement_left(&self) -> u16 {
        self.movement_left
    }

    pub fn action_used(&self) -> bool {
        self.action_used
    }

    pub fn is_finished(&self) -> bool {
        matches!(self.phase, Phase::Завершён { .. })
    }

    pub fn outcome(&self) -> Option<Outcome> {
        match self.phase {
            Phase::Завершён { outcome } => Some(outcome),
            _ => None,
        }
    }

    pub fn combatant(&self, id: Uuid) -> Option<&Combatant> {
        self.combatants
            .iter()
            .find(|combatant| combatant.id() == id)
    }

    /// Мутация бойца для движка и тестов: атаки всё равно идут через `execute`.
    pub fn combatant_mut(&mut self, id: Uuid) -> Option<&mut Combatant> {
        self.combatants
            .iter_mut()
            .find(|combatant| combatant.id() == id)
    }

    pub fn current(&self) -> Option<&Combatant> {
        self.order
            .get(self.turn_index)
            .and_then(|id| self.combatant(*id))
    }

    pub fn combatant_at(&self, pos: Pos) -> Option<&Combatant> {
        self.combatants
            .iter()
            .find(|combatant| combatant.is_alive() && combatant.pos() == pos)
    }

    pub fn execute(
        &mut self,
        intent: CombatIntent,
        rng: &mut impl Rng,
    ) -> Result<Vec<CombatEvent>, IntentReject> {
        legality::check(self, &intent)?;

        let mut events = Vec::new();
        let actor_id = intent.actor;

        match intent.action {
            ActionKind::Атака => {
                let target_id = intent.target.ok_or(IntentReject::MissingTarget)?;
                let actor_index = self.index(actor_id).ok_or(IntentReject::UnknownActor)?;
                let target_index = self.index(target_id).ok_or(IntentReject::UnknownTarget)?;

                let cover = self.grid.cover_bonus(self.combatants[target_index].pos());
                let disadvantage = self.combatants[target_index].is_dodging();
                let result = attack::resolve(
                    &self.combatants[actor_index],
                    &self.combatants[target_index],
                    cover,
                    false,
                    disadvantage,
                    rng,
                );
                let dealt = if result.hit {
                    self.combatants[target_index].take_damage(result.damage)
                } else {
                    0
                };
                events.push(CombatEvent::Attack {
                    actor: actor_id,
                    target: target_id,
                    roll: result.roll,
                    ac: result.ac,
                    hit: result.hit,
                    crit: result.crit,
                    damage: dealt,
                });
                if !self.combatants[target_index].is_alive() {
                    events.push(CombatEvent::Down { actor: target_id });
                }
                self.action_used = true;
            }
            ActionKind::Рывок | ActionKind::Отход => {
                let destination = intent.destination.ok_or(IntentReject::MissingTarget)?;
                let actor_index = self.index(actor_id).ok_or(IntentReject::UnknownActor)?;
                let from = self.combatants[actor_index].pos();
                self.combatants[actor_index].set_pos(destination);
                self.movement_left = 0;
                self.action_used = true;
                events.push(CombatEvent::Moved {
                    actor: actor_id,
                    from,
                    to: destination,
                });
            }
            ActionKind::Уклонение => {
                let actor_index = self.index(actor_id).ok_or(IntentReject::UnknownActor)?;
                self.combatants[actor_index].set_dodging(true);
                self.action_used = true;
                events.push(CombatEvent::Dodged { actor: actor_id });
            }
            ActionKind::ЗавершитьХод => {}
        }

        self.check_outcome(&mut events);
        if !self.is_finished() && intent.action == ActionKind::ЗавершитьХод {
            self.next_turn();
        }

        self.log.extend(events.iter().cloned());
        Ok(events)
    }

    pub fn next_turn(&mut self) {
        if self.is_finished() || self.order.is_empty() {
            return;
        }
        let previous = self.current().map(Combatant::id);

        let mut steps = 0;
        loop {
            self.turn_index = (self.turn_index + 1) % self.order.len();
            if self.turn_index == 0 {
                self.round += 1;
            }
            steps += 1;
            if self.current().is_some_and(Combatant::is_alive) || steps > self.order.len() {
                break;
            }
        }

        self.action_used = false;
        let speed = self.current().map_or(0, Combatant::speed);
        self.movement_left = u16::from(speed);
        match self.current().map(Combatant::side) {
            Some(Side::Игрок) => self.phase = Phase::ИгрокХодит,
            Some(Side::Враг) => self.phase = Phase::ВрагХодит,
            None => {}
        }
        if let Some(id) = self.current().map(Combatant::id)
            && let Some(combatant) = self.combatant_mut(id)
        {
            combatant.set_dodging(false);
        }
        if let Some(actor) = previous {
            self.log.push(CombatEvent::TurnEnded { actor });
        }
    }

    /// Ход по фолбэку: без сети и без модели.
    pub fn auto_turn(&mut self, rng: &mut impl Rng) -> Result<Vec<CombatEvent>, IntentReject> {
        let Some(actor) = self.current().map(Combatant::id) else {
            return Err(IntentReject::CombatFinished);
        };
        let intent = ai_fallback::decide(self, actor);
        self.execute(intent, rng)
    }

    fn index(&self, id: Uuid) -> Option<usize> {
        self.combatants
            .iter()
            .position(|combatant| combatant.id() == id)
    }

    fn check_outcome(&mut self, events: &mut Vec<CombatEvent>) {
        if self.is_finished() {
            return;
        }
        let enemies_alive = self
            .combatants
            .iter()
            .any(|c| c.is_alive() && c.side() == Side::Враг);
        let players_alive = self
            .combatants
            .iter()
            .any(|c| c.is_alive() && c.side() == Side::Игрок);

        let outcome = if !enemies_alive {
            Some(Outcome::Победа)
        } else if !players_alive {
            Some(Outcome::Поражение)
        } else {
            None
        };

        if let Some(outcome) = outcome {
            self.phase = Phase::Завершён { outcome };
            events.push(CombatEvent::Finished { outcome });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::grid::Terrain;
    use crate::rules::{Dice, FixedRng};

    fn setup() -> Encounter {
        let mut grid = Grid::new(8, 3).expect("арена");
        grid.set(Pos::new(2, 1), Terrain::Укрытие).expect("укрытие");

        let hero = Combatant::new(
            Uuid::from_u128(1),
            "Кейл",
            Side::Игрок,
            30,
            12,
            5,
            Dice::parse("1d8+2").expect("кости"),
            6,
            Pos::new(1, 1),
        )
        .with_initiative_bonus(10);
        let goblin = Combatant::new(
            Uuid::from_u128(2),
            "Гоблин",
            Side::Враг,
            20,
            12,
            2,
            Dice::parse("1d4").expect("кости"),
            6,
            Pos::new(2, 1),
        );

        let mut rng = FixedRng::new([10, 10]);
        Encounter::new(grid, vec![hero, goblin], &mut rng).expect("бой")
    }

    #[test]
    fn new_rejects_incomplete_sides() {
        let grid = Grid::new(4, 2).expect("арена");
        let hero = Combatant::new(
            Uuid::from_u128(1),
            "Кейл",
            Side::Игрок,
            10,
            12,
            0,
            Dice::default(),
            6,
            Pos::new(1, 1),
        );
        let mut rng = FixedRng::new([]);
        assert_eq!(
            Encounter::new(grid, vec![hero], &mut rng),
            Err(CombatError::NoEnemy)
        );
    }

    #[test]
    fn new_rejects_stacked_positions() {
        let grid = Grid::new(4, 2).expect("арена");
        let hero = Combatant::new(
            Uuid::from_u128(1),
            "Кейл",
            Side::Игрок,
            10,
            12,
            0,
            Dice::default(),
            6,
            Pos::new(1, 1),
        );
        let goblin = Combatant::new(
            Uuid::from_u128(2),
            "Гоблин",
            Side::Враг,
            5,
            10,
            0,
            Dice::default(),
            6,
            Pos::new(1, 1),
        );
        let mut rng = FixedRng::new([]);
        assert!(matches!(
            Encounter::new(grid, vec![hero, goblin], &mut rng),
            Err(CombatError::BadPosition { .. })
        ));
    }

    #[test]
    fn fight_with_crit_cover_and_retreat() {
        let mut encounter = setup();
        let hero = Uuid::from_u128(1);
        let goblin = Uuid::from_u128(2);
        assert_eq!(encounter.current().map(Combatant::id), Some(hero));
        assert_eq!(encounter.round(), 1);

        // Крит по цели в укрытии: 20 + 5 против AC 12 + 2, урон 8 + 8 + 2.
        let mut rng = FixedRng::new([20, 8, 8]);
        let events = encounter
            .execute(CombatIntent::attack(hero, goblin), &mut rng)
            .expect("атака легальна");
        assert!(matches!(
            events[0],
            CombatEvent::Attack {
                crit: true,
                ac: 14,
                damage: 18,
                ..
            }
        ));
        assert_eq!(encounter.combatant(goblin).expect("гоблин").hp(), 2);

        // Второе действие за ход запрещено.
        let mut rng = FixedRng::new([10]);
        assert_eq!(
            encounter.execute(CombatIntent::attack(hero, goblin), &mut rng),
            Err(IntentReject::AlreadyActed)
        );

        encounter
            .execute(CombatIntent::end_turn(hero), &mut FixedRng::new([]))
            .expect("конец хода");
        assert_eq!(encounter.current().map(Combatant::id), Some(goblin));

        // Раненый гоблин отходит, а не бьётся.
        let events = encounter
            .auto_turn(&mut FixedRng::new([]))
            .expect("фолбэк легален");
        assert!(
            events
                .iter()
                .any(|event| matches!(event, CombatEvent::Moved { .. }))
        );
        encounter
            .execute(CombatIntent::end_turn(goblin), &mut FixedRng::new([]))
            .expect("конец хода");

        // Герой преследует раненого гоблина, пока тот не упрётся в край арены.
        let mut rng = crate::rules::SeededRng::new(5);
        for _ in 0..40 {
            if encounter.is_finished() {
                break;
            }
            let Some(actor) = encounter.current().map(Combatant::id) else {
                break;
            };
            let intent = crate::rules::combat::ai_fallback::decide(&encounter, actor);
            encounter.execute(intent, &mut rng).expect("ход легален");
            if !encounter.is_finished() && encounter.action_used() {
                let Some(actor) = encounter.current().map(Combatant::id) else {
                    break;
                };
                encounter
                    .execute(CombatIntent::end_turn(actor), &mut rng)
                    .expect("конец хода");
            }
        }

        assert_eq!(encounter.outcome(), Some(Outcome::Победа));
        assert!(encounter.is_finished());
        assert!(encounter.round() >= 2);
    }

    #[test]
    fn encounter_survives_json_roundtrip() {
        let mut encounter = setup();
        let hero = Uuid::from_u128(1);
        encounter
            .execute(CombatIntent::dodge(hero), &mut FixedRng::new([]))
            .expect("уклонение");

        let json = serde_json::to_string(&encounter).expect("сериализация");
        let mut restored: Encounter = serde_json::from_str(&json).expect("десериализация");
        assert_eq!(restored, encounter);

        restored
            .execute(CombatIntent::end_turn(hero), &mut FixedRng::new([]))
            .expect("бой продолжается после загрузки");
        assert!(!restored.is_finished());
    }

    #[test]
    fn finished_combat_rejects_intents() {
        let mut encounter = setup();
        let goblin = Uuid::from_u128(2);
        if let Some(combatant) = encounter.combatant_mut(goblin) {
            combatant.take_damage(100);
        }
        let hero = Uuid::from_u128(1);
        encounter
            .execute(CombatIntent::end_turn(hero), &mut FixedRng::new([]))
            .expect("ход завершается");
        // После гибели всех врагов бой закрыт.
        assert_eq!(encounter.outcome(), Some(Outcome::Победа));
        assert_eq!(
            encounter.execute(CombatIntent::end_turn(hero), &mut FixedRng::new([])),
            Err(IntentReject::CombatFinished)
        );
    }
}
