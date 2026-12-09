//! The forest floor an ant colony forages over.

use std::f32::consts::TAU;

use mycorust_world::Grid;
use rand::Rng;

/// Width of a cell, in metres.
pub const CELL: f32 = 0.25;
/// Dampness of undergrowth nothing is known about.
const ORDINARY: f32 = 0.5;
/// Cells between the knots of the undergrowth's thickets and of its grain.
const COARSE: usize = 20;
const FINE: usize = 6;
/// How far from the middle of the nest an ant is at home, and how far from
/// the middle of a food source she can load up, in cells.
const NEST: f32 = 2.5;
const FOOD: f32 = 3.0;
/// Food sources of a forest, and how far from the nest they lie, as shares
/// of the way to the edge.
const SOURCES: usize = 4;
const AWAY: (f32, f32) = (0.35, 0.7);

/// A square of forest floor seen from above: the undergrowth on it, the nest
/// and the places the ants find food.
#[derive(Clone, Debug)]
pub struct Floor {
    /// How damp the undergrowth keeps the air near the ground, from 0 in an
    /// open, dry spot to 1 in a thicket.
    pub damp: Grid<f32>,
    /// The middle of the nest.
    pub nest: (f32, f32),
    /// Where there is food that does not run out: a tree the ants climb for
    /// honeydew, say.
    pub food: Vec<(f32, f32)>,
}

impl Floor {
    /// The same ordinary undergrowth everywhere, with the nest in the middle
    /// and nothing to eat.
    pub fn plain(size: usize) -> Self {
        let middle = size as f32 / 2.0;
        Self {
            damp: Grid::new(size, ORDINARY),
            nest: (middle, middle),
            food: Vec::new(),
        }
    }

    /// A patch of forest: thickets and open spots, the nest in the middle and
    /// a few trees with food around it.
    pub fn forest<R: Rng>(size: usize, rng: &mut R) -> Self {
        let mut floor = Self::plain(size);
        let thickets = Grid::noise(size, COARSE, rng);
        let grain = Grid::noise(size, FINE, rng);
        for x in 0..size {
            for y in 0..size {
                let at = (x, y);
                let thicket = (thickets[at] - 0.5) * 2.2 + 0.5;
                floor.damp[at] = (thicket + 0.3 * (grain[at] - 0.5)).clamp(0.0, 1.0);
            }
        }
        // The trees stand in a ring around the nest, each in its own part of it
        let half = size as f32 / 2.0;
        let turned: f32 = rng.gen();
        for tree in 0..SOURCES {
            let angle = TAU * (tree as f32 + turned + rng.gen_range(-0.25..0.25)) / SOURCES as f32;
            let away = half * rng.gen_range(AWAY.0..AWAY.1);
            floor.food.push((
                floor.nest.0 + away * angle.cos(),
                floor.nest.1 + away * angle.sin(),
            ));
        }
        floor
    }

    pub fn size(&self) -> usize {
        self.damp.size()
    }

    /// The cell the middle of the nest is in.
    pub fn nest_cell(&self) -> (usize, usize) {
        let last = self.size().saturating_sub(1) as f32;
        (
            self.nest.0.clamp(0.0, last) as usize,
            self.nest.1.clamp(0.0, last) as usize,
        )
    }

    /// Whether an ant on this cell is at home.
    pub fn at_nest(&self, x: usize, y: usize) -> bool {
        within(self.nest, x, y, NEST)
    }

    /// Whether an ant on this cell can load up.
    pub fn food_at(&self, x: usize, y: usize) -> bool {
        self.food.iter().any(|food| within(*food, x, y, FOOD))
    }
}

fn within(place: (f32, f32), x: usize, y: usize, reach: f32) -> bool {
    let (dx, dy) = (x as f32 + 0.5 - place.0, y as f32 + 0.5 - place.1);
    dx * dx + dy * dy < reach * reach
}
