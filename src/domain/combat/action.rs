//! Намерение бойца: свободный замысел, приведённый к структуре.
//!
//! ИИ заполняет `ActionProposal`, но не называет ни DC, ни урон, ни
//! модификаторы. Всё, что можно посчитать, считает движок.

use uuid::Uuid;

use crate::domain::character::Ability;

use super::tags::DamageKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ActionKind {
    #[serde(alias = "attack", alias = "ударить", alias = "удар")]
    Атака,
    #[serde(alias = "aimed", alias = "aimed_attack", alias = "прицельный_удар")]
    ПрицельныйУдар,
    #[serde(alias = "grapple", alias = "захват")]
    Захват,
    #[serde(alias = "shove", alias = "толчок")]
    Толчок,
    #[serde(alias = "defend", alias = "block", alias = "блок")]
    Защита,
    #[serde(alias = "approach", alias = "сблизиться")]
    Сблизиться,
    #[serde(alias = "retreat", alias = "отступить")]
    Отступить,
    #[serde(alias = "use_item", alias = "использовать_предмет")]
    ИспользоватьПредмет,
    #[serde(alias = "cast", alias = "spell", alias = "применить_силу")]
    ПрименитьСилу,
    #[serde(alias = "talk", alias = "переговоры")]
    Переговоры,
    #[serde(alias = "improvise", alias = "импровизация")]
    Импровизация,
    #[serde(alias = "end_turn", alias = "завершить_ход")]
    ЗавершитьХод,
}

impl ActionKind {
    /// Базовая сложность действия до модификаторов.
    pub fn base_dc(self) -> u8 {
        match self {
            Self::Атака => 10,
            Self::ПрицельныйУдар => 13,
            Self::Захват | Self::Толчок => 12,
            Self::Защита => 10,
            Self::Сблизиться | Self::Отступить => 8,
            Self::ИспользоватьПредмет | Self::ПрименитьСилу => 12,
            Self::Переговоры => 14,
            Self::Импровизация => 13,
            Self::ЗавершитьХод => 0,
        }
    }

    pub fn is_offensive(self) -> bool {
        matches!(
            self,
            Self::Атака
                | Self::ПрицельныйУдар
                | Self::Захват
                | Self::Толчок
                | Self::ПрименитьСилу
                | Self::ИспользоватьПредмет
        )
    }

    pub fn requires_target(self) -> bool {
        matches!(
            self,
            Self::Атака
                | Self::ПрицельныйУдар
                | Self::Захват
                | Self::Толчок
                | Self::Переговоры
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Атака => "атака",
            Self::ПрицельныйУдар => "прицельный удар",
            Self::Захват => "захват",
            Self::Толчок => "толчок",
            Self::Защита => "защита",
            Self::Сблизиться => "сближение",
            Self::Отступить => "отступление",
            Self::ИспользоватьПредмет => "использование предмета",
            Self::ПрименитьСилу => "применение силы",
            Self::Переговоры => "переговоры",
            Self::Импровизация => "импровизация",
            Self::ЗавершитьХод => "конец хода",
        }
    }

    /// Разбирает свободный ключ из ответа ИИ: `attack`, `aimed`, `ударить`.
    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_lowercase().as_str() {
            "атака" | "attack" | "ударить" | "удар" | "strike" => Some(Self::Атака),
            "прицельный_удар" | "aimed" | "aimed_attack" | "aim" => {
                Some(Self::ПрицельныйУдар)
            }
            "захват" | "grapple" | "grab" => Some(Self::Захват),
            "толчок" | "shove" | "push" => Some(Self::Толчок),
            "защита" | "defend" | "block" | "dodge" => Some(Self::Защита),
            "сблизиться" | "approach" | "close_in" => Some(Self::Сблизиться),
            "отступить" | "retreat" | "back_off" => Some(Self::Отступить),
            "использовать_предмет" | "use_item" | "item" => {
                Some(Self::ИспользоватьПредмет)
            }
            "применить_силу" | "cast" | "spell" | "power" => Some(Self::ПрименитьСилу),
            "переговоры" | "talk" | "parley" => Some(Self::Переговоры),
            "импровизация" | "improvise" | "other" => Some(Self::Импровизация),
            "завершить_ход" | "end_turn" | "wait" => Some(Self::ЗавершитьХод),
            _ => None,
        }
    }
}

/// Зона прицельного удара: чем меньше цель, тем сложнее попасть.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Zone {
    Голова,
    Рука,
    Нога,
    Корпус,
}

impl Zone {
    pub fn penalty(self) -> i8 {
        match self {
            Self::Голова => -6,
            Self::Рука => -4,
            Self::Нога => -3,
            Self::Корпус => -1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Голова => "голова",
            Self::Рука => "рука",
            Self::Нога => "нога",
            Self::Корпус => "корпус",
        }
    }
}

/// Ссылка на ресурс, который обязан существовать в состоянии.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind")]
pub enum ResourceRef {
    #[serde(rename = "item")]
    Предмет { name: String },
    #[serde(rename = "spell")]
    Заклинание { name: String },
    #[serde(rename = "scene")]
    ОбъектСцены { name: String },
}

