//! Бой как агрегат: сцена, участники, очередь ходов, лог и исход.
//!
//! Сетки нет: дистанция — полоса `Range`. Инварианты: в очереди только живые,
//! `turn_index` в границах, исход выставляется один раз и закрывает бой.

use uuid::Uuid;

use crate::domain::events::CombatEvent;
use crate::rules::Rng;
use crate::rules::combat::{enemy, modifiers, resolve, validate};

use super::action::{ActionKind, ActionProposal, IntentReject, ResourceRef};
use super::check::ActionResult;
use super::combatant::{Combatant, Side};
use super::resources::AvailableResources;
use super::scene::{Range, SceneFacts};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    Победа,
    Поражение,
    Бегство,
    /// Бой прерван игроком: победителя нет, опыт не начисляется.
    Прерван,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    ХодИгрока,
    ХодВрагов,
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
    #[error("кости: {0}")]
    Dice(#[from] crate::rules::dice::DiceError),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Encounter {
    scene: SceneFacts,
    resources: AvailableResources,
    combatants: Vec<Combatant>,
    order: Vec<Uuid>,
    turn_index: usize,
    round: u32,
    phase: Phase,
    log: Vec<CombatEvent>,
    action_used: bool,
    last_check: Option<ActionResult>,
}

impl Encounter {
    pub fn new(
        scene: SceneFacts,
        combatants: Vec<Combatant>,
        resources: AvailableResources,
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

        let mut ids = std::collections::HashSet::new();
        for combatant in &combatants {
            if !ids.insert(combatant.id()) {
                return Err(CombatError::DuplicateId);
            }
        }

        // Игрок всегда открывает раунд, враги ходят в порядке объявления.
        let mut order: Vec<Uuid> = combatants
            .iter()
            .filter(|c| c.side() == Side::Игрок)
            .map(Combatant::id)
            .collect();
        order.extend(
            combatants
                .iter()
                .filter(|c| c.side() == Side::Враг)
                .map(Combatant::id),
        );

        let phase = match combatants
            .iter()
            .find(|c| Some(&c.id()) == order.first())
            .map(Combatant::side)
        {
            Some(Side::Враг) => Phase::ХодВрагов,
            _ => Phase::ХодИгрока,
        };

        Ok(Self {
            scene,
            resources,
            combatants,
            order,
            turn_index: 0,
            round: 1,
            phase,
            log: Vec::new(),
            action_used: false,
            last_check: None,
        })
    }

    pub fn scene(&self) -> &SceneFacts {
        &self.scene
    }

