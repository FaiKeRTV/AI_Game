//! Класс персонажа: роль, стартовое здоровье и снаряжение, ограничения.
//!
//! Класс задаёт, что герой может носить, сколько у него здоровья на первом
//! уровне и какие вещи он получает при создании.

use super::character::Ability;
use super::equipment::{EquipItem, EquipmentError, Rarity, Slot, StatModifier};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Class {
    #[default]
    #[serde(alias = "воин", alias = "warrior", alias = "fighter")]
    Warrior,
    #[serde(alias = "плут", alias = "rogue", alias = "thief")]
    Rogue,
    #[serde(alias = "маг", alias = "mage", alias = "wizard")]
    Mage,
    #[serde(alias = "жрец", alias = "priest", alias = "cleric")]
    Priest,
}

impl Class {
    pub const ALL: [Class; 4] = [Class::Warrior, Class::Rogue, Class::Mage, Class::Priest];

    pub fn label(self) -> &'static str {
        match self {
            Self::Warrior => "Воин",
            Self::Rogue => "Плут",
            Self::Mage => "Маг",
            Self::Priest => "Жрец",
        }
    }

    /// Краткое описание: роль, стартовое оружие, сильная и слабая характеристики.
    pub fn description(self) -> &'static str {
        match self {
            Self::Warrior => {
                "Боец переднего края. Стартовое оружие — длинный меч и щит. \
                 Сильная характеристика: Сила, слабая: Харизма."
            }
            Self::Rogue => {
                "Ловкач и диверсант. Стартовое оружие — два кинжала. \
                 Сильная характеристика: Ловкость, слабая: Телосложение."
            }
            Self::Mage => {
                "Повелитель магии. Стартовое оружие — посох и магический фокус. \
                 Сильная характеристика: Интеллект, слабая: Сила."
            }
            Self::Priest => {
                "Служитель богов. Стартовое оружие — булава, щит и святой символ. \
                 Сильная характеристика: Мудрость, слабая: Ловкость."
            }
        }
    }

    /// Короткая стартовая биография под класс.
    pub fn bio(self, name: &str) -> String {
        let name = if name.trim().is_empty() { "Герой" } else { name.trim() };
        match self {
            Self::Warrior => format!(
                "{name} вырос среди военных лагерей и рано взял в руки меч. \
                 Он пережил осаду, где погибли его товарищи, и поклялся защищать тех, кто слабее. \
                 Сила и выносливость — его опора, но тяжёлый нрав мешает заводить друзей."
            ),
            Self::Rogue => format!(
                "{name} вырос в тесных переулках и научился полагаться на ловкость и хитрость. \
                 Однажды он вскрыл сундук, который не следовало трогать, и с тех пор бежит от долгов. \
                 Быстрые пальцы и острый глаз — его хлеб, но доверие он заслуживает с трудом."
            ),
            Self::Mage => format!(
                "{name} с детства тянулся к древним книгам и запретным формулам. \
                 Его учитель исчез при странных обстоятельствах, оставив лишь обгоревшую тетрадь. \
                 Разум — его оружие, но телесная немощь не раз ставила его на край гибели."
            ),
            Self::Priest => format!(
                "{name} был послушником, пока видение не погнало его из храма в путь. \
                 Он несёт слово своего бога и ищет знамение, что оправдает утрату веры близких. \
                 Мудрость и воля ведут его, но груз сомнений не отпускает."
            ),
        }
    }

    /// Кость здоровья класса.
    pub fn hit_die(self) -> u8 {
        match self {
            Self::Warrior => 10,
            Self::Rogue => 8,
            Self::Mage => 6,
            Self::Priest => 8,
        }
    }

    /// Прирост максимума HP за каждый новый уровень.
    pub fn hp_per_level(self) -> u8 {
        (self.hit_die() / 2).max(1)
    }

    /// Максимум HP на первом уровне.
    pub fn max_hp_level1(self) -> u16 {
        u16::from(self.hit_die())
    }

    /// Базовый класс брони без учёта характеристик.
    pub fn base_ac(self) -> u8 {
        10
    }

    /// Доступна ли вещь этому классу.
    pub fn can_use(self, item: &EquipItem) -> bool {
        item.usable_by(self)
    }

    /// Стартовое снаряжение, уже готовое к надеванию.
    pub fn starting_equipment(self) -> Vec<EquipItem> {
        match self {
            Self::Warrior => vec![
                common("Длинный меч", Slot::MainHand, Ability::Strength, "Клинок воина: тяжёлый, надёжный, бьёт с силой."),
                common("Деревянный щит", Slot::OffHand, Ability::Constitution, "Щит из дуба: гасит удары и придаёт стойкости."),
                common("Кожаный доспех", Slot::Body, Ability::Constitution, "Простой доспех из выделанной кожи."),
            ],
            Self::Rogue => vec![
                common("Кинжал", Slot::MainHand, Ability::Dexterity, "Короткий клинок для быстрых ударов вблизи."),
                common("Кинжал", Slot::OffHand, Ability::Dexterity, "Второй кинжал: ещё один быстрый удар."),
                common("Кожаная куртка", Slot::Body, Ability::Dexterity, "Лёгкая куртка, не стесняет движений."),
            ],
            Self::Mage => vec![
                common("Посох", Slot::MainHand, Ability::Intelligence, "Деревянный посох, направляет магию."),
                common("Мантия", Slot::Body, Ability::Intelligence, "Простая мантия мага, помогает сосредоточиться."),
                focused("Магический фокус", Slot::OffHand, Ability::Wisdom, "Кристалл-фокус: усиливает волю к магии."),
            ],
            Self::Priest => vec![
                common("Булава", Slot::MainHand, Ability::Wisdom, "Простое оружие служителя богов."),
                common("Деревянный щит", Slot::OffHand, Ability::Constitution, "Щит из дуба: гасит удары и придаёт стойкости."),
                common("Роба", Slot::Body, Ability::Wisdom, "Скромная роба жреца."),
                common("Святой символ", Slot::Accessory, Ability::Wisdom, "Освящённый символ, укрепляет молитву."),
            ],
        }
    }
}

