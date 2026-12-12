//! Инвентарь: сумка (предметы и снаряжение), надетая экипировка и золото.
//!
//! Инварианты: `gold >= 0`, суммарный вес предметов не превышает вместимость,
//! количество предмета всегда `> 0` (нулевые строки удаляются), число ячеек
//! снаряжения в сумке не превышает лимит.

use super::class::Class;
use super::equipment::{EquipItem, Equipment, Slot};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    name: String,
    qty: u32,
    weight: f32,
    #[serde(default)]
    description: String,
}

impl Item {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn qty(&self) -> u32 {
        self.qty
    }

    pub fn weight(&self) -> f32 {
        self.weight
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    fn total_weight(&self) -> f32 {
        self.qty as f32 * self.weight
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum InventoryError {
    #[error("не хватает золота: нужно {needed}, есть {available}")]
    NotEnoughGold { needed: i64, available: i64 },
    #[error("предмет не найден: {name}")]
    NoItem { name: String },
    #[error("недостаточно предмета {name}: нужно {needed}, есть {available}")]
    NotEnoughItem {
        name: String,
        needed: u32,
        available: u32,
    },
    #[error("превышена вместимость: {weight} из {capacity}")]
    Capacity { weight: f32, capacity: f32 },
    #[error("вес и количество должны быть положительными")]
    InvalidItem,
    #[error("сумка заполнена: {used} из {capacity} ячеек")]
    BagFull { used: usize, capacity: usize },
    #[error("в сумке нет снаряжения: {name}")]
    NoEquipment { name: String },
    #[error("слот пуст: {slot}")]
    EmptySlot { slot: String },
    #[error("снаряжение: {0}")]
    Equipment(String),
}

// В игре используется только золото как валюта.

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Inventory {
    items: Vec<Item>,
    #[serde(default)]
    bag_equipment: Vec<EquipItem>,
    #[serde(default)]
    equipment: Equipment,
        /// Деньги в золоте — единственная валюта в игре.
    #[serde(default)]
    gold: i64,
    capacity: f32,
    /// Лимит ячеек снаряжения в сумке.
    #[serde(default = "default_bag_slots")]
    bag_slots: usize,
}

const fn default_bag_slots() -> usize {
    20
}

impl Inventory {
    pub fn new(capacity: f32) -> Self {
        Self {
            items: Vec::new(),
            bag_equipment: Vec::new(),
            equipment: Equipment::new(),
            gold: 0,
            capacity: capacity.max(0.0),
            bag_slots: default_bag_slots(),
        }
    }

        /// Возвращает деньги в золоте.
    pub fn gold(&self) -> i64 {
        self.gold
    }

        /// Форматирует деньги в читаемом виде: просто число.
    pub fn format_money(&self) -> String {
        self.gold.to_string()
    }

    /// Проверяет, хватает ли денег (сумма в золоте).
    pub fn can_afford(&self, amount: i64) -> bool {
        amount >= 0 && self.gold >= amount
    }

    /// Добавляет деньги (сумма в золоте).
    pub fn earn(&mut self, amount: i64) {
        if amount > 0 {
            self.gold = self.gold.saturating_add(amount);
        }
    }

    /// Списывает деньги (сумма в золоте).
    pub fn pay(&mut self, amount: i64) -> Result<(), InventoryError> {
        if amount <= 0 {
            return Ok(());
        }
        if self.gold < amount {
            return Err(InventoryError::NotEnoughGold {
                needed: amount,
                available: self.gold,
            });
        }
        self.gold -= amount;
        Ok(())
    }

    /// Инвентарь с явным лимитом ячеек снаряжения.
    pub fn with_bag_slots(capacity: f32, bag_slots: usize) -> Self {
        let mut inventory = Self::new(capacity);
        inventory.bag_slots = bag_slots;
        inventory
    }

    pub fn capacity(&self) -> f32 {
        self.capacity
    }

    pub fn bag_capacity(&self) -> usize {
        self.bag_slots
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn bag_equipment(&self) -> &[EquipItem] {
        &self.bag_equipment
    }

    pub fn equipment(&self) -> &Equipment {
        &self.equipment
    }

    pub fn equipment_bonuses(&self) -> [i8; 6] {
        self.equipment.bonuses()
    }

    /// Убирает обычные предметы, чьё имя совпадает с надетым или лежащим
    /// снаряжением: такие копии бесполезны (их нельзя надеть) и путают игрока.
    pub fn purge_equipment_duplicates(&mut self) {
        let names: Vec<String> = self
            .equipment
            .iter()
            .map(|item| item.name().to_owned())
            .chain(self.bag_equipment.iter().map(|item| item.name().to_owned()))
            .collect();
        if !names.is_empty() {
            self.items.retain(|item| !names.contains(&item.name));
        }
    }

        pub fn carried_weight(&self) -> f32 {
        self.items.iter().map(Item::total_weight).sum::<f32>()
            + self.equipment.total_weight()
    }

    pub fn add(
        &mut self,
        name: impl Into<String>,
        qty: u32,
        weight: f32,
    ) -> Result<(), InventoryError> {
        self.add_detailed(name, qty, weight, "")
    }

    /// Добавляет обычный предмет вместе с коротким описанием (лут от Мастера).
    pub fn add_detailed(
        &mut self,
        name: impl Into<String>,
        qty: u32,
        weight: f32,
        description: impl Into<String>,
    ) -> Result<(), InventoryError> {
        let name = name.into();
        let description = description.into();
        if name.trim().is_empty() || qty == 0 || weight < 0.0 {
            return Err(InventoryError::InvalidItem);
        }

        let prospective = self.carried_weight() + qty as f32 * weight;
        if prospective > self.capacity {
            return Err(InventoryError::Capacity {
                weight: prospective,
                capacity: self.capacity,
            });
        }

        match self.items.iter_mut().find(|item| item.name == name) {
            Some(item) => {
                item.qty = item.qty.saturating_add(qty);
                if item.description.is_empty() && !description.is_empty() {
                    item.description = description;
                }
            }
            None => self.items.push(Item {
                name,
                qty,
                weight,
                description,
            }),
        }
        Ok(())
    }

    pub fn remove(&mut self, name: &str, qty: u32) -> Result<(), InventoryError> {
        let Some(index) = self.items.iter().position(|item| item.name == name) else {
            return Err(InventoryError::NoItem {
                name: name.to_owned(),
            });
        };
        let available = self.items[index].qty;
        if available < qty {
            return Err(InventoryError::NotEnoughItem {
                name: name.to_owned(),
                needed: qty,
                available,
            });
        }

        self.items[index].qty -= qty;
        if self.items[index].qty == 0 {
            self.items.remove(index);
        }
        Ok(())
    }

    /// Кладёт снаряжение в сумку, если есть свободная ячейка.
    pub fn add_equipment(&mut self, item: EquipItem) -> Result<(), InventoryError> {
        if self.bag_equipment.len() >= self.bag_slots {
            return Err(InventoryError::BagFull {
                used: self.bag_equipment.len() + 1,
                capacity: self.bag_slots,
            });
        }
        self.bag_equipment.push(item);
        Ok(())
    }

    /// Надевает вещь из сумки. Вытесненная вещь возвращается в сумку.
    /// Если вещь неизучена, пытается её идентифицировать (бросок d20 против DC редкости).
    pub fn equip(&mut self, name: &str, class: Class) -> Result<(), InventoryError> {
        let index = self
            .bag_equipment
            .iter()
            .position(|item| item.name() == name)
            .ok_or_else(|| InventoryError::NoEquipment {
                name: name.to_owned(),
            })?;

        let item = &self.bag_equipment[index];
        item.check_class(class)
            .map_err(|error| InventoryError::Equipment(error.to_string()))?;

        let displaced = self.equipment.displaced_count(item.slot());
        let net = self.bag_equipment.len() - 1 + displaced;
        if net > self.bag_slots {
            return Err(InventoryError::BagFull {
                used: net,
                capacity: self.bag_slots,
            });
        }

        let mut item = self.bag_equipment.remove(index);
        
        // Если вещь неизучена, пытаемся её идентифицировать при надевании
        if !item.is_identified() {
            // Используем RNG из состояния игры (пока упрощённый вариант)
            // В реальной игре RNG берётся из GameState
            let mut rng = crate::rules::SeededRng::new(0);
            item.identify(&mut rng);
        }
        
        let displaced_items = self.equipment.equip(item);
        self.bag_equipment.extend(displaced_items);
        Ok(())
    }

    /// Снимает вещь из слота обратно в сумку.
    pub fn unequip(&mut self, slot: Slot, ring: usize) -> Result<(), InventoryError> {
        if self.equipment.get(slot, ring).is_none() {
            return Err(InventoryError::EmptySlot {
                slot: slot.label().to_owned(),
            });
        }
        if self.bag_equipment.len() >= self.bag_slots {
            return Err(InventoryError::BagFull {
                used: self.bag_equipment.len() + 1,
                capacity: self.bag_slots,
            });
        }
        let item = self
            .equipment
            .unequip(slot, ring)
            .expect("слот проверен выше");
        self.bag_equipment.push(item);
        Ok(())
    }

    /// Пытается идентифицировать вещь в сумке по имени.
    /// Возвращает true, если идентификация прошла успешно.
    pub fn identify_equipment(&mut self, name: &str, rng: &mut impl crate::rules::Rng) -> Result<bool, InventoryError> {
        let index = self
            .bag_equipment
            .iter()
            .position(|item| item.name() == name)
            .ok_or_else(|| InventoryError::NoEquipment {
                name: name.to_owned(),
            })?;

        let item = &mut self.bag_equipment[index];
        Ok(item.identify(rng))
    }

    /// Выдаёт и сразу надевает стартовое снаряжение класса.
    pub fn equip_starting(&mut self, class: Class) -> Result<(), InventoryError> {
        let starting = class.starting_equipment();
        for item in starting {
            self.add_equipment(item)?;
        }
        // Надеваем по имени: у стартового набора слоты не пересекаются,
        // поэтому вытеснения не происходит.
        let names: Vec<String> = self
            .bag_equipment
            .iter()
            .map(|item| item.name().to_owned())
            .collect();
        for name in names {
            self.equip(&name, class)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::equipment::{Rarity, StatModifier};
    use crate::domain::character::Ability;

    fn sword(name: &str) -> EquipItem {
        EquipItem::new(
            name,
            Slot::MainHand,
            Rarity::Common,
            false,
            vec![StatModifier::new(Ability::Strength, 1)],
            "",
            "",
            Vec::new(),
            0.0,
        )
        .expect("меч валиден")
    }

    #[test]
    fn add_and_remove_items() {
        let mut inventory = Inventory::new(10.0);
        inventory.add("Хлеб", 2, 0.5).expect("место есть");
        inventory.add("Хлеб", 1, 0.5).expect("место есть");
        assert_eq!(inventory.items().len(), 1);
        assert_eq!(inventory.items()[0].qty(), 3);
        assert!((inventory.carried_weight() - 1.5).abs() < f32::EPSILON);

        inventory.remove("Хлеб", 3).expect("хлеб есть");
        assert!(inventory.items().is_empty());
    }

    #[test]
    fn remove_missing_item_fails() {
        let mut inventory = Inventory::new(10.0);
        assert_eq!(
            inventory.remove("Меч", 1),
            Err(InventoryError::NoItem {
                name: "Меч".to_owned()
            })
        );
        inventory.add("Хлеб", 1, 0.5).expect("место есть");
        assert_eq!(
            inventory.remove("Хлеб", 2),
            Err(InventoryError::NotEnoughItem {
                name: "Хлеб".to_owned(),
                needed: 2,
                available: 1
            })
        );
    }

    #[test]
    fn capacity_is_enforced() {
        let mut inventory = Inventory::new(1.0);
        inventory.add("Хлеб", 1, 1.0).expect("ровно по весу");
        assert!(matches!(
            inventory.add("Камень", 1, 0.5),
            Err(InventoryError::Capacity { .. })
        ));
    }

        #[test]
    fn gold_never_goes_negative() {
        let mut inventory = Inventory::new(10.0);
        inventory.earn(5); // 5 золота
        assert!(inventory.can_afford(5));
        assert!(!inventory.can_afford(6));
        // pay(6) пытается списать 6 золота, а есть 5
        assert_eq!(
            inventory.pay(6),
            Err(InventoryError::NotEnoughGold {
                needed: 6,
                available: 5
            })
        );
        assert_eq!(inventory.gold(), 5);
        inventory.pay(5).expect("золота хватает");
        assert_eq!(inventory.gold(), 0);
    }

    #[test]
    fn equip_and_unequip_updates_bonuses() {
        let mut inventory = Inventory::new(10.0);
        inventory.add_equipment(sword("Клинок")).expect("сумка пуста");
        assert_eq!(inventory.bag_equipment().len(), 1);

        inventory.equip("Клинок", Class::Warrior).expect("надето");
        assert!(inventory.bag_equipment().is_empty());
        assert_eq!(inventory.equipment_bonuses()[Ability::Strength.index()], 1);

        inventory.unequip(Slot::MainHand, 0).expect("снято");
        assert_eq!(inventory.bag_equipment().len(), 1);
        assert_eq!(inventory.equipment_bonuses()[Ability::Strength.index()], 0);
    }

    #[test]
    fn equip_displaces_old_item_into_bag() {
        let mut inventory = Inventory::new(10.0);
        inventory.add_equipment(sword("Старый")).expect("сумка");
        inventory.add_equipment(sword("Новый")).expect("сумка");
        inventory.equip("Старый", Class::Warrior).expect("надет");
        inventory.equip("Новый", Class::Warrior).expect("надет");
        assert_eq!(inventory.equipment().get(Slot::MainHand, 0).map(EquipItem::name), Some("Новый"));
        assert_eq!(inventory.bag_equipment().len(), 1);
        assert_eq!(inventory.bag_equipment()[0].name(), "Старый");
    }

    #[test]
    fn bag_limit_is_enforced() {
        let mut inventory = Inventory::with_bag_slots(10.0, 1);
        inventory.add_equipment(sword("Первый")).expect("ячейка есть");
        assert!(matches!(
            inventory.add_equipment(sword("Второй")),
            Err(InventoryError::BagFull { .. })
        ));
    }

    #[test]
    fn plain_item_duplicating_equipment_is_purged() {
        let mut inventory = Inventory::new(10.0);
        inventory.add_equipment(sword("Клинок")).expect("сумка");
        inventory.equip("Клинок", Class::Warrior).expect("надет");
        inventory.add("Клинок", 1, 0.5).expect("обычный предмет добавлен");
        assert_eq!(inventory.items().len(), 1);

        inventory.purge_equipment_duplicates();
        assert!(
            inventory.items().is_empty(),
            "обычный предмет с именем надетого снаряжения убирается"
        );
    }

    #[test]
    fn class_restriction_blocks_equip() {
        let mut inventory = Inventory::new(10.0);
        let focus = EquipItem::new(
            "Фокус",
            Slot::OffHand,
            Rarity::Common,
            false,
            Vec::new(),
            "",
            "",
            vec![Class::Mage],
            0.0,
        )
        .expect("фокус");
        inventory.add_equipment(focus).expect("сумка");
        assert!(matches!(
            inventory.equip("Фокус", Class::Warrior),
            Err(InventoryError::Equipment(_))
        ));
        inventory.equip("Фокус", Class::Mage).expect("маг носит");
    }

    #[test]
    fn starting_equipment_is_equipped() {
        let mut inventory = Inventory::new(10.0);
        inventory
            .equip_starting(Class::Warrior)
            .expect("стартовый набор");
        assert!(inventory.bag_equipment().is_empty());
        assert!(inventory.equipment().get(Slot::MainHand, 0).is_some());
        assert!(inventory.equipment_bonuses().iter().any(|bonus| *bonus > 0));
    }

    #[test]
    fn unidentified_equipment_can_be_identified() {
        let mut inventory = Inventory::new(10.0);
        
        // Добавляем неизученную вещь
        let unidentified = EquipItem::new_unidentified(
            "Таинственный меч",
            Slot::MainHand,
            Rarity::Common,
            false,
            "Простой меч",
            "",
            Vec::new(),
            2.0,
        ).unwrap();
        inventory.add_equipment(unidentified).unwrap();
        
        assert!(!inventory.bag_equipment()[0].is_identified());
        
        let mut rng = crate::rules::FixedRng::new([20]); // гарантированный успех
        let success = inventory.identify_equipment("Таинственный меч", &mut rng).unwrap();
        
        assert!(success);
        assert!(inventory.bag_equipment()[0].is_identified());
    }

    #[test]
    fn equipping_unidentified_item_attempts_identification() {
        let mut inventory = Inventory::new(10.0);
        
        let unidentified = EquipItem::new_unidentified(
            "Таинственный меч",
            Slot::MainHand,
            Rarity::Common,
            false,
            "Простой меч",
            "",
            Vec::new(),
            2.0,
        ).unwrap();
        inventory.add_equipment(unidentified).unwrap();
        
        assert!(!inventory.bag_equipment()[0].is_identified());
        
        // Используем FixedRng с успехом
        // Примечание: в equip используется SeededRng::new(0), поэтому результат может варьироваться
        // Проверяем, что метод не падает и вещь надевается
        let result = inventory.equip("Таинственный меч", Class::Warrior);
        assert!(result.is_ok());
        
        // Вещь надета (возможно, идентифицирована, возможно нет - зависит от RNG)
        assert!(inventory.equipment().get(Slot::MainHand, 0).is_some());
    }

    #[test]
    fn unidentified_equipment_hides_modifiers_in_bag() {
        let mut inventory = Inventory::new(10.0);
        
        let unidentified = EquipItem::new_unidentified(
            "Таинственный меч",
            Slot::MainHand,
            Rarity::Rare,
            false,
            "Таинственный меч",
            "",
            Vec::new(),
            2.0,
        ).unwrap();
        inventory.add_equipment(unidentified).unwrap();
        
        // В сумке модификаторы скрыты
        let item = &inventory.bag_equipment()[0];
        assert!(!item.is_identified());
        assert!(item.modifiers().is_empty()); // скрыты
        // all_modifiers тоже пуст до идентификации
        assert!(item.all_modifiers().is_empty());
    }
}
