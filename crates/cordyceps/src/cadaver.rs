//! A dead ant on a leaf, and what becomes of it.

use crate::strain::Strain;

/// How far a dead ant has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The stalk is growing out of the head.
    Growing,
    /// The stalk is ripe, and sheds spores on damp nights.
    Fruiting,
    /// It has shed all it had.
    Spent,
    /// Another fungus has grown over it, and it sheds nothing.
    Taken,
    /// It dried out before the stalk was grown.
    Dried,
    /// It fell, was eaten or washed away.
    Lost,
}

impl Stage {
    /// Whether the fungus in the ant is still alive.
    pub fn alive(self) -> bool {
        matches!(self, Stage::Growing | Stage::Fruiting)
    }
}

/// An ant the fungus has killed, where she died.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cadaver {
    pub x: usize,
    pub y: usize,
    /// How high above the ground she hangs, in metres.
    pub height: f32,
    pub strain: Strain,
    /// The day she died on.
    pub died: u32,
    pub stage: Stage,
    /// The day she got to this stage.
    pub since: u32,
    /// Days of good growing weather the stalk has had.
    pub(crate) grown: f32,
    /// Days in a row the stalk could not grow.
    pub(crate) parched: u32,
}

impl Cadaver {
    pub(crate) fn new(x: usize, y: usize, height: f32, strain: Strain, day: u32) -> Self {
        Self {
            x,
            y,
            height,
            strain,
            died: day,
            stage: Stage::Growing,
            since: day,
            grown: 0.0,
            parched: 0,
        }
    }

    /// Where in her cell she is drawn, in cells, so that two on one cell can
    /// be told apart. It comes from where and when she died, which stay.
    pub fn spot(&self) -> (f32, f32) {
        let mixed = (self.x as u32).wrapping_mul(73_856_093)
            ^ (self.y as u32).wrapping_mul(19_349_663)
            ^ self.died.wrapping_mul(83_492_791);
        let mixed = mixed.wrapping_mul(2_654_435_761);
        let part = |bits: u32| 0.15 + 0.7 * (bits & 0xff) as f32 / 255.0;
        (
            self.x as f32 + part(mixed >> 24),
            self.y as f32 + part(mixed >> 16),
        )
    }

    pub(crate) fn becomes(&mut self, stage: Stage, day: u32) {
        self.stage = stage;
        self.since = day;
    }
}
