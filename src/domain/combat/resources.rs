//! Доступные в бою ресурсы: предметы, силы и объекты сцены.
//!
//! Снимок ресурсов делается при старте боя из инвентаря и листа персонажа.
//! Если чего-то нет в снимке — действие отклоняется, а не «дорисовывается».

use crate::domain::inventory::Inventory;
use crate::rules::Dice;

use super::tags::DamageKind;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ResourceItem {
    pub name: String,
    pub qty: u32,
    pub damage: Option<Dice>,
    pub damage_kind: Option<DamageKind>,
}

impl ResourceItem {
    pub fn new(name: impl Into<String>, qty: u32) -> Self {
        Self {
            name: name.into(),
            qty,
            damage: None,
            damage_kind: None,
        }
    }

    pub fn with_damage(mut self, damage: Dice, kind: Option<DamageKind>) -> Self {
        self.damage = Some(damage);
        self.damage_kind = kind;
        self
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ResourcePower {
    pub name: String,
    pub damage: Option<Dice>,
    pub damage_kind: Option<DamageKind>,
    /// Стоимость в мане для использования.
    #[serde(default)]
    pub mana_cost: u16,
}

impl ResourcePower {
    pub fn new(
        name: impl Into<String>,
        damage: Option<Dice>,
        damage_kind: Option<DamageKind>,
    ) -> Self {
        Self {
            name: name.into(),
            damage,
            damage_kind,
            mana_cost: 0,
        }
    }

    pub fn with_mana_cost(mut self, mana_cost: u16) -> Self {
        self.mana_cost = mana_cost;
        self
    }

    pub fn mana_cost(&self) -> u16 {
        self.mana_cost
    }
}

/// Всё, на что боец может законно сослаться в этом бою.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AvailableResources {
    pub items: Vec<ResourceItem>,
    pub powers: Vec<ResourcePower>,
}

impl AvailableResources {
    pub fn new() -> Self {
        Self::default()
    }

    /// Снимок инвентаря: каждый предмет становится доступным ресурсом.
    /// Включает: предметы в сумке, экипировку в сумке и надетую экипировку.
    pub fn from_inventory(inventory: &Inventory) -> Self {
        let mut items = Vec::new();

        // Обычные предметы в сумке
        for item in inventory.items() {
            items.push(ResourceItem::new(item.name(), item.qty()));
        }

        // Экипировка в сумке (не надетная, но доступная для надевания)
        for equip in inventory.bag_equipment() {
            items.push(ResourceItem::new(equip.name(), 1));
        }

        // Надетная экипировка
        for equip in inventory.equipment().iter() {
            items.push(ResourceItem::new(equip.name(), 1));
        }

        Self {
            items,
            powers: Vec::new(),
        }
    }

    pub fn with_power(mut self, power: ResourcePower) -> Self {
        self.powers.push(power);
        self
    }

    pub fn find_item(&self, name: &str) -> Option<&ResourceItem> {
        self.items.iter().find(|item| same_name(&item.name, name))
    }

    pub fn find_power(&self, name: &str) -> Option<&ResourcePower> {
        self.powers
            .iter()
            .find(|power| same_name(&power.name, name))
    }

    /// Списывает один предмет; возвращает `false`, если его не было.
    pub fn spend_item(&mut self, name: &str) -> bool {
        let Some(item) = self
            .items
            .iter_mut()
            .find(|item| same_name(&item.name, name))
        else {
            return false;
        };
        if item.qty == 0 {
            return false;
        }
        item.qty -= 1;
        true
    }

    /// Имена ресурсов для промпта ИИ: он не должен ссылаться на другое.
    pub fn names(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|item| format!("{} ×{}", item.name, item.qty))
            .chain(self.powers.iter().map(|power| power.name.clone()))
            .collect()
    }
}

fn same_name(left: &str, right: &str) -> bool {
    left.to_lowercase() == right.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_snapshot_copies_items() {
        let mut inventory = Inventory::new(30.0);
        inventory.add("Ржавый топор", 1, 3.0).expect("предмет");
        inventory.add("Факел", 2, 0.5).expect("предмет");

        let resources = AvailableResources::from_inventory(&inventory);
        assert!(resources.find_item("Ржавый топор").is_some());
        assert_eq!(resources.find_item("Факел").expect("факел").qty, 2);
    }

    #[test]
    fn spending_decrements_and_then_fails() {
        let mut resources = AvailableResources::new();
        resources.items.push(ResourceItem::new("Зелье", 1));
        assert!(resources.spend_item("зелье"));
        assert!(!resources.spend_item("Зелье"));
    }

    #[test]
    fn unknown_resource_is_absent() {
        let resources = AvailableResources::new();
        assert!(resources.find_item("Меч героя").is_none());
        assert!(resources.find_power("Огненный шар").is_none());
    }
}
