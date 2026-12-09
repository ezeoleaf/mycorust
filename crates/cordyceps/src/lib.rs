//! Headless cordyceps engine.
//!
//! The fungus here is the one that makes "zombie ants", an *Ophiocordyceps*
//! by its present name. It does not forage through soil. It lives inside one
//! forager of an ant colony for some weeks, then drives her off the trail and
//! up a plant, where she bites into a leaf at noon and dies. A stalk grows out
//! of her head, and the spores it sheds fall on the ground below, where other
//! foragers walk.
//!
//! The engine keeps that much and little more. A [`Forest`] is a [`Colony`]
//! of ants on a [`Floor`], stepped 72 times a day under a
//! [`Climate`]. Foragers lay trails between the nest and food, catch spores
//! from the ground they cross and carry the fungus until it kills them; every
//! dead ant left on a leaf is a [`Cadaver`] that dries out, is lost, is taken
//! by another fungus or lives to shed spores of its own.
//!
//! The numbers are chosen by hand, so that the fungus comes back to a colony
//! year after year without emptying it. Nothing here is fitted to
//! measurements.

mod cadaver;
mod colony;
mod floor;
mod forest;
mod sky;
mod strain;
#[cfg(test)]
mod tests;

pub use cadaver::{Cadaver, Stage};
pub use colony::{Ant, Colony, Infection, Task};
pub use floor::{Floor, CELL};
pub use forest::{Census, Config, Forest, Tally, STEPS_IN_DAY};
pub use mycorust_world::Grid;
pub use sky::{Climate, Day};
pub use strain::Strain;
