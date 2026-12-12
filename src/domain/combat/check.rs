//! Проверка действия: DC, модификаторы с причинами, градация и результат.

use crate::domain::character::Ability;

use super::tags::Condition;

/// Откуда взялся модификатор. Нужен UI, чтобы объяснить бросок.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModifierSource {
    СложностьЦели,
    ЗонаУдара,
    Уязвимость,
    Сопротивление,
    Иммунитет,
    Состояние,
    Окружение,
    Снаряжение,
    Усталость,
    Импровизация,
}

impl ModifierSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::СложностьЦели => "сила цели",
            Self::ЗонаУдара => "зона удара",
            Self::Уязвимость => "уязвимость",
            Self::Сопротивление => "сопротивление",
            Self::Иммунитет => "иммунитет",
            Self::Состояние => "состояние",
            Self::Окружение => "окружение",
            Self::Снаряжение => "снаряжение",
            Self::Усталость => "усталость",
            Self::Импровизация => "импровизация",
        }
    }
}

/// Один ситуативный модификатор с человекочитаемой причиной.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Modifier {
    pub value: i8,
    pub reason: String,
    pub source: ModifierSource,
}

impl Modifier {
    pub fn new(value: i8, reason: impl Into<String>, source: ModifierSource) -> Self {
        Self {
            value,
            reason: reason.into(),
            source,
        }
    }
}

/// Полная спецификация броска: что кидаем и что прибавляем.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CheckSpec {
    pub ability: Ability,
    pub dc: u8,
    pub modifiers: Vec<Modifier>,
    pub advantage: bool,
    pub disadvantage: bool,
    /// Если true — действие требует критического успеха (20 на кубе или total - DC >= 10).
    /// Обычный успех (total >= DC, но не крит) считается провалом.
    /// Используется для невозможных действий: воскрешение, убийство гораздо сильнеего врага
    /// незаметно и т.п.
    pub requires_crit: bool,
}

impl CheckSpec {
    pub fn new(ability: Ability, dc: u8) -> Self {
        Self {
            ability,
            dc,
            modifiers: Vec::new(),
            advantage: false,
            disadvantage: false,
            requires_crit: false,
        }
    }

    pub fn with_requires_crit(mut self, requires_crit: bool) -> Self {
        self.requires_crit = requires_crit;
        self
    }

    pub fn add(&mut self, modifier: Modifier) {
        if modifier.value != 0 {
            self.modifiers.push(modifier);
        }
    }

    /// Сумма модификаторов с клампом, чтобы бросок не терял смысл.
    pub fn total_modifier(&self) -> i8 {
        let sum: i16 = self.modifiers.iter().map(|m| i16::from(m.value)).sum();
        sum.clamp(-15, 10) as i8
    }
}

/// Насколько действие удалось.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Grade {
    КритУспех,
    Успех,
    ЧастичныйУспех,
    Провал,
    КритПровал,
}

impl Grade {
    pub fn is_success(self) -> bool {
        matches!(self, Self::КритУспех | Self::Успех | Self::ЧастичныйУспех)
    }

    pub fn is_crit(self) -> bool {
        matches!(self, Self::КритУспех)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::КритУспех => "критический успех",
            Self::Успех => "успех",
            Self::ЧастичныйУспех => "частичный успех",
            Self::Провал => "провал",
            Self::КритПровал => "критический провал",
        }
    }
}

/// Всё, что движок посчитал и применил; нарратор пересказывает это как факты.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActionResult {
    pub roll: u8,
    pub ability_mod: i8,
    pub total_mod: i8,
    pub total: i16,
    pub dc: u8,
    pub grade: Grade,
    pub damage: u16,
    pub conditions_applied: Vec<Condition>,
    pub range_change: Option<super::scene::Range>,
    pub resource_spent: bool,
}

impl ActionResult {
    /// Строка расчёта для UI и нарратора: `d20 12 + 3 − 6 + 2 = 11 против 16 — провал`.
    pub fn breakdown(&self, spec: &CheckSpec) -> String {
        let mut text = format!("d20 {} {:+#}", self.roll, self.ability_mod);
        for modifier in &spec.modifiers {
            text.push_str(&format!(" {:+#} ({})", modifier.value, modifier.reason));
        }
        text.push_str(&format!(
            " = {} против {} — {}",
            self.total,
            self.dc,
            self.grade.label()
        ));
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_modifier_is_clamped() {
        let mut spec = CheckSpec::new(Ability::Strength, 15);
        spec.add(Modifier::new(
            -20,
            "невозможно",
            ModifierSource::СложностьЦели,
        ));
        assert_eq!(spec.total_modifier(), -15);

        let mut spec = CheckSpec::new(Ability::Strength, 15);
        spec.add(Modifier::new(30, "читерство", ModifierSource::Уязвимость));
        assert_eq!(spec.total_modifier(), 10);
    }

    #[test]
    fn zero_modifiers_are_not_stored() {
        let mut spec = CheckSpec::new(Ability::Strength, 15);
        spec.add(Modifier::new(0, "ничего", ModifierSource::Окружение));
        assert!(spec.modifiers.is_empty());
    }

    #[test]
    fn breakdown_contains_roll_dc_and_verdict() {
        let spec = CheckSpec::new(Ability::Strength, 16);
        let result = ActionResult {
            roll: 12,
            ability_mod: 3,
            total_mod: -6,
            total: 9,
            dc: 16,
            grade: Grade::Провал,
            damage: 0,
            conditions_applied: Vec::new(),
            range_change: None,
            resource_spent: false,
        };
        let text = result.breakdown(&spec);
        assert!(text.contains("d20 12"));
        assert!(text.contains("16"));
        assert!(text.contains("провал"));
    }
}
