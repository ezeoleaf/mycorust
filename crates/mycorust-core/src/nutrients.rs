use serde::{Deserialize, Serialize};

use crate::grid::Grid;

// Multi-nutrient grid
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NutrientGrid {
    pub sugar: Grid<f32>,
    pub nitrogen: Grid<f32>,
}

impl NutrientGrid {
    pub fn new(grid_size: usize) -> Self {
        Self {
            sugar: Grid::new(grid_size, 0.0),
            nitrogen: Grid::new(grid_size, 0.0),
        }
    }

    pub fn size(&self) -> usize {
        self.sugar.size()
    }

    pub fn total_at(&self, x: usize, y: usize) -> f32 {
        self.sugar[(x, y)] + self.nitrogen[(x, y)] * 0.5 // Nitrogen is less energy-dense
    }

    pub fn add_sugar(&mut self, x: usize, y: usize, amount: f32) {
        let cell = &mut self.sugar[(x, y)];
        *cell = (*cell + amount).min(1.0);
    }

    pub fn add_nitrogen(&mut self, x: usize, y: usize, amount: f32) {
        let cell = &mut self.nitrogen[(x, y)];
        *cell = (*cell + amount).min(1.0);
    }

    pub fn clear(&mut self) {
        self.sugar.fill(0.0);
        self.nitrogen.fill(0.0);
    }

    /// Paint a circular nutrient patch. Amounts are added and clamped to 1.0.
    pub fn add_patch(&mut self, cx: usize, cy: usize, radius: f32, sugar: f32, nitrogen: f32) {
        let size = self.size() as isize;
        let r = radius.ceil() as isize;
        for dx in -r..=r {
            for dy in -r..=r {
                let dist = ((dx * dx + dy * dy) as f32).sqrt();
                if dist > radius {
                    continue;
                }
                let x = cx as isize + dx;
                let y = cy as isize + dy;
                if x < 0 || y < 0 || x >= size || y >= size {
                    continue;
                }
                let falloff = 1.0 - (dist / radius.max(0.001));
                self.add_sugar(x as usize, y as usize, sugar * falloff);
                self.add_nitrogen(x as usize, y as usize, nitrogen * falloff);
            }
        }
    }

    pub fn total_mass(&self) -> f32 {
        let sugar: f32 = self.sugar.iter().sum();
        let nitrogen: f32 = self.nitrogen.iter().sum();
        sugar + nitrogen
    }

    /// Count cells whose combined nutrient exceeds `threshold`.
    pub fn occupied_cells(&self, threshold: f32) -> usize {
        self.sugar
            .iter()
            .zip(self.nitrogen.iter())
            .filter(|(s, n)| *s + *n * 0.5 > threshold)
            .count()
    }
}

/// Sobel-like gradient of one scalar field at an interior cell.
#[inline]
fn sobel(field: &Grid<f32>, xi: usize, yi: usize) -> (f32, f32) {
    let left = field.column(xi - 1);
    let mid = field.column(xi);
    let right = field.column(xi + 1);
    let gx = (right[yi - 1] + 2.0 * right[yi] + right[yi + 1])
        - (left[yi - 1] + 2.0 * left[yi] + left[yi + 1]);
    let gy = (left[yi + 1] + 2.0 * mid[yi + 1] + right[yi + 1])
        - (left[yi - 1] + 2.0 * mid[yi - 1] + right[yi - 1]);
    (gx, gy)
}

pub fn nutrient_gradient(grid: &NutrientGrid, x: f32, y: f32, grid_size: usize) -> (f32, f32) {
    let xi = x as usize;
    let yi = y as usize;
    if xi < 1 || yi < 1 || xi >= grid_size - 1 || yi >= grid_size - 1 {
        return (0.0, 0.0);
    }
    // Combine both nutrient types with weights: sugar (primary), nitrogen (secondary, weaker)
    let (sx, sy) = sobel(&grid.sugar, xi, yi);
    let (nx, ny) = sobel(&grid.nitrogen, xi, yi);
    (sx + nx * 0.5, sy + ny * 0.5)
}

// Compute gradient of memory grid (for network intelligence)
pub fn memory_gradient(memory: &Grid<f32>, x: f32, y: f32, grid_size: usize) -> (f32, f32) {
    let xi = x as usize;
    let yi = y as usize;
    if xi < 1 || yi < 1 || xi >= grid_size - 1 || yi >= grid_size - 1 {
        return (0.0, 0.0);
    }
    let (gx, gy) = sobel(memory, xi, yi);
    (gx * 0.5, gy * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_points_toward_food() {
        let mut grid = NutrientGrid::new(16);
        grid.add_patch(12, 8, 6.0, 1.0, 0.0);
        let (gx, gy) = nutrient_gradient(&grid, 8.0, 8.0, 16);
        assert!(gx > 0.0, "expected +x pull, got {gx}");
        assert!(gy.abs() < 1e-4, "expected no y pull, got {gy}");

        let mut grid = NutrientGrid::new(16);
        grid.add_patch(8, 12, 6.0, 1.0, 0.0);
        let (gx, gy) = nutrient_gradient(&grid, 8.0, 8.0, 16);
        assert!(gy > 0.0, "expected +y pull, got {gy}");
        assert!(gx.abs() < 1e-4, "expected no x pull, got {gx}");
    }
}
