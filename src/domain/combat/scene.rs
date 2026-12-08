//! Сцена боя: дистанции-полосы, освещение, теснота и объекты.
//!
//! Сцену фиксирует движок при старте боя. ИИ не может добавить объект или
//! поменять освещение — это защита от «взявшихся из ниоткуда» предметов.

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Range {
    Вплотную,
    Близко,
    Далеко,
    ВнеДосягаемости,
}

impl Default for Range {
    fn default() -> Self {
        Self::Близко
    }
}

impl Range {
    pub fn label(self) -> &'static str {
        match self {
            Self::Вплотную => "вплотную",
            Self::Близко => "близко",
            Self::Далеко => "далеко",
            Self::ВнеДосягаемости => "вне досягаемости",
        }
    }

    /// В ближнем бою можно бить рукой, копьём или короткой силой.
    pub fn in_melee(self) -> bool {
        matches!(self, Self::Вплотную | Self::Близко)
    }

    pub fn closer(self) -> Self {
        match self {
            Self::Вплотную => Self::Вплотную,
            Self::Близко => Self::Вплотную,
            Self::Далеко => Self::Близко,
            Self::ВнеДосягаемости => Self::Далеко,
        }
    }

    pub fn farther(self) -> Self {
        match self {
            Self::Вплотную => Self::Близко,
            Self::Близко => Self::Далеко,
            Self::Далеко | Self::ВнеДосягаемости => {
                Self::ВнеДосягаемости
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Lighting {
    Светло,
    Сумрак,
    Темнота,
}

impl Lighting {
    pub fn label(self) -> &'static str {
        match self {
            Self::Светло => "светло",
            Self::Сумрак => "сумрак",
            Self::Темнота => "темнота",
        }
    }

    /// Штраф к проверкам в этом освещении.
    pub fn penalty(self) -> i8 {
        match self {
            Self::Светло => 0,
            Self::Сумрак => -2,
            Self::Темнота => -4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TerrainKind {
    Открыто,
    Тесно,
    Высоко,
}

impl TerrainKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Открыто => "открыто",
            Self::Тесно => "тесно",
            Self::Высоко => "высоко",
        }
    }

    pub fn modifier(self) -> i8 {
        match self {
            Self::Открыто => 0,
            Self::Тесно => -2,
            Self::Высоко => 2,
        }
    }
}

/// Объект сцены, который можно использовать: факел, бочка, алтарь.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SceneObject {
    pub id: String,
    pub name: String,
}

impl SceneObject {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SceneFacts {
    pub location: String,
    pub objects: Vec<SceneObject>,
    pub lighting: Lighting,
    pub terrain: TerrainKind,
}

impl SceneFacts {
    pub fn new(location: impl Into<String>) -> Self {
        Self {
            location: location.into(),
            objects: Vec::new(),
            lighting: Lighting::Светло,
            terrain: TerrainKind::Открыто,
        }
    }

    pub fn with_lighting(mut self, lighting: Lighting) -> Self {
        self.lighting = lighting;
        self
    }

    pub fn with_terrain(mut self, terrain: TerrainKind) -> Self {
        self.terrain = terrain;
        self
    }

    pub fn add_object(&mut self, object: SceneObject) {
        self.objects.push(object);
    }

    pub fn has_object(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.objects
            .iter()
            .any(|object| object.name.to_lowercase() == name || object.id.to_lowercase() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_moves_both_ways() {
        assert_eq!(Range::Далеко.closer(), Range::Близко);
        assert_eq!(Range::Близко.farther(), Range::Далеко);
        assert_eq!(Range::Вплотную.closer(), Range::Вплотную);
        assert_eq!(Range::ВнеДосягаемости.farther(), Range::ВнеДосягаемости);
    }

    #[test]
    fn melee_only_at_close_range() {
        assert!(Range::Вплотную.in_melee());
        assert!(Range::Близко.in_melee());
        assert!(!Range::Далеко.in_melee());
    }

    #[test]
    fn scene_finds_objects_by_name() {
        let mut scene = SceneFacts::new("Кузница");
        scene.add_object(SceneObject::new("torch", "Факел на стене"));
        assert!(scene.has_object("Факел на стене"));
        assert!(scene.has_object("torch"));
        assert!(!scene.has_object("Бочка"));
    }
}