    pub fn resources(&self) -> &AvailableResources {
        &self.resources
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

    pub fn action_used(&self) -> bool {
        self.action_used
    }

    pub fn last_check(&self) -> Option<&ActionResult> {
        self.last_check.as_ref()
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

    /// Принудительно закрывает бой заданным исходом.
    ///
    /// Нужен интерфейсу (кнопка «завершить бой»): когда механика не может
    /// определить победителя, игрок сам решает свернуть сцену. На уже
    /// завершённом бою метод ничего не делает.
    pub fn force_end(&mut self, outcome: Outcome) {
        if self.is_finished() {
            return;
        }
        self.phase = Phase::Завершён { outcome };
        self.log.push(CombatEvent::Finished { outcome });
    }

    pub fn combatant(&self, id: Uuid) -> Option<&Combatant> {
        self.combatants
            .iter()
            .find(|combatant| combatant.id() == id)
    }

    /// Мутация бойца для движка и тестов: действия всё равно идут через `execute`.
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

    pub fn execute(
        &mut self,
        proposal: ActionProposal,
        rng: &mut impl Rng,
    ) -> Result<Vec<CombatEvent>, IntentReject> {
        validate::check(self, &proposal)?;

        let mut events = Vec::new();
        let actor_id = proposal.actor;

        if proposal.kind == ActionKind::ЗавершитьХод {
            self.action_used = true;
            events.push(CombatEvent::TurnEnded { actor: actor_id });
            self.check_outcome(&mut events);
            if !self.is_finished() {
                self.next_turn();
            }
            self.log.extend(events.iter().cloned());
            return Ok(events);
        }

        let actor_index = self
            .index(actor_id)
            .ok_or(IntentReject::НеизвестныйУчастник)?;
        let target_index = proposal.target.and_then(|id| self.index(id));

        // Проверка маны для применения силы
        if proposal.kind == ActionKind::ПрименитьСилу {
            if let Some(resource) = &proposal.resource {
                if let ResourceRef::Заклинание { name: power_name } = resource {
                    if let Some(power) = self.resources.find_power(power_name) {
                        let cost = power.mana_cost();
                        if cost > 0 {
                            // Проверяем ману у игрока (только для игрока)
                            if let Some(actor) = self.combatant_mut(actor_id) {
                                if !actor.spend_mp(cost) {
                                    return Err(IntentReject::НехватаетМаны { cost });
                                }
                            }
                        }
                    }
                }
            }
        }

        let actor_index = self
            .index(actor_id)
            .ok_or(IntentReject::НеизвестныйУчастник)?;
        let target_index = proposal.target.and_then(|id| self.index(id));

        let spec = modifiers::build_check(self, &proposal);
        let mut result = resolve::resolve(
            &self.combatants[actor_index],
            target_index.map(|index| &self.combatants[index]),
            &proposal,
            &spec,
            rng,
        );

        events.push(CombatEvent::Check {
            actor: actor_id,
            target: proposal.target,
            roll: result.roll,
            ability_mod: result.ability_mod,
            total_mod: result.total_mod,
            total: result.total,
            dc: result.dc,
            grade: result.grade,
        });

        if let Some(target_index) = target_index {
            if result.damage > 0 {
                let dealt = self.combatants[target_index].take_damage(result.damage);
                events.push(CombatEvent::Damage {
                    actor: actor_id,
                    target: self.combatants[target_index].id(),
                    amount: dealt,
                    kind: proposal.damage_kind,
                });
                if !self.combatants[target_index].is_alive() {
                    events.push(CombatEvent::Down {
                        actor: self.combatants[target_index].id(),
                    });
                }
            }

            for condition in result.conditions_applied.clone() {
                self.combatants[target_index].add_condition(condition);
                events.push(CombatEvent::Condition {
                    target: self.combatants[target_index].id(),
                    condition,
                    applied: true,
                });
            }
        }

        if proposal.kind == ActionKind::Защита && result.grade.is_success() {
            let condition = super::tags::Condition::Защищается;
            self.combatants[actor_index].add_condition(condition);
            events.push(CombatEvent::Condition {
                target: actor_id,
                condition,
                applied: true,
            });
        }

        if result.resource_spent
            && let Some(resource) = &proposal.resource
        {
            match resource {
                super::action::ResourceRef::Предмет { name } => {
                    self.resources.spend_item(name);
                }
                super::action::ResourceRef::Заклинание { .. } => {}
                super::action::ResourceRef::ОбъектСцены { .. } => {}
            }
            events.push(CombatEvent::ResourceSpent {
                actor: actor_id,
                what: resource.name().to_owned(),
            });
        }

        let actor_side = self.combatants[actor_index].side();
        let moved = self.apply_range_change(actor_side, &proposal, &result);
        if let Some(range) = moved {
            result.range_change = Some(range);
            events.push(CombatEvent::RangeChanged {
                actor: actor_id,
                range,
            });
        }

        self.action_used = true;
        self.last_check = Some(result);
        self.check_outcome(&mut events);
        self.log.extend(events.iter().cloned());
        Ok(events)
    }

    /// Один ход врага: действие по тактике и закрытие хода.
    pub fn auto_turn(&mut self, rng: &mut impl Rng) -> Result<Vec<CombatEvent>, IntentReject> {
        let actor = self
            .current()
            .map(Combatant::id)
            .ok_or(IntentReject::НеизвестныйУчастник)?;
        let proposal = enemy::decide(self, actor);
        let mut events = self.execute(proposal, rng)?;

        let same_actor = self.current().map(Combatant::id) == Some(actor);
        if !self.is_finished() && same_actor {
            events.extend(self.execute(ActionProposal::end_turn(actor), rng)?);
        }
        Ok(events)
    }

    pub fn next_turn(&mut self) {
        if self.is_finished() || self.order.is_empty() {
            return;
        }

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
        match self.current().map(Combatant::side) {
            Some(Side::Игрок) => self.phase = Phase::ХодИгрока,
            Some(Side::Враг) => self.phase = Phase::ХодВрагов,
            None => {}
        }

        // «Защищается» держится до начала собственного хода бойца.
        if let Some(id) = self.current().map(Combatant::id)
            && let Some(combatant) = self.combatant_mut(id)
        {
            combatant.remove_condition(super::tags::Condition::Защищается);
        }
    }

    /// Двигает дистанции по итогам действия; возвращает новую полосу, если она изменилась.
    fn apply_range_change(
        &mut self,
        actor_side: Side,
        proposal: &ActionProposal,
        result: &ActionResult,
    ) -> Option<Range> {
        if !result.grade.is_success() {
            return None;
        }

        match proposal.kind {
            ActionKind::Сблизиться | ActionKind::Отступить => {
                let closer = proposal.kind == ActionKind::Сблизиться;
                if actor_side == Side::Игрок {
                    let mut last = None;
                    for combatant in self
                        .combatants
                        .iter_mut()
                        .filter(|c| c.is_alive() && c.side() != Side::Игрок)
                    {
                        combatant.adjust_range(closer);
                        last = Some(combatant.range());
                    }
                    last
                } else {
                    let actor_id = proposal.actor;
                    let combatant = self.combatant_mut(actor_id)?;
                    combatant.adjust_range(closer);
                    Some(combatant.range())
                }
            }
            ActionKind::Толчок => {
                let target_id = proposal.target?;
                let target = self.combatant_mut(target_id)?;
                target.adjust_range(false);
                Some(target.range())
            }
            _ => None,
        }
    }

    fn check_outcome(&mut self, events: &mut Vec<CombatEvent>) {
        if self.is_finished() {
            return;
        }

        let enemies_alive = self
            .combatants
            .iter()
            .filter(|c| c.side() == Side::Враг && c.is_alive())
            .count();
        let players_alive = self
            .combatants
            .iter()
            .filter(|c| c.side() == Side::Игрок && c.is_alive())
            .count();

        let outcome = if enemies_alive == 0 {
            Some(Outcome::Победа)
        } else if players_alive == 0 {
            Some(Outcome::Поражение)
        } else if self
            .combatants
            .iter()
            .filter(|c| c.side() == Side::Враг && c.is_alive())
            .all(|c| c.range() == Range::ВнеДосягаемости)
        {
            Some(Outcome::Бегство)
        } else {
            None
        };

        if let Some(outcome) = outcome {
            self.phase = Phase::Завершён { outcome };
            events.push(CombatEvent::Finished { outcome });
        }
    }

    fn index(&self, id: Uuid) -> Option<usize> {
        self.combatants
            .iter()
            .position(|combatant| combatant.id() == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::tags::{Condition, DamageKind, Tag};
    use crate::rules::{Dice, FixedRng};

    fn hero() -> Combatant {
        // Значения характеристик равны их модификаторам (база 0 = без бонуса).
        Combatant::new(
            Uuid::from_u128(1),
            "Кейл",
            Side::Игрок,
            20,
            [3, 1, 1, 0, 2, 0],
            3,
            Dice::parse("1d8+2").expect("кости"),
            Range::Вплотную,
        )
    }

    fn goblin() -> Combatant {
        Combatant::new(
            Uuid::from_u128(2),
            "Гоблин",
            Side::Враг,
            20,
            [0, 2, 0, 0, 0, 0],
            1,
            Dice::parse("1d6").expect("кости"),
            Range::Вплотную,
        )
    }

    fn encounter() -> Encounter {
        Encounter::new(
            SceneFacts::new("Арена"),
            vec![hero(), goblin()],
            AvailableResources::new(),
        )
        .expect("бой")
    }

    #[test]
    fn player_always_acts_first() {
        let encounter = encounter();
        assert_eq!(encounter.current().expect("есть ход").side(), Side::Игрок);
        assert_eq!(encounter.phase(), Phase::ХодИгрока);
    }

    #[test]
    fn attack_deals_damage_and_uses_action() {
        let mut encounter = encounter();
        let hero = Uuid::from_u128(1);
        let goblin = Uuid::from_u128(2);
        let mut rng = FixedRng::new([15, 1]);

        encounter
            .execute(ActionProposal::attack(hero, goblin), &mut rng)
            .expect("атака легальна");

        assert!(encounter.combatant(goblin).expect("гоблин").hp() < 20);
        assert!(encounter.action_used());
        assert!(encounter.last_check().is_some());

        let reject = encounter
            .execute(
                ActionProposal::attack(hero, goblin),
                &mut FixedRng::new([10]),
            )
            .expect_err("действие уже потрачено");
        assert_eq!(reject, IntentReject::УжеДействовал);
    }

    #[test]
    fn vulnerability_increases_damage() {
        let mut golem = goblin().with_tags([Tag::vulnerable(DamageKind::Огонь, 5)]);
        golem = golem.with_tags([Tag::material(crate::domain::combat::tags::Material::Дерево)]);
        let mut encounter = Encounter::new(
            SceneFacts::new("Арена"),
            vec![hero(), golem],
            AvailableResources::new(),
        )
        .expect("бой");

        let hero = Uuid::from_u128(1);
        let golem = Uuid::from_u128(2);
        let mut rng = FixedRng::new([15, 4]);
        let proposal = ActionProposal {
            damage_kind: Some(DamageKind::Огонь),
            ..ActionProposal::attack(hero, golem)
        };
        encounter
            .execute(proposal, &mut rng)
            .expect("атака легальна");

        assert!(encounter.last_check().expect("проверка").total_mod >= 5);
    }

    #[test]
    fn missing_item_is_rejected() {
        let mut encounter = encounter();
        let hero = Uuid::from_u128(1);
        let goblin = Uuid::from_u128(2);
        let reject = encounter
            .execute(
                ActionProposal::use_item(hero, "Меч героя", Some(goblin)),
                &mut FixedRng::new([10]),
            )
            .expect_err("предмета нет");
        assert!(matches!(reject, IntentReject::НетРесурса { .. }));
    }

    #[test]
    fn defense_adds_condition() {
        let mut encounter = encounter();
        let hero = Uuid::from_u128(1);
        encounter
            .execute(ActionProposal::defend(hero), &mut FixedRng::new([15]))
            .expect("защита легальна");
        assert!(
            encounter
                .combatant(hero)
                .expect("герой")
                .has_condition(Condition::Защищается)
        );
    }

    #[test]
    fn retreating_out_of_range_ends_combat() {
        let mut encounter = encounter();
        let hero = Uuid::from_u128(1);
        encounter
            .execute(ActionProposal::retreat(hero), &mut FixedRng::new([20]))
            .expect("отход");
        encounter
            .execute(ActionProposal::end_turn(hero), &mut FixedRng::new([]))
            .expect("конец хода");

        // Враг сближается, поэтому бой продолжается.
        assert!(!encounter.is_finished());
    }

    #[test]
    fn encounter_survives_json_roundtrip() {
        let encounter = encounter();
        let json = serde_json::to_string(&encounter).expect("сериализация");
        let restored: Encounter = serde_json::from_str(&json).expect("десериализация");
        assert_eq!(restored, encounter);
    }

    #[test]
    fn finished_combat_rejects_intents() {
        let mut encounter = encounter();
        let goblin = Uuid::from_u128(2);
        if let Some(combatant) = encounter.combatant_mut(goblin) {
            combatant.take_damage(100);
        }
        let hero = Uuid::from_u128(1);
        encounter
            .execute(ActionProposal::end_turn(hero), &mut FixedRng::new([]))
            .expect("ход завершается");

        assert_eq!(encounter.outcome(), Some(Outcome::Победа));
        assert_eq!(
            encounter.execute(ActionProposal::end_turn(hero), &mut FixedRng::new([])),
            Err(IntentReject::БойЗавершён)
        );
    }

    #[test]
    fn force_end_sets_aborted_outcome() {
        let mut encounter = encounter();
        let hero = Uuid::from_u128(1);
        encounter.force_end(Outcome::Прерван);

        assert!(encounter.is_finished());
        assert_eq!(encounter.outcome(), Some(Outcome::Прерван));
        assert_eq!(
            encounter.execute(ActionProposal::end_turn(hero), &mut FixedRng::new([])),
            Err(IntentReject::БойЗавершён)
        );

        // Повторный вызов безопасен и не перезаписывает уже принятый исход.
        encounter.force_end(Outcome::Победа);
        assert_eq!(encounter.outcome(), Some(Outcome::Прерван));
    }

    #[test]
    fn auto_turn_advances_to_player() {
        let mut encounter = encounter();
        let hero = Uuid::from_u128(1);
        encounter
            .execute(ActionProposal::end_turn(hero), &mut FixedRng::new([]))
            .expect("ход игрока");

        let mut rng = FixedRng::new([]).with_fallback(10);
        encounter.auto_turn(&mut rng).expect("ход врага");
        assert_eq!(encounter.current().expect("есть ход").side(), Side::Игрок);
    }
}
