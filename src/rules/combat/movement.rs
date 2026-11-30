//! Движение по сетке: достижимость с учётом сложной местности и линия видимости.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::domain::combat::grid::{Grid, Pos};

/// Клетки, достижимые за бюджет движения: `(позиция, потраченные клетки)`.
pub fn reachable(grid: &Grid, from: Pos, budget: u16) -> Vec<(Pos, u16)> {
    if !grid.is_passable(from) {
        return Vec::new();
    }

    let width = usize::from(grid.width());
    let total = width * usize::from(grid.height());
    let index = |pos: Pos| usize::from(pos.y) * width + usize::from(pos.x);

    let mut distance = vec![u16::MAX; total];
    distance[index(from)] = 0;
    let mut queue = BinaryHeap::new();
    queue.push(Reverse((0u16, from.x, from.y)));

    while let Some(Reverse((cost, x, y))) = queue.pop() {
        let pos = Pos::new(x, y);
        if cost > distance[index(pos)] {
            continue;
        }
        for next in grid.neighbours(pos) {
            if !grid.is_passable(next) {
                continue;
            }
            let step = grid.terrain(next).map_or(1, |terrain| terrain.move_cost());
            let candidate = cost.saturating_add(step);
            if candidate <= budget && candidate < distance[index(next)] {
                distance[index(next)] = candidate;
                queue.push(Reverse((candidate, next.x, next.y)));
            }
        }
    }

    let mut result = Vec::new();
    for y in 0..grid.height() {
        for x in 0..grid.width() {
            let pos = Pos::new(x, y);
            let cost = distance[index(pos)];
            if cost != u16::MAX {
                result.push((pos, cost));
            }
        }
    }
    result
}

/// Линия видимости по Брезенхэму: стена между клетками блокирует.
pub fn line_of_sight(grid: &Grid, from: Pos, to: Pos) -> bool {
    let mut x0 = i32::from(from.x);
    let mut y0 = i32::from(from.y);
    let x1 = i32::from(to.x);
    let y1 = i32::from(to.y);

    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let step_x = if x0 < x1 { 1 } else { -1 };
    let step_y = if y0 < y1 { 1 } else { -1 };
    let mut error = dx + dy;

    loop {
        let is_endpoint =
            (x0 == i32::from(from.x) && y0 == i32::from(from.y)) || (x0 == x1 && y0 == y1);
        if !is_endpoint {
            let pos = Pos::new(x0 as u16, y0 as u16);
            if !grid.is_passable(pos) {
                return false;
            }
        }
        if x0 == x1 && y0 == y1 {
            return true;
        }
        let doubled = 2 * error;
        if doubled >= dy {
            error += dy;
            x0 += step_x;
        }
        if doubled <= dx {
            error += dx;
            y0 += step_y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::grid::Terrain;

    #[test]
    fn difficult_terrain_costs_double() {
        let mut grid = Grid::new(4, 1).expect("коридор");
        grid.set(Pos::new(1, 0), Terrain::Сложная).expect("болото");
        let cells = reachable(&grid, Pos::new(0, 0), 3);
        let swamp = cells
            .iter()
            .find(|(pos, _)| *pos == Pos::new(1, 0))
            .map(|(_, cost)| *cost);
        let far = cells
            .iter()
            .find(|(pos, _)| *pos == Pos::new(2, 0))
            .map(|(_, cost)| *cost);
        assert_eq!(swamp, Some(2));
        assert_eq!(far, Some(3));
    }

    #[test]
    fn walls_are_never_reachable() {
        let mut grid = Grid::new(3, 1).expect("коридор");
        grid.set(Pos::new(1, 0), Terrain::Стена).expect("стена");
        let cells = reachable(&grid, Pos::new(0, 0), 10);
        assert_eq!(cells.len(), 1);
        assert_eq!(cells[0].0, Pos::new(0, 0));
    }

    #[test]
    fn wall_blocks_line_of_sight() {
        let mut grid = Grid::new(3, 1).expect("коридор");
        grid.set(Pos::new(1, 0), Terrain::Стена).expect("стена");
        assert!(!line_of_sight(&grid, Pos::new(0, 0), Pos::new(2, 0)));
        assert!(line_of_sight(&grid, Pos::new(0, 0), Pos::new(0, 0)));
    }

    #[test]
    fn open_field_has_visibility() {
        let grid = Grid::new(5, 5).expect("поле");
        assert!(line_of_sight(&grid, Pos::new(0, 0), Pos::new(4, 4)));
    }
}
