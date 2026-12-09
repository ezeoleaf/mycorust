//! The ants: a nest, and the foragers that leave it.

use crate::strain::Strain;

/// What a forager is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// In the nest between two trips.
    Resting,
    /// Out looking for food, along a trail if she finds one.
    Searching,
    /// On her way home, with food or without.
    Returning,
    /// Walking about with the fungus in charge, until she bites.
    Straying,
}

/// The fungus in an ant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Infection {
    pub strain: Strain,
    /// The day it kills her on.
    pub ends: u32,
    /// Whether it drives her off to climb first.
    pub driven: bool,
}

/// One forager.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ant {
    pub x: usize,
    pub y: usize,
    pub task: Task,
    /// Whether she carries food.
    pub loaded: bool,
    pub infection: Option<Infection>,
    /// The way she faces, as an index into the compass.
    pub(crate) heading: u8,
    /// Steps since she took up her task.
    pub(crate) since: u32,
    /// Where she turned for home.
    pub(crate) from: (usize, usize),
}

/// An ant colony. Only the foragers are followed one by one: the rest of the
/// colony is a number of workers in the nest and the food they have stored.
#[derive(Clone, Debug, Default)]
pub struct Colony {
    /// Workers in the nest who do not forage.
    pub workers: u32,
    /// Food in the nest, in loads: what one forager carries home in one trip.
    pub stores: f32,
    pub ants: Vec<Ant>,
}

impl Colony {
    /// Every ant of the colony.
    pub fn size(&self) -> u32 {
        self.workers + self.ants.len() as u32
    }
}
