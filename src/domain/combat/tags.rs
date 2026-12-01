//! Теги существ и материалов: уязвимости, сопротивления и иммунитеты.
//!
//! Модификаторы боя выводятся из тегов, а не из текста ИИ: деревянный голем
//! уязвим к огню потому, что у него тег `Материал(Дерево)`, а не потому, что
//! Мастер так решил в очередном ответе.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Material {
    Плоть,
    Дерево,
    Камень,
    Металл,
    Кость,
    Растение,
    Призрак,
    Стекло,
}

impl Material {
    pub fn label(self) -> &'static str {
        match self {
            Self::Плоть => "плоть",
            Self::Дерево => "дерево",
            Self::Камень => "камень",
            Self::Металл => "металл",
            Self::Кость => "кость",
            Self::Растение => "растение",
            Self::Призрак => "призрак",
            Self::Стекло => "стекло",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DamageKind {
    Огонь,
    Холод,
    Электричество,
    Яд,
    Дробящий,
    Режущий,
    Колющий,
    Свет,
    Тьма,
}

impl DamageKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Огонь => "огонь",
            Self::Холод => "холод",
            Self::Электричество => "электричество",
            Self::Яд => "яд",
            Self::Дробящий => "дробящий",
            Self::Режущий => "режущий",
            Self::Колющий => "колющий",
            Self::Свет => "свет",
            Self::Тьма => "тьма",
        }
    }
}

/// Свойство существа, из которого выводятся ситуативные модификаторы.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tag {
    Материал(Material),
    Уязвимость { kind: DamageKind, bonus: i8 },
    Сопротивление { kind: DamageKind, malus: i8 },
    Иммунитет { kind: DamageKind },
    Особенность(String),
}

impl Tag {
    pub fn material(material: Material) -> Self {
        Self::Материал(material)
    }

    pub fn vulnerable(kind: DamageKind, bonus: i8) -> Self {
        Self::Уязвимость {
            kind,
            bonus: bonus.max(1),
        }
    }

    pub fn resistant(kind: DamageKind, malus: i8) -> Self {
        Self::Сопротивление {
            kind,
            malus: malus.max(1),
        }
    }

    pub fn immune(kind: DamageKind) -> Self {
        Self::Иммунитет { kind }
    }

    pub fn feature(text: impl Into<String>) -> Self {
        Self::Особенность(text.into())
    }

    /// Бонус к проверке и урону, если цель уязвима к виду воздействия.
    pub fn vulnerability_bonus(&self, kind: DamageKind) -> i8 {
        match self {
            Self::Уязвимость { kind: k, bonus } if *k == kind => *bonus,
            _ => 0,
        }
    }

    /// Штраф, если цель сопротивляется виду воздействия.
    pub fn resistance_malus(&self, kind: DamageKind) -> i8 {
        match self {
            Self::Сопротивление { kind: k, malus } if *k == kind => *malus,
            _ => 0,
        }
    }

    pub fn immunity(&self, kind: DamageKind) -> bool {
        matches!(self, Self::Иммунитет { kind: k } if *k == kind)
    }

    pub fn label(&self) -> String {
        match self {
            Self::Материал(material) => format!("материал: {}", material.label()),
            Self::Уязвимость { kind, bonus } => {
                format!("уязвимость к {} +{bonus}", kind.label())
            }
            Self::Сопротивление { kind, malus } => {
                format!("сопротивление {} −{malus}", kind.label())
            }
            Self::Иммунитет { kind } => format!("иммунитет к {}", kind.label()),
            Self::Особенность(text) => text.clone(),
        }
    }
}

/// Состояние, влияющее на броски и на доступные действия.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Condition {
    СбитСНог,
    Ослеплён,
    Схвачен,
    Оглушён,
    Отравлен,
    Истощён,
    Защищается,
}

impl Condition {
    pub fn label(self) -> &'static str {
        match self {
            Self::СбитСНог => "сбит с ног",
            Self::Ослеплён => "ослеплён",
            Self::Схвачен => "схвачен",
            Self::Оглушён => "оглушён",
            Self::Отравлен => "отравлен",
            Self::Истощён => "истощён",
            Self::Защищается => "защищается",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vulnerability_matches_only_its_kind() {
        let tag = Tag::vulnerable(DamageKind::Огонь, 5);
        assert_eq!(tag.vulnerability_bonus(DamageKind::Огонь), 5);
        assert_eq!(tag.vulnerability_bonus(DamageKind::Холод), 0);
        assert!(!tag.immunity(DamageKind::Огонь));
    }

    #[test]
    fn immunity_is_separate_from_resistance() {
        let immune = Tag::immune(DamageKind::Огонь);
        assert!(immune.immunity(DamageKind::Огонь));
        assert_eq!(immune.resistance_malus(DamageKind::Огонь), 0);
    }

    #[test]
    fn labels_are_human_readable() {
        assert!(Tag::material(Material::Дерево).label().contains("дерево"));
        assert!(Tag::resistant(DamageKind::Холод, 3).label().contains('3'));
    }
}
