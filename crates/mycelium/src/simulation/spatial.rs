//! Uniform spatial hash over living hyphae, stored as one counting-sorted list.

use crate::hypha::Hypha;

/// Bucket edge length in grid units. Must be at least as large as the biggest
/// neighbour query (anastomosis, avoidance) so a 3×3 block of buckets covers it.
pub const SPATIAL_CELL: f32 = 4.0;

#[derive(Clone, Debug, Default)]
pub struct SpatialHash {
    n: usize,
    starts: Vec<u32>,
    cursor: Vec<u32>,
    items: Vec<u32>,
}

impl SpatialHash {
    pub fn new(grid_size: usize) -> Self {
        let n = ((grid_size as f32) / SPATIAL_CELL).ceil() as usize;
        Self {
            n,
            starts: vec![0; n * n + 1],
            cursor: vec![0; n * n],
            items: Vec::new(),
        }
    }

    /// Buckets per side.
    #[inline]
    pub fn side(&self) -> isize {
        self.n as isize
    }

    /// Bucket coordinate of a position along one axis (may be out of range).
    #[inline]
    pub fn coord(v: f32) -> isize {
        (v / SPATIAL_CELL).floor() as isize
    }

    #[inline]
    fn bucket_of(&self, h: &Hypha) -> Option<usize> {
        let bx = Self::coord(h.x);
        let by = Self::coord(h.y);
        if bx >= 0 && by >= 0 && bx < self.side() && by < self.side() {
            Some(bx as usize * self.n + by as usize)
        } else {
            None
        }
    }

    /// Re-index all living hyphae. Indices within a bucket are ascending.
    pub fn rebuild(&mut self, hyphae: &[Hypha]) {
        self.starts.fill(0);
        let mut total = 0u32;
        for h in hyphae.iter().filter(|h| h.alive) {
            if let Some(b) = self.bucket_of(h) {
                self.starts[b + 1] += 1;
                total += 1;
            }
        }
        for b in 0..self.n * self.n {
            self.starts[b + 1] += self.starts[b];
        }
        self.cursor.copy_from_slice(&self.starts[..self.n * self.n]);
        self.items.clear();
        self.items.resize(total as usize, 0);
        for (i, h) in hyphae.iter().enumerate() {
            if !h.alive {
                continue;
            }
            if let Some(b) = self.bucket_of(h) {
                self.items[self.cursor[b] as usize] = i as u32;
                self.cursor[b] += 1;
            }
        }
    }

    /// Hypha indices in bucket `(bx, by)`; empty when out of range.
    #[inline]
    pub fn bucket(&self, bx: isize, by: isize) -> &[u32] {
        if bx < 0 || by < 0 || bx >= self.side() || by >= self.side() {
            return &[];
        }
        let b = bx as usize * self.n + by as usize;
        &self.items[self.starts[b] as usize..self.starts[b + 1] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_hold_living_hyphae_in_index_order() {
        let mut hyphae = vec![
            Hypha::new(1.0, 1.0, 0.0, 0),
            Hypha::new(9.0, 1.0, 0.0, 0),
            Hypha::new(2.0, 3.0, 0.0, 0),
            Hypha::new(3.9, 0.1, 0.0, 0),
            Hypha::new(-1.0, 5.0, 0.0, 0),
        ];
        hyphae[3].alive = false;
        let mut grid = SpatialHash::new(16);
        grid.rebuild(&hyphae);
        assert_eq!(grid.bucket(0, 0), &[0, 2]);
        assert_eq!(grid.bucket(2, 0), &[1]);
        assert!(grid.bucket(0, 1).is_empty());
        assert!(grid.bucket(-1, 0).is_empty());
        assert!(grid.bucket(4, 0).is_empty());
    }
}
