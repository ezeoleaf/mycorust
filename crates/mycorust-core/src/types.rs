//! Shared geometry and network types. These are UI-agnostic so idea crates
//! can inspect trails and connections without pulling in a renderer.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub hypha1: usize,
    pub hypha2: usize,
    // Network intelligence: track connection strength and signals
    pub strength: f32,         // Connection strength (0.0-1.0), increases with flow
    pub signal: f32,           // Current signal strength propagating through
    pub flow_accumulator: f32, // Accumulated nutrient flow for reinforcement learning
}

/// One step of hyphal trail, in world units (`grid position * cell_size`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub from: Vec2,
    pub to: Vec2,
    /// `frame_index` of the step that laid this segment down.
    pub born: u64,
    pub species: u8,
}

impl Segment {
    /// Age in the units of `max_segment_age` (`segment_age_increment` per step).
    #[inline]
    pub fn age(&self, frame_index: u64, age_increment: f32) -> f32 {
        frame_index.saturating_sub(self.born) as f32 * age_increment
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FruitBody {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub energy: f32,
    pub lifespan: f32,
    pub released_spores: bool,
    pub next_spore_release_age: f32,
    pub species: u8,
}

// Zone types for contaminants/competitors
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoneType {
    None,       // No zone
    Toxic,      // Toxic zone - harms hyphae
    Competitor, // Competitor zone - consumes nutrients (like Trichoderma)
    Deadwood,   // Deadwood patch - nutrient-rich but may have mild effects
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub zone_type: ZoneType,
    pub intensity: f32, // Intensity/strength of the zone (0.0-1.0)
    pub age: f32,       // Age of the zone (for growth/decay)
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            zone_type: ZoneType::None,
            intensity: 0.0,
            age: 0.0,
        }
    }
}
