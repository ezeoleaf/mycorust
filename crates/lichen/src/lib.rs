//! Headless lichen engine.
//!
//! A lichen is a fungus that keeps an alga or a cyanobacterium inside it and
//! lives on what that partner makes from light. It has no roots and no way to
//! hold water, so it is alive only while it is wet: rain or dew switches it
//! on, drying switches it off. It grows at its edge, a few millimetres a year
//! at best.
//!
//! The engine keeps that much and little more. A [`Community`] is a set of
//! thalli on a [`Surface`], stepped one day at a time under a [`Climate`]. On
//! a wet day every cell of lichen earns or loses carbon, passes some to its
//! neighbours in the same thallus, and a cell at the edge with enough saved
//! takes the bare rock next to it.
//!
//! The species are invented and their numbers are chosen by hand, so that the
//! growth forms keep the order they have in the field. Nothing here is fitted
//! to measurements.

mod carbon;
mod community;
mod sky;
mod species;
mod surface;
#[cfg(test)]
mod tests;

pub use carbon::{carbon, yearly, Carbon};
pub use community::{Census, Community, Config, Standing, Thallus};
pub use mycorust_world::{Grid, Map, Season};
pub use sky::{Climate, Day};
pub use species::{Form, Partner, Propagule, Species};
pub use surface::Surface;
