//! Намерение бойца — объект-команда: сам проверяет легальность.

use uuid::Uuid;

use super::encounter::Encounter;
use super::grid::Pos;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ActionKind {
    Атака,
    Рывок,
    Отход,
    Уклонение,
    ЗавершитьХод,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CombatIntent {
    pub actor: Uuid,
    pub action: ActionKind,
    pub target: Option<Uuid>,
    pub destination: Option<Pos>,
}

impl CombatIntent {
    pub fn attack(actor: Uuid, target: Uuid) -> Self {
        Self {
            actor,
            action: ActionKind::Атака,
            target: Some(target),
            destination: None,
        }
    }

    pub fn dash(actor: Uuid, destination: Pos) -> Self {
        Self {
            actor,
            action: ActionKind::Рывок,
            target: None,
            destination: Some(destination),
        }
    }

    pub fn retreat(actor: Uuid, destination: Pos) -> Self {
        Self {
            actor,
            action: ActionKind::Отход,
            target: None,
            destination: Some(destination),
        }
    }

    pub fn dodge(actor: Uuid) -> Self {
        Self {
            actor,
            action: ActionKind::Уклонение,
            target: None,
            destination: None,
        }
    }

    pub fn end_turn(actor: Uuid) -> Self {
        Self {
            actor,
            action: ActionKind::ЗавершитьХод,
            target: None,
            destination: None,
        }
    }

    pub fn is_legal(&self, encounter: &Encounter) -> Result<(), IntentReject> {
        crate::rules::combat::legality::check(encounter, self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IntentReject {
    #[error("бой уже завершён")]
    CombatFinished,
    #[error("сейчас не ход этого бойца")]
    NotCurrentActor,
    #[error("действие уже потрачено")]
    AlreadyActed,
    #[error("боец не найден")]
    UnknownActor,
    #[error("цель не найдена")]
    UnknownTarget,
    #[error("цель уже мертва")]
    TargetDead,
    #[error("цель на той же стороне")]
    TargetIsAlly,
    #[error("цель вне дальности удара")]
    OutOfRange,
    #[error("нет линии видимости")]
    NoLineOfSight,
    #[error("клетка недостижима за оставшееся движение")]
    Unreachable,
    #[error("клетка занята")]
    Occupied,
    #[error("не указана цель или клетка назначения")]
    MissingTarget,
}
