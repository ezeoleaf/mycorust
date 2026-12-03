use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hypha {
    pub x: f32,
    pub y: f32,
    pub prev_x: f32,
    pub prev_y: f32,
    pub angle: f32,
    pub alive: bool,
    pub energy: f32,
    /// Index of the tip this one branched from. Always lower than this tip's own index.
    pub parent: Option<usize>,
    pub age: f32,
    // Network intelligence: adaptive growth
    pub strength: f32,        // Branch strength (affects growth rate)
    pub signal_received: f32, // Accumulated signals received
    pub last_nutrient_location: Option<(f32, f32)>, // Memory of last nutrient location
    // Senescence: biological aging and death
    pub senescence_factor: f32, // 0.0 = healthy, 1.0 = dying/dead (affects death probability and visualization)
    // Nutrient storage (for pressure-based flow)
    pub carbon: f32,   // Stored carbon (from sugar/carbohydrates)
    pub nitrogen: f32, // Stored nitrogen
    /// Index into `SimulationConfig::species`.
    pub species: u8,
    /// Last node this tip laid down in the persistent graph (`record_graph`).
    pub node: Option<u32>,
}

impl Hypha {
    /// A fresh tip with no parent, as planted at start-up or germinated from a spore.
    pub fn new(x: f32, y: f32, angle: f32, species: u8) -> Self {
        Self {
            x,
            y,
            prev_x: x,
            prev_y: y,
            angle,
            alive: true,
            energy: 0.5,
            parent: None,
            age: 0.0,
            strength: 1.0,
            signal_received: 0.0,
            last_nutrient_location: None,
            senescence_factor: 0.0,
            carbon: 0.0,
            nitrogen: 0.0,
            species,
            node: None,
        }
    }
}
