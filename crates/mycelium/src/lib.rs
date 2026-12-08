//! Headless mycelium growth engine.
//!
//! This crate is the mycelium of MycoRust: simulation state, nutrient fields,
//! and network analysis. It has no UI or HTTP dependencies. The grid, the
//! weather and the maps it stands on are `mycorust-world`, re-exported here.
//! Interactive visualization lives in `mycorust`; experiments live in
//! `ideas/mycelium/*`.

pub mod config;
pub mod graph;
pub mod hypha;
pub mod metrics;
pub mod nutrients;
pub mod simulation;
pub mod spore;
pub mod transit;
pub mod types;

pub use mycorust_world::{grid, weather};

pub use config::{SimulationConfig, SpeciesConfig};
pub use graph::{EdgeKind, GraphEdge, GraphNode, MyceliumGraph};
pub use grid::Grid;
pub use hypha::Hypha;
pub use metrics::{analyze, nearest_hypha, shortest_path_length, NetworkMetrics};
pub use simulation::{
    light_growth_factor, moisture_growth_factor, Simulation, SimulationState, SnapshotError,
};
pub use spore::Spore;
pub use types::{Connection, FruitBody, Segment, Vec2, Zone, ZoneType};
pub use weather::{EnvironmentalStress, Season, Weather};
