//! The ground the engines share.
//!
//! Nothing here grows. This crate holds what the engines stand on: the
//! square grid every field is kept in, the weather and its seasons, and maps
//! read from files. The engines are `mycorust-mycelium`, `mycorust-lichen`
//! and `mycorust-cordyceps`.

pub mod grid;
pub mod map;
pub mod weather;

pub use grid::Grid;
pub use map::{Farm, Map, MapError, Town, GRID_RANGE};
pub use weather::{EnvironmentalStress, Season, Weather};
