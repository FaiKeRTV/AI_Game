//! Сетка боя: клетка = 5 футов, стены, сложная местность и укрытия.

pub const MAX_WIDTH: u16 = 16;
pub const MAX_HEIGHT: u16 = 12;
pub const CELL_FEET: u32 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Terrain {
    #[default]
    Пол,
    Стена,
    Сложная,
    Укрытие,
}

impl Terrain {
    pub fn is_passable(self) -> bool {
        !matches!(self, Terrain::Стена)
    }

    /// Стоимость входа в клетку.
    pub fn move_cost(self) -> u16 {
        match self {
            Terrain::Сложная => 2,
            _ => 1,
        }
    }

    pub fn cover_bonus(self) -> i16 {
        match self {
            Terrain::Укрытие => 2,
            _ => 0,
        }
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Pos {
    pub x: u16,
    pub y: u16,
}

impl Pos {
    pub fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }

    /// Расстояние по Чебышёву: по диагонали шаг стоит одну клетку.
    pub fn distance(self, other: Pos) -> u16 {
        self.x.abs_diff(other.x).max(self.y.abs_diff(other.y))
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GridError {
    #[error("размер карты {width}x{height} вне диапазона 1..=16 на 1..=12")]
    BadSize { width: u16, height: u16 },
    #[error("координата ({x}, {y}) вне карты")]
    OutOfBounds { x: u16, y: u16 },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Grid {
    width: u16,
    height: u16,
    cells: Vec<Terrain>,
}

impl Grid {
    pub fn new(width: u16, height: u16) -> Result<Self, GridError> {
        if !(1..=MAX_WIDTH).contains(&width) || !(1..=MAX_HEIGHT).contains(&height) {
            return Err(GridError::BadSize { width, height });
        }
        Ok(Self {
            width,
            height,
            cells: vec![Terrain::Пол; usize::from(width) * usize::from(height)],
        })
    }

    /// Арена по умолчанию: пол, по краям стены, пара укрытий и сложная местность.
    pub fn arena(width: u16, height: u16) -> Result<Self, GridError> {
        let mut grid = Self::new(width, height)?;
        for x in 0..width {
            grid.set(Pos::new(x, 0), Terrain::Стена)?;
            grid.set(Pos::new(x, height - 1), Terrain::Стена)?;
        }
        for y in 0..height {
            grid.set(Pos::new(0, y), Terrain::Стена)?;
            grid.set(Pos::new(width - 1, y), Terrain::Стена)?;
        }
        if width > 4 && height > 4 {
            grid.set(Pos::new(2, 2), Terrain::Укрытие)?;
            grid.set(Pos::new(width - 3, 2), Terrain::Укрытие)?;
            grid.set(Pos::new(width / 2, height / 2), Terrain::Сложная)?;
        }
        Ok(grid)
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn contains(&self, pos: Pos) -> bool {
        pos.x < self.width && pos.y < self.height
    }

    pub fn terrain(&self, pos: Pos) -> Option<Terrain> {
        self.cells.get(self.index(pos)?).copied()
    }

    pub fn set(&mut self, pos: Pos, terrain: Terrain) -> Result<(), GridError> {
        let index = self
            .index(pos)
            .ok_or(GridError::OutOfBounds { x: pos.x, y: pos.y })?;
        self.cells[index] = terrain;
        Ok(())
    }

    pub fn is_passable(&self, pos: Pos) -> bool {
        self.terrain(pos).is_some_and(Terrain::is_passable)
    }

    pub fn cover_bonus(&self, pos: Pos) -> i16 {
        self.terrain(pos).map_or(0, Terrain::cover_bonus)
    }

    /// Все проходимые клетки достижимы от любой другой проходимой.
    pub fn is_connected(&self) -> bool {
        let passable: Vec<Pos> = self.passable_cells();
        let Some(&start) = passable.first() else {
            return false;
        };
        let reachable: Vec<Pos> = crate::rules::combat::movement::reachable(self, start, u16::MAX)
            .into_iter()
            .map(|(pos, _)| pos)
            .collect();
        reachable.len() == passable.len()
    }

    pub fn passable_cells(&self) -> Vec<Pos> {
        let mut cells = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let pos = Pos::new(x, y);
                if self.is_passable(pos) {
                    cells.push(pos);
                }
            }
        }
        cells
    }

    fn index(&self, pos: Pos) -> Option<usize> {
        if !self.contains(pos) {
            return None;
        }
        Some(usize::from(pos.y) * usize::from(self.width) + usize::from(pos.x))
    }

    pub(crate) fn neighbours(&self, pos: Pos) -> impl Iterator<Item = Pos> + '_ {
        let mut result = Vec::with_capacity(8);
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let x = i32::from(pos.x) + dx;
                let y = i32::from(pos.y) + dy;
                if x < 0 || y < 0 || x >= i32::from(self.width) || y >= i32::from(self.height) {
                    continue;
                }
                result.push(Pos::new(x as u16, y as u16));
            }
        }
        result.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_limits_are_enforced() {
        assert!(Grid::new(0, 5).is_err());
        assert!(Grid::new(17, 5).is_err());
        assert!(Grid::new(5, 13).is_err());
        assert!(Grid::new(16, 12).is_ok());
    }

    #[test]
    fn out_of_bounds_is_rejected() {
        let mut grid = Grid::new(4, 4).expect("карта");
        assert_eq!(
            grid.set(Pos::new(4, 0), Terrain::Стена),
            Err(GridError::OutOfBounds { x: 4, y: 0 })
        );
        assert!(grid.terrain(Pos::new(9, 9)).is_none());
    }

    #[test]
    fn arena_is_connected_and_walled() {
        let grid = Grid::arena(10, 8).expect("арена");
        assert!(grid.is_connected());
        assert!(!grid.is_passable(Pos::new(0, 0)));
        assert!(grid.is_passable(Pos::new(1, 1)));
        assert_eq!(grid.cover_bonus(Pos::new(2, 2)), 2);
        assert_eq!(grid.terrain(Pos::new(5, 4)), Some(Terrain::Сложная));
    }

    #[test]
    fn wall_cuts_connectivity() {
        let mut grid = Grid::new(3, 3).expect("карта");
        grid.set(Pos::new(1, 0), Terrain::Стена).expect("стена");
        grid.set(Pos::new(1, 1), Terrain::Стена).expect("стена");
        grid.set(Pos::new(1, 2), Terrain::Стена).expect("стена");
        assert!(!grid.is_connected());
    }

    #[test]
    fn distance_is_chebyshev() {
        assert_eq!(Pos::new(0, 0).distance(Pos::new(3, 1)), 3);
        assert_eq!(Pos::new(2, 2).distance(Pos::new(2, 2)), 0);
    }
}