fn common(name: &str, slot: Slot, ability: Ability, description: &str) -> EquipItem {
    EquipItem::new(
        name,
        slot,
        Rarity::Common,
        false,
        vec![StatModifier::new(ability, 1)],
        description,
        "",
        Vec::new(),
        0.0,
    )
    .expect("обычная вещь с +1 всегда валидна")
}

fn focused(name: &str, slot: Slot, ability: Ability, description: &str) -> EquipItem {
    EquipItem::new(
        name,
        slot,
        Rarity::Common,
        false,
        vec![StatModifier::new(ability, 1)],
        description,
        "",
        vec![Class::Mage, Class::Priest],
        0.0,
    )
    .expect("магический фокус с +1 валиден")
}

/// Заготовка героя, выбранная игроком в меню создания персонажа.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CharacterBuild {
    pub name: String,
    pub class: Class,
    #[serde(default)]
    pub bio: String,
}

impl CharacterBuild {
    pub fn new(name: impl Into<String>, class: Class) -> Self {
        let name = name.into();
        let bio = class.bio(&name);
        Self { name, class, bio }
    }
}

/// Проверяет, что вещь совместима с классом (для понятных ошибок в UI).
pub fn ensure_usable(class: Class, item: &EquipItem) -> Result<(), EquipmentError> {
    item.check_class(class)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_class_has_starting_equipment_for_main_slot() {
        for class in Class::ALL {
            let items = class.starting_equipment();
            assert!(!items.is_empty(), "у класса {class:?} есть стартовое снаряжение");
            assert!(
                items.iter().all(|item| class.can_use(item)),
                "стартовое снаряжение доступно классу"
            );
        }
    }

    #[test]
    fn mage_focus_is_restricted() {
        let focus = Class::Mage
            .starting_equipment()
            .into_iter()
            .find(|item| item.name() == "Магический фокус")
            .expect("фокус есть");
        assert!(Class::Mage.can_use(&focus));
        assert!(!Class::Warrior.can_use(&focus));
    }

    #[test]
    fn bio_mentions_name() {
        let bio = Class::Rogue.bio("Тень");
        assert!(bio.contains("Тень"));
    }
}
