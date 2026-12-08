//! The ground the engines share.
//!
//! Nothing here grows. This crate holds what a mycelium and a lichen both
//! stand on: the square grid every field is kept in, the weather and its
//! seasons, and maps read from files. The engines are `mycorust-mycelium`
//! and `mycorust-lichen`.

pub mod grid;
pub mod map;
pub mod weather;

pub use grid::Grid;
pub use map::{Farm, Map, MapError, Town, GRID_RANGE};
pub use weather::{EnvironmentalStress, Season, Weather};