impl ResourceRef {
    pub fn name(&self) -> &str {
        match self {
            Self::Предмет { name } | Self::Заклинание { name } | Self::ОбъектСцены { name } => {
                name
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActionProposal {
    pub actor: Uuid,
    pub kind: ActionKind,
    pub target: Option<Uuid>,
    pub ability: Ability,
    pub zone: Option<Zone>,
    pub resource: Option<ResourceRef>,
    pub damage_kind: Option<DamageKind>,
    pub goal: String,
    /// Если true — действие требует критического успеха (например, убийство гораздо
    /// сильнеего врага незаметно, использование силы воскрешения и т.п.).
    /// В бою движок сам определяет это на основе контекста.
    #[serde(default)]
    pub requires_crit: bool,
}

impl ActionProposal {
    pub fn attack(actor: Uuid, target: Uuid) -> Self {
        Self::simple(actor, ActionKind::Атака, Some(target), Ability::Strength)
    }

    pub fn aimed(actor: Uuid, target: Uuid, zone: Zone) -> Self {
        Self {
            zone: Some(zone),
            ..Self::simple(
                actor,
                ActionKind::ПрицельныйУдар,
                Some(target),
                Ability::Dexterity,
            )
        }
    }

    pub fn grapple(actor: Uuid, target: Uuid) -> Self {
        Self::simple(actor, ActionKind::Захват, Some(target), Ability::Strength)
    }

    pub fn shove(actor: Uuid, target: Uuid) -> Self {
        Self::simple(actor, ActionKind::Толчок, Some(target), Ability::Strength)
    }

    pub fn defend(actor: Uuid) -> Self {
        Self::simple(actor, ActionKind::Защита, None, Ability::Dexterity)
    }

    pub fn approach(actor: Uuid) -> Self {
        Self::simple(actor, ActionKind::Сблизиться, None, Ability::Dexterity)
    }

    pub fn retreat(actor: Uuid) -> Self {
        Self::simple(actor, ActionKind::Отступить, None, Ability::Dexterity)
    }

    pub fn end_turn(actor: Uuid) -> Self {
        Self::simple(actor, ActionKind::ЗавершитьХод, None, Ability::Dexterity)
    }

    pub fn use_item(actor: Uuid, name: impl Into<String>, target: Option<Uuid>) -> Self {
        Self {
            resource: Some(ResourceRef::Предмет { name: name.into() }),
            ..Self::simple(
                actor,
                ActionKind::ИспользоватьПредмет,
                target,
                Ability::Dexterity,
            )
        }
    }

    pub fn cast(
        actor: Uuid,
        name: impl Into<String>,
        target: Option<Uuid>,
        kind: Option<DamageKind>,
    ) -> Self {
        Self {
            resource: Some(ResourceRef::Заклинание { name: name.into() }),
            damage_kind: kind,
            ..Self::simple(
                actor,
                ActionKind::ПрименитьСилу,
                target,
                Ability::Intelligence,
            )
        }
    }

    pub fn improvise(actor: Uuid, target: Option<Uuid>, goal: impl Into<String>) -> Self {
        Self {
            goal: goal.into(),
            ..Self::simple(actor, ActionKind::Импровизация, target, Ability::Dexterity)
        }
    }

    fn simple(actor: Uuid, kind: ActionKind, target: Option<Uuid>, ability: Ability) -> Self {
        Self {
            actor,
            kind,
            target,
            ability,
            zone: None,
            resource: None,
            damage_kind: None,
            goal: String::new(),
            requires_crit: false,
        }
    }
}

/// Почему действие не принято. Отказ не тратит ход.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IntentReject {
    #[error("бой уже завершён")]
    БойЗавершён,
    #[error("сейчас не ход этого бойца")]
    НеТотХод,
    #[error("действие уже потрачено")]
    УжеДействовал,
    #[error("боец не найден")]
    НеизвестныйУчастник,
    #[error("боец уже мёртв")]
    УчастникМёртв,
    #[error("цель не найдена")]
    НеизвестнаяЦель,
    #[error("цель уже мертва")]
    ЦельМертва,
    #[error("цель на той же стороне")]
    ЦельСвой,
    #[error("не указана цель")]
    НеУказанаЦель,
    #[error("не указана зона прицельного удара")]
    НеУказанаЗона,
    #[error("цель вне дистанции удара")]
    ВнеДистанции,
    #[error("нет ресурса: {what}")]
    НетРесурса { what: String },
    #[error("ресурс исчерпан: {what}")]
    РесурсИсчерпан { what: String },
    #[error("не хватает маны: нужно {cost}")]
    НехватаетМаны { cost: u16 },
    #[error("действие невозможно: {why}")]
    НевозможноСостояние { why: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_dc_grows_with_difficulty() {
        assert!(ActionKind::ПрицельныйУдар.base_dc() > ActionKind::Атака.base_dc());
        assert!(ActionKind::Импровизация.base_dc() > ActionKind::Сблизиться.base_dc());
    }

    #[test]
    fn zone_penalties_are_ordered() {
        assert!(Zone::Голова.penalty() < Zone::Нога.penalty());
        assert!(Zone::Нога.penalty() < Zone::Корпус.penalty());
    }

    #[test]
    fn resource_ref_roundtrips_through_json() {
        let value = ResourceRef::Предмет {
            name: "Топор".to_owned(),
        };
        let json = serde_json::to_string(&value).expect("сериализация");
        assert!(json.contains("\"kind\":\"item\""));
        let back: ResourceRef = serde_json::from_str(&json).expect("десериализация");
        assert_eq!(back, value);
    }

    #[test]
    fn kind_parses_english_and_russian_keys() {
        assert_eq!(ActionKind::from_key("attack"), Some(ActionKind::Атака));
        assert_eq!(
            ActionKind::from_key("Прицельный_удар"),
            Some(ActionKind::ПрицельныйУдар)
        );
        assert_eq!(ActionKind::from_key("нет такого"), None);
    }
}
