//! Dense square grid stored in one contiguous allocation.
//!
//! Cells are addressed as `grid[(x, y)]`. Storage is `x`-major (`x * size + y`),
//! so `column(x)` is a contiguous slice and whole-grid passes can run over
//! `as_slice()` / `as_mut_slice()` where the compiler can vectorize them.

use serde::{Deserialize, Serialize};
use std::ops::{Index, IndexMut};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grid<T> {
    size: usize,
    data: Vec<T>,
}

impl<T> Default for Grid<T> {
    /// An empty 0×0 grid.
    fn default() -> Self {
        Self {
            size: 0,
            data: Vec::new(),
        }
    }
}

impl<T: Clone> Grid<T> {
    pub fn new(size: usize, value: T) -> Self {
        Self {
            size,
            data: vec![value; size * size],
        }
    }

    pub fn fill(&mut self, value: T) {
        self.data.fill(value);
    }

    /// Copy into `Vec<Vec<T>>` (`[x][y]`), for callers that want nested rows (e.g. JSON).
    pub fn to_nested(&self) -> Vec<Vec<T>> {
        self.data
            .chunks(self.size.max(1))
            .map(|c| c.to_vec())
            .collect()
    }
}

impl<T> Grid<T> {
    /// Side length of the grid.
    #[inline]
    pub fn size(&self) -> usize {
        self.size
    }

    /// Flat index of cell `(x, y)`.
    #[inline]
    pub fn offset(&self, x: usize, y: usize) -> usize {
        debug_assert!(x < self.size && y < self.size);
        x * self.size + y
    }

    /// Whether the storage really holds `size × size` cells (deserialized grids may not).
    pub fn is_well_formed(&self) -> bool {
        self.size.checked_mul(self.size) == Some(self.data.len())
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> Option<&T> {
        if x < self.size && y < self.size {
            self.data.get(x * self.size + y)
        } else {
            None
        }
    }

    #[inline]
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// All cells with a fixed `x`.
    #[inline]
    pub fn column(&self, x: usize) -> &[T] {
        &self.data[x * self.size..(x + 1) * self.size]
    }

    #[inline]
    pub fn column_mut(&mut self, x: usize) -> &mut [T] {
        &mut self.data[x * self.size..(x + 1) * self.size]
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.data.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.data.iter_mut()
    }
}

impl<T> Index<(usize, usize)> for Grid<T> {
    type Output = T;

    #[inline]
    fn index(&self, (x, y): (usize, usize)) -> &T {
        &self.data[self.offset(x, y)]
    }
}

impl<T> IndexMut<(usize, usize)> for Grid<T> {
    #[inline]
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut T {
        let i = self.offset(x, y);
        &mut self.data[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexing_matches_nested_layout() {
        let mut g = Grid::new(4, 0u32);
        g[(1, 2)] = 7;
        g[(3, 0)] = 9;
        assert_eq!(g.column(1), &[0, 0, 7, 0]);
        assert_eq!(g.as_slice()[3 * 4], 9);
        let nested = g.to_nested();
        assert_eq!(nested[1][2], 7);
        assert_eq!(nested[3][0], 9);
        assert_eq!(g.get(4, 0), None);
        assert_eq!(g.get(0, 4), None);
    }
}
