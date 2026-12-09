//! Save and restore a whole simulation as JSON.
//!
//! A snapshot holds the configuration and the full state. View toggles and the
//! random number generator are not part of it: a restored simulation continues
//! exactly like the original only if both are stepped with identically seeded RNGs.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use super::{Simulation, SimulationState};
use crate::config::SimulationConfig;

const SNAPSHOT_VERSION: u32 = 1;

#[derive(Debug)]
pub enum SnapshotError {
    Io(std::io::Error),
    Format(serde_json::Error),
    /// Written by a different snapshot format version.
    Version(u32),
    /// Well-formed JSON whose contents do not fit together.
    Invalid(String),
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "snapshot I/O error: {e}"),
            Self::Format(e) => write!(f, "snapshot is not valid: {e}"),
            Self::Version(v) => write!(
                f,
                "snapshot version {v} is not supported (expected {SNAPSHOT_VERSION})"
            ),
            Self::Invalid(reason) => write!(f, "snapshot is inconsistent: {reason}"),
        }
    }
}

impl std::error::Error for SnapshotError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Format(e) => Some(e),
            Self::Version(_) | Self::Invalid(_) => None,
        }
    }
}

impl From<std::io::Error> for SnapshotError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for SnapshotError {
    fn from(e: serde_json::Error) -> Self {
        Self::Format(e)
    }
}

#[derive(Serialize)]
struct SnapshotRef<'a> {
    version: u32,
    config: &'a SimulationConfig,
    state: &'a SimulationState,
}

#[derive(Deserialize)]
struct SnapshotHeader {
    version: u32,
}

#[derive(Deserialize)]
struct Snapshot {
    config: SimulationConfig,
    state: SimulationState,
}

fn invalid<T>(reason: impl Into<String>) -> Result<T, SnapshotError> {
    Err(SnapshotError::Invalid(reason.into()))
}

/// Check everything `step()` indexes without bounds checks of its own.
fn validate(config: &SimulationConfig, state: &mut SimulationState) -> Result<(), SnapshotError> {
    let grid_size = config.grid_size;
    let grids = [
        ("nutrients.sugar", state.nutrients.sugar.size()),
        ("nutrients.nitrogen", state.nutrients.nitrogen.size()),
        ("nutrient_memory", state.nutrient_memory.size()),
        ("obstacles", state.obstacles.size()),
        ("zones", state.zones.size()),
        ("soil_moisture", state.soil_moisture.size()),
        ("light_exposure", state.light_exposure.size()),
    ];
    for (name, size) in grids {
        if size != grid_size {
            return invalid(format!("{name} is {size} wide, grid_size is {grid_size}"));
        }
    }
    let well_formed = state.nutrients.sugar.is_well_formed()
        && state.nutrients.nitrogen.is_well_formed()
        && state.nutrient_memory.is_well_formed()
        && state.obstacles.is_well_formed()
        && state.zones.is_well_formed()
        && state.soil_moisture.is_well_formed()
        && state.light_exposure.is_well_formed()
        && state.density_map.is_well_formed();
    if !well_formed {
        return invalid("a grid does not hold size × size cells");
    }
    let density_map_size = grid_size.checked_mul(config.density_map_resolution);
    if density_map_size != Some(state.density_map_size)
        || state.density_map.size() != state.density_map_size
    {
        return invalid("density map does not match grid_size × density_map_resolution");
    }

    let hyphae_len = state.hyphae.len();
    let node_count = state.graph.nodes.len();
    for (i, h) in state.hyphae.iter().enumerate() {
        if h.parent.is_some_and(|p| p >= i) {
            return invalid(format!("hypha {i} has a parent that does not precede it"));
        }
        if h.node.is_some_and(|n| n as usize >= node_count) {
            return invalid(format!("hypha {i} points at a missing graph node"));
        }
    }
    for c in &mut state.connections {
        if c.hypha1 >= hyphae_len || c.hypha2 >= hyphae_len || c.hypha1 == c.hypha2 {
            return invalid("a connection does not join two different hyphae");
        }
        if c.hypha1 > c.hypha2 {
            std::mem::swap(&mut c.hypha1, &mut c.hypha2);
        }
    }
    let edges_ok = state
        .graph
        .edges
        .iter()
        .all(|e| (e.a as usize) < node_count && (e.b as usize) < node_count);
    if !edges_ok {
        return invalid("a graph edge points at a missing node");
    }
    Ok(())
}

impl Simulation {
    fn snapshot(&self) -> SnapshotRef<'_> {
        SnapshotRef {
            version: SNAPSHOT_VERSION,
            config: &self.config,
            state: &self.state,
        }
    }

    /// Serialize the configuration and full state.
    pub fn to_json(&self) -> Result<String, SnapshotError> {
        Ok(serde_json::to_string(&self.snapshot())?)
    }

    /// Rebuild a simulation from `to_json` output.
    pub fn from_json(json: &str) -> Result<Self, SnapshotError> {
        let header: SnapshotHeader = serde_json::from_str(json)?;
        if header.version != SNAPSHOT_VERSION {
            return Err(SnapshotError::Version(header.version));
        }
        let Snapshot { config, mut state } = serde_json::from_str(json)?;
        validate(&config, &mut state)?;
        state.rebuild_derived(config.grid_size);
        Ok(Self::from_parts(state, config))
    }

    pub fn save_snapshot(&self, path: impl AsRef<Path>) -> Result<(), SnapshotError> {
        let mut out = BufWriter::new(File::create(path)?);
        serde_json::to_writer(&mut out, &self.snapshot())?;
        out.flush()?;
        Ok(())
    }

    pub fn load_snapshot(path: impl AsRef<Path>) -> Result<Self, SnapshotError> {
        Self::from_json(&std::fs::read_to_string(path)?)
    }
}
