//! Снаряжение: редкость, слоты, модификаторы характеристик и набор надетого.
//!
//! Инварианты: модификаторы вещи не выходят за пределы её редкости,
//! уникальная вещь всегда имеет и бонус, и изъян. Слот «кольцо» вмещает две вещи.

use super::character::Ability;
use super::class::Class;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Rarity {
    #[default]
    #[serde(alias = "обычная", alias = "white")]
    Common,
    #[serde(alias = "необычная", alias = "green")]
    Uncommon,
    #[serde(alias = "редкая", alias = "blue")]
    Rare,
    #[serde(alias = "эпическая", alias = "purple")]
    Epic,
    #[serde(alias = "легендарная", alias = "orange")]
    Legendary,
    #[serde(alias = "уникальная", alias = "unique")]
    Unique,
}

impl Rarity {
    pub const ALL: [Rarity; 6] = [
        Rarity::Common,
        Rarity::Uncommon,
        Rarity::Rare,
        Rarity::Epic,
        Rarity::Legendary,
        Rarity::Unique,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Common => "Обычная",
            Self::Uncommon => "Необычная",
            Self::Rare => "Редкая",
            Self::Epic => "Эпическая",
            Self::Legendary => "Легендарная",
            Self::Unique => "Уникальная",
        }
    }

    /// Пределы суммарного модификатора на одну вещь (минимум, максимум).
    pub fn modifier_bounds(self) -> (i8, i8) {
        match self {
            Self::Common => (0, 1),
            Self::Uncommon => (-1, 2),
            Self::Rare => (-2, 3),
            Self::Epic => (-2, 4),
            Self::Legendary => (-3, 5),
            Self::Unique => (-9, 9),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Slot {
    #[serde(alias = "голова")]
    Head,
    #[serde(alias = "тело")]
    Body,
    #[default]
    #[serde(alias = "основная рука", alias = "main")]
    MainHand,
    #[serde(alias = "вторая рука", alias = "off")]
    OffHand,
    #[serde(alias = "перчатки")]
    Gloves,
    #[serde(alias = "пояс")]
    Belt,
    #[serde(alias = "ноги")]
    Legs,
    #[serde(alias = "аксессуар")]
    Accessory,
    #[serde(alias = "кольцо")]
    Ring,
}

impl Slot {
    pub const ALL: [Slot; 9] = [
        Slot::Head,
        Slot::Body,
        Slot::MainHand,
        Slot::OffHand,
        Slot::Gloves,
        Slot::Belt,
        Slot::Legs,
        Slot::Accessory,
        Slot::Ring,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Head => "Голова",
            Self::Body => "Тело",
            Self::MainHand => "Основная рука",
            Self::OffHand => "Вторая рука",
            Self::Gloves => "Перчатки",
            Self::Belt => "Пояс",
            Self::Legs => "Ноги",
            Self::Accessory => "Аксессуар",
            Self::Ring => "Кольцо",
        }
    }

    /// Сколько вещей влезает в слот (кольца — два).
    pub fn capacity(self) -> usize {
        if matches!(self, Slot::Ring) { 2 } else { 1 }
    }

    pub fn is_ring(self) -> bool {
        matches!(self, Slot::Ring)
    }
}

/// Угадывает слот по названию предмета: нужно, чтобы лут от Мастера
/// (например, «Прочные сапоги») становился надеваемым снаряжением.
pub fn slot_from_name(name: &str) -> Option<Slot> {
    let lower = name.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|needle| lower.contains(needle));

    if has(&["сапог", "ботин", "туфл", "валенк", "обувь"]) {
        Some(Slot::Legs)
    } else if has(&["шлем", "капюшон", "венец", "шляпа", "шапк", "маск"]) {
        Some(Slot::Head)
    } else if has(&["перчат", "рукавиц", "наруч"]) {
        Some(Slot::Gloves)
    } else if has(&["пояс", "ремень", "подсумок", "кушак"]) {
        Some(Slot::Belt)
    } else if has(&["кольцо", "перстен"]) {
        Some(Slot::Ring)
    } else if has(&["амулет", "медальон", "талисман", "символ", "подвеск", "ожерел"]) {
        Some(Slot::Accessory)
    } else if has(&["щит", "фокус", "гримуар", "тотем"]) {
        Some(Slot::OffHand)
    } else if has(&[
        "меч", "топор", "посох", "кинжал", "лук", "рапир", "булава", "молот", "копь", "клинок",
        "секир", "палиц", "дубин", "серп", "ятарган",
    ]) {
        Some(Slot::MainHand)
    } else if has(&[
        "доспех", "брон", "мантия", "роба", "куртка", "плащ", "рубах", "кольчуг", "латы",
        "кирас", "туник",
    ]) {
        Some(Slot::Body)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StatModifier {
    pub ability: Ability,
    pub amount: i8,
}

impl StatModifier {
    pub fn new(ability: Ability, amount: i8) -> Self {
        Self { ability, amount }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EquipmentError {
    #[error("у предмета пустое имя")]
    EmptyName,
    #[error("суммарный модификатор {total:+} вне пределов редкости «{rarity}» ({min:+}..={max:+})")]
    ModifierOutOfBounds {
        total: i8,
        rarity: &'static str,
        min: i8,
        max: i8,
    },
    #[error("уникальная вещь должна иметь и бонус, и изъян")]
    UniqueNeedsFlaw,
    #[error("класс «{class}» не может использовать «{item}»")]
    ClassRestricted {
        class: &'static str,
        item: String,
    },
}

/// Носимая вещь: тип, редкость, уникальность, вес и модификаторы характеристик.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EquipItem {
    name: String,
    slot: Slot,
    rarity: Rarity,
    #[serde(default)]
    unique: bool,
    #[serde(default)]
    modifiers: Vec<StatModifier>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    history: String,
    /// Классы, которым доступна вещь; пусто — доступна всем.
    #[serde(default)]
    restricted_to: Vec<Class>,
    /// Вес предмета (учитывается для общего веса персонажа, но не для грузоподъёмности сумки).
    #[serde(default)]
    weight: f32,
}

impl EquipItem {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        slot: Slot,
        rarity: Rarity,
        unique: bool,
        modifiers: Vec<StatModifier>,
        description: impl Into<String>,
        history: impl Into<String>,
        restricted_to: Vec<Class>,
        weight: f32,
    ) -> Result<Self, EquipmentError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(EquipmentError::EmptyName);
        }
        validate_modifiers(rarity, unique, &modifiers)?;
        Ok(Self {
            name,
            slot,
            rarity,
            unique,
            modifiers,
            description: description.into(),
            history: history.into(),
            restricted_to,
            weight,
        })
    }

    /// Простая вещь без модификаторов (обычная редкость).
    pub fn plain(name: impl Into<String>, slot: Slot) -> Result<Self, EquipmentError> {
        Self::new(name, slot, Rarity::Common, false, Vec::new(), "", "", Vec::new(), 0.0)
    }

    /// Простая вещь с описанием (для лута от Мастера).
    pub fn plain_with(
        name: impl Into<String>,
        slot: Slot,
        description: impl Into<String>,
    ) -> Result<Self, EquipmentError> {
        Self::new(
            name,
            slot,
            Rarity::Common,
            false,
            Vec::new(),
            description,
            "",
            Vec::new(),
            0.0,
        )
    }

    /// Простая вещь с описанием и весом.
    pub fn plain_with_weight(
        name: impl Into<String>,
        slot: Slot,
        description: impl Into<String>,
        weight: f32,
    ) -> Result<Self, EquipmentError> {
        Self::new(
            name,
            slot,
            Rarity::Common,
            false,
            Vec::new(),
            description,
            "",
            Vec::new(),
            weight,
        )
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn slot(&self) -> Slot {
        self.slot
    }

    pub fn rarity(&self) -> Rarity {
        self.rarity
    }

    pub fn is_unique(&self) -> bool {
        self.unique
    }

    pub fn modifiers(&self) -> &[StatModifier] {
        &self.modifiers
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn history(&self) -> &str {
        &self.history
    }

    pub fn restricted_to(&self) -> &[Class] {
        &self.restricted_to
    }

    /// Вес предмета.
    pub fn weight(&self) -> f32 {
        self.weight
    }

    /// Может ли класс использовать вещь.
    pub fn usable_by(&self, class: Class) -> bool {
        self.restricted_to.is_empty() || self.restricted_to.contains(&class)
    }

    pub fn total_modifier(&self) -> i16 {
        self.modifiers.iter().map(|m| i16::from(m.amount)).sum()
    }

    pub fn check_class(&self, class: Class) -> Result<(), EquipmentError> {
        if self.usable_by(class) {
            Ok(())
        } else {
            Err(EquipmentError::ClassRestricted {
                class: class.label(),
                item: self.name.clone(),
            })
        }
    }
}

fn validate_modifiers(
    rarity: Rarity,
    unique: bool,
    modifiers: &[StatModifier],
) -> Result<(), EquipmentError> {
    let positives: i16 = modifiers
        .iter()
        .filter(|m| m.amount > 0)
        .map(|m| i16::from(m.amount))
        .sum();
    let negatives: i16 = modifiers
        .iter()
        .filter(|m| m.amount < 0)
        .map(|m| i16::from(m.amount))
        .sum();
    let total = positives + negatives;

    if unique {
        if positives <= 0 || negatives >= 0 {
            return Err(EquipmentError::UniqueNeedsFlaw);
        }
        return Ok(());
    }

    let (min, max) = rarity.modifier_bounds();
    let out_of_bounds = total < i16::from(min)
        || total > i16::from(max)
        || modifiers.iter().any(|m| m.amount > max);
    if out_of_bounds {
        return Err(EquipmentError::ModifierOutOfBounds {
            total: total.clamp(i16::from(i8::MIN), i16::from(i8::MAX)) as i8,
            rarity: rarity.label(),
            min,
            max,
        });
    }
    Ok(())
}

/// Надетое на персонажа снаряжение: по одной вещи на слот, два кольца.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Equipment {
    #[serde(default)]
    head: Option<EquipItem>,
    #[serde(default)]
    body: Option<EquipItem>,
    #[serde(default)]
    main_hand: Option<EquipItem>,
    #[serde(default)]
    off_hand: Option<EquipItem>,
    #[serde(default)]
    gloves: Option<EquipItem>,
    #[serde(default)]
    belt: Option<EquipItem>,
    #[serde(default)]
    legs: Option<EquipItem>,
    #[serde(default)]
    accessory: Option<EquipItem>,
    #[serde(default)]
    rings: [Option<EquipItem>; 2],
}

impl Equipment {
    pub fn new() -> Self {
        Self::default()
    }

    fn field(&self, slot: Slot) -> Option<&Option<EquipItem>> {
        match slot {
            Slot::Head => Some(&self.head),
            Slot::Body => Some(&self.body),
            Slot::MainHand => Some(&self.main_hand),
            Slot::OffHand => Some(&self.off_hand),
            Slot::Gloves => Some(&self.gloves),
            Slot::Belt => Some(&self.belt),
            Slot::Legs => Some(&self.legs),
            Slot::Accessory => Some(&self.accessory),
            Slot::Ring => None,
        }
    }

    fn field_mut(&mut self, slot: Slot) -> Option<&mut Option<EquipItem>> {
        match slot {
            Slot::Head => Some(&mut self.head),
            Slot::Body => Some(&mut self.body),
            Slot::MainHand => Some(&mut self.main_hand),
            Slot::OffHand => Some(&mut self.off_hand),
            Slot::Gloves => Some(&mut self.gloves),
            Slot::Belt => Some(&mut self.belt),
            Slot::Legs => Some(&mut self.legs),
            Slot::Accessory => Some(&mut self.accessory),
            Slot::Ring => None,
        }
    }

    pub fn get(&self, slot: Slot, ring: usize) -> Option<&EquipItem> {
        if slot.is_ring() {
            self.rings.get(ring).and_then(Option::as_ref)
        } else {
            self.field(slot).and_then(Option::as_ref)
        }
    }

    /// Сколько вещей вытеснится при надевании в слот (0 или 1).
    pub fn displaced_count(&self, slot: Slot) -> usize {
        if slot.is_ring() {
            if self.rings.iter().any(Option::is_none) { 0 } else { 1 }
        } else if self.field(slot).is_some_and(Option::is_some) {
            1
        } else {
            0
        }
    }

    /// Надевает вещь, возвращая вытесненные вещи (для кольца — не более одной).
    pub fn equip(&mut self, item: EquipItem) -> Vec<EquipItem> {
        if item.slot().is_ring() {
            for ring in &mut self.rings {
                if ring.is_none() {
                    *ring = Some(item);
                    return Vec::new();
                }
            }
            let displaced = self.rings[0].take();
            self.rings[0] = Some(item);
            return displaced.into_iter().collect();
        }

        let slot = item.slot();
        let target = self
            .field_mut(slot)
            .expect("непустой слот всегда имеет поле");
        let displaced = target.take();
        *target = Some(item);
        displaced.into_iter().collect()
    }

    pub fn unequip(&mut self, slot: Slot, ring: usize) -> Option<EquipItem> {
        if slot.is_ring() {
            self.rings.get_mut(ring).and_then(Option::take)
        } else {
            self.field_mut(slot).and_then(Option::take)
        }
    }

    /// Все надетые вещи (оба кольца включены).
    pub fn iter(&self) -> impl Iterator<Item = &EquipItem> {
        let mut items: Vec<&EquipItem> = Vec::new();
        for slot in Slot::ALL {
            if slot.is_ring() {
                for item in self.rings.iter().flatten() {
                    items.push(item);
                }
            } else if let Some(item) = self.field(slot).and_then(Option::as_ref) {
                items.push(item);
            }
        }
        items.into_iter()
    }

        /// Суммарные модификаторы характеристик от надетого снаряжения.
    pub fn bonuses(&self) -> [i8; 6] {
        let mut out = [0i8; 6];
        for item in self.iter() {
            for modifier in item.modifiers() {
                let index = modifier.ability.index();
                out[index] = out[index].saturating_add(modifier.amount);
            }
        }
        out
    }

    /// Суммарный вес надетого снаряжения.
    pub fn total_weight(&self) -> f32 {
        self.iter().map(|item| item.weight()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(name: &str) -> EquipItem {
        EquipItem::new(
            name,
            Slot::Ring,
            Rarity::Rare,
            false,
            vec![StatModifier::new(Ability::Strength, 2)],
            "",
            "",
            Vec::new(),
            0.0,
        )
        .expect("кольцо валидно")
    }

    #[test]
    fn rarity_bounds_follow_table() {
        assert_eq!(Rarity::Common.modifier_bounds(), (0, 1));
        assert_eq!(Rarity::Legendary.modifier_bounds(), (-3, 5));
    }

    #[test]
    fn common_item_cannot_exceed_one() {
        let item = EquipItem::new(
            "Клинок",
            Slot::MainHand,
            Rarity::Common,
            false,
            vec![StatModifier::new(Ability::Strength, 2)],
            "",
            "",
            Vec::new(),
            0.0,
        );
        assert!(matches!(
            item,
            Err(EquipmentError::ModifierOutOfBounds { .. })
        ));
    }

    #[test]
    fn unique_item_needs_bonus_and_flaw() {
        let no_flaw = EquipItem::new(
            "Печать",
            Slot::Accessory,
            Rarity::Unique,
            true,
            vec![StatModifier::new(Ability::Strength, 3)],
            "",
            "",
            Vec::new(),
            0.0,
        );
        assert_eq!(no_flaw, Err(EquipmentError::UniqueNeedsFlaw));

        let seal = EquipItem::new(
            "Печать кровавого барона",
            Slot::Accessory,
            Rarity::Unique,
            true,
            vec![
                StatModifier::new(Ability::Strength, 3),
                StatModifier::new(Ability::Charisma, -1),
            ],
            "",
            "",
            Vec::new(),
            0.0,
        );
        assert!(seal.is_ok());
    }

    #[test]
    fn rings_fill_two_slots_then_displace() {
        let mut equipment = Equipment::new();
        assert!(equipment.equip(ring("Первое")).is_empty());
        assert!(equipment.equip(ring("Второе")).is_empty());
        let displaced = equipment.equip(ring("Третье"));
        assert_eq!(displaced.len(), 1);
        assert_eq!(displaced[0].name(), "Первое");
        assert_eq!(equipment.get(Slot::Ring, 0).map(EquipItem::name), Some("Третье"));
        assert_eq!(equipment.get(Slot::Ring, 1).map(EquipItem::name), Some("Второе"));
    }

    #[test]
    fn bonuses_sum_over_equipped() {
        let mut equipment = Equipment::new();
        equipment.equip(ring("Первое"));
        equipment.equip(ring("Второе"));
        let bonuses = equipment.bonuses();
        assert_eq!(bonuses[Ability::Strength.index()], 4);
    }

    #[test]
    fn class_restriction_is_enforced() {
        let focus = EquipItem::new(
            "Магический фокус",
            Slot::OffHand,
            Rarity::Common,
            false,
            Vec::new(),
            "",
            "",
            vec![Class::Mage],
            0.0,
        )
        .expect("фокус валиден");
        assert!(focus.usable_by(Class::Mage));
        assert!(!focus.usable_by(Class::Warrior));
        assert!(matches!(
            focus.check_class(Class::Warrior),
            Err(EquipmentError::ClassRestricted { .. })
        ));
    }

    #[test]
    fn slot_is_guessed_from_name() {
        assert_eq!(slot_from_name("Прочные сапоги"), Some(Slot::Legs));
        assert_eq!(slot_from_name("Ржавый меч"), Some(Slot::MainHand));
        assert_eq!(slot_from_name("Деревянный щит"), Some(Slot::OffHand));
        assert_eq!(slot_from_name("Кольцо ловкача"), Some(Slot::Ring));
        assert_eq!(slot_from_name("Кусок хлеба"), None);
    }
}
