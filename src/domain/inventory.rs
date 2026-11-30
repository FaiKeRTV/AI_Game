//! Инвентарь: предметы, вес и золото.
//!
//! Инварианты: `gold >= 0`, суммарный вес не превышает вместимость,
//! количество предмета всегда `> 0` (нулевые строки удаляются).

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    name: String,
    qty: u32,
    weight: f32,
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
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Inventory {
    items: Vec<Item>,
    gold: i64,
    capacity: f32,
}

impl Inventory {
    pub fn new(capacity: f32) -> Self {
        Self {
            items: Vec::new(),
            gold: 0,
            capacity: capacity.max(0.0),
        }
    }

    pub fn gold(&self) -> i64 {
        self.gold
    }

    pub fn capacity(&self) -> f32 {
        self.capacity
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn carried_weight(&self) -> f32 {
        self.items.iter().map(Item::total_weight).sum()
    }

    pub fn can_afford(&self, amount: i64) -> bool {
        amount >= 0 && self.gold >= amount
    }

    pub fn earn(&mut self, amount: i64) {
        if amount > 0 {
            self.gold = self.gold.saturating_add(amount);
        }
    }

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

    pub fn add(
        &mut self,
        name: impl Into<String>,
        qty: u32,
        weight: f32,
    ) -> Result<(), InventoryError> {
        let name = name.into();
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
            Some(item) => item.qty = item.qty.saturating_add(qty),
            None => self.items.push(Item { name, qty, weight }),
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
        inventory.earn(5);
        assert!(inventory.can_afford(5));
        assert!(!inventory.can_afford(6));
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
}
