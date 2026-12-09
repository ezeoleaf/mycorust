//! Simulation state and the per-step pipeline.
//!
//! `step()` runs the systems in a fixed order; each lives in its own module:
//! `environment` (weather, moisture, zones, diffusion), `growth` (the per-tip
//! update), `network` (fusion, anastomosis, flow), `reproduction` (spores and
//! fruit bodies).
//!
//! Hypha indices are stable for the whole step: tips that die or fuse are only
//! marked `alive = false`, and a single compaction at the end of the step
//! removes them and rewrites every parent and connection index.

mod environment;
mod growth;
mod network;
mod reproduction;
mod snapshot;
mod spatial;
#[cfg(test)]
mod tests;

pub use growth::{light_growth_factor, moisture_growth_factor};
pub use snapshot::SnapshotError;
pub use spatial::{SpatialHash, SPATIAL_CELL};

use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

use crate::config::SimulationConfig;
use crate::graph::MyceliumGraph;
use crate::grid::Grid;
use crate::hypha::Hypha;
use crate::nutrients::NutrientGrid;
use crate::spore::Spore;
use crate::types::{Connection, FruitBody, Segment, Zone, ZoneType};
use crate::weather::{EnvironmentalStress, Weather};

/// Fixed timestep used by weather, fruiting, and other time-based systems.
/// Idea crates get deterministic clocks; the UI still presents ~60 FPS.
const SIM_FPS: f32 = 60.0;

fn sim_dt() -> f32 {
    1.0 / SIM_FPS
}

#[inline]
fn in_bounds(x: f32, y: f32, grid_size: usize) -> bool {
    x >= 0.0 && y >= 0.0 && x < grid_size as f32 && y < grid_size as f32
}

/// Mutable access to two different elements of a slice, in the order asked for.
fn pair_mut<T>(items: &mut [T], a: usize, b: usize) -> Option<(&mut T, &mut T)> {
    if a == b || a >= items.len() || b >= items.len() {
        return None;
    }
    if a < b {
        let (left, right) = items.split_at_mut(b);
        Some((&mut left[a], &mut right[0]))
    } else {
        let (left, right) = items.split_at_mut(a);
        Some((&mut right[0], &mut left[b]))
    }
}

// Simulation state - contains all mutable state data
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimulationState {
    pub nutrients: NutrientGrid,
    #[serde(skip)]
    pub nutrients_back: NutrientGrid, // Scratch buffer for diffusion
    pub nutrient_memory: Grid<f32>, // Memory grid: decaying weights of nutrient locations
    pub obstacles: Grid<bool>,
    /// Growing tips. All alive between steps; see the module docs.
    pub hyphae: Vec<Hypha>,
    pub spores: Vec<Spore>,
    /// Trails, oldest first.
    pub segments: VecDeque<Segment>,
    /// Anastomosis links, always stored with `hypha1 < hypha2`.
    pub connections: Vec<Connection>,
    #[serde(skip)]
    pub connection_set: HashSet<(usize, usize)>, // Fast lookup for connections
    pub fruit_bodies: Vec<FruitBody>,
    pub fruit_cooldown_timer: f32,
    pub fruiting_failed_attempts: u32,
    pub frame_index: u64,
    #[serde(skip)]
    pub spatial: SpatialHash, // Reusable spatial hash of living hyphae
    // Weather system
    pub weather: Weather,
    // Water flow (uniform across the grid; drags nutrients downstream)
    pub flow_vx: f32,
    pub flow_vy: f32,
    // Mycelial density map (for self-inhibition)
    pub density_map: Grid<f32>, // Density map: tracks hyphae density per region
    pub density_map_size: usize, // Size of density map (grid_size * density_map_resolution)
    // Contaminants/competitors zones
    pub zones: Grid<Zone>, // Zone grid: toxic zones, competitors, deadwood patches
    // Soil moisture system
    pub soil_moisture: Grid<f32>, // Soil moisture grid (0.0 = dry, 1.0 = saturated)
    #[serde(skip)]
    pub soil_moisture_back: Grid<f32>, // Scratch buffer for moisture diffusion
    // Light exposure system
    pub light_exposure: Grid<f32>, // Light exposure grid (0.0 = shaded, 1.0 = full sun)
    /// Whole-mycelium graph, filled only when `record_graph` is on.
    pub graph: MyceliumGraph,
}

impl SimulationState {
    pub fn new(config: &SimulationConfig) -> Self {
        let grid_size = config.grid_size;
        let density_map_size = grid_size * config.density_map_resolution;
        Self {
            nutrients: NutrientGrid::new(grid_size),
            nutrients_back: NutrientGrid::new(grid_size),
            nutrient_memory: Grid::new(grid_size, 0.0),
            obstacles: Grid::new(grid_size, false),
            hyphae: Vec::new(),
            spores: Vec::new(),
            segments: VecDeque::new(),
            connections: Vec::new(),
            connection_set: HashSet::new(),
            fruit_bodies: Vec::new(),
            fruit_cooldown_timer: 0.0,
            fruiting_failed_attempts: 0,
            frame_index: 0,
            spatial: SpatialHash::new(grid_size),
            weather: Weather::new(),
            flow_vx: 0.0,
            flow_vy: 0.0,
            density_map: Grid::new(density_map_size, 0.0),
            density_map_size,
            zones: Grid::new(grid_size, Zone::default()),
            soil_moisture: Grid::new(grid_size, 0.5), // Start at moderate moisture
            soil_moisture_back: Grid::new(grid_size, 0.5),
            light_exposure: Grid::new(grid_size, 0.5), // Start at moderate light
            graph: MyceliumGraph::default(),
        }
    }

    /// Recreate everything that is derived from the rest of the state
    /// (scratch buffers, spatial hash, connection lookup).
    fn rebuild_derived(&mut self, grid_size: usize) {
        self.nutrients_back = NutrientGrid::new(grid_size);
        self.soil_moisture_back = Grid::new(grid_size, 0.5);
        self.spatial = SpatialHash::new(grid_size);
        self.spatial.rebuild(&self.hyphae);
        self.rebuild_connection_set();
    }

    fn rebuild_connection_set(&mut self) {
        self.connection_set.clear();
        self.connection_set
            .extend(self.connections.iter().map(|c| (c.hypha1, c.hypha2)));
    }
}

// Simulation - contains state, config, and control flags
pub struct Simulation {
    pub state: SimulationState,
    pub config: SimulationConfig,
    pub paused: bool,
    pub connections_visible: bool,
    pub minimap_visible: bool,
    pub hyphae_visible: bool,
    pub memory_visible: bool, // Network Intelligence: Toggle memory overlay
    pub enhanced_visualization: bool, // Performance: Enhanced visualization with flow/stress
    pub show_flow: bool,      // Show nutrient flow intensity
    pub show_stress: bool,    // Show environmental stress
    pub help_popup_visible: bool, // Show help popup window
    // Heatmap layers
    pub heatmap_nutrients: bool, // Toggle nutrients heatmap
    pub heatmap_moisture: bool,  // Toggle moisture heatmap
    pub heatmap_age: bool,       // Toggle hyphal age heatmap
    pub heatmap_flow: bool,      // Toggle resource flow heatmap
    pub heatmap_growth: bool,    // Toggle growth probability heatmap
    pub speed_multiplier: f32,
    pub speed_accumulator: f32,
    // Performance: Cache for visualization (computed once per frame)
    pub hypha_flow_cache: Vec<f32>, // Pre-computed flow values per hypha
}

// Implement Deref for convenience - allows sim.nutrients instead of sim.state.nutrients
impl std::ops::Deref for Simulation {
    type Target = SimulationState;
    fn deref(&self) -> &Self::Target {
        &self.state
    }
}

impl std::ops::DerefMut for Simulation {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.state
    }
}

impl Simulation {
    pub fn new<R: Rng>(rng: &mut R) -> Self {
        Self::with_config(rng, SimulationConfig::default())
    }

    pub fn with_config<R: Rng>(rng: &mut R, config: SimulationConfig) -> Self {
        let grid_size = config.grid_size;
        let mut state = SimulationState::new(&config);

        // Initialize nutrients with realistic organic distribution
        environment::initialize_realistic_nutrients(&mut state.nutrients, grid_size, rng);

        // Initialize obstacles
        for _ in 0..config.obstacle_count {
            let x = rng.gen_range(0..grid_size);
            let y = rng.gen_range(0..grid_size);
            state.obstacles[(x, y)] = true;
        }

        // Initialize contaminant/competitor zones
        if config.zones_enabled {
            // Toxic zones
            for _ in 0..config.toxic_zone_count {
                let center_x = rng.gen_range(0..grid_size);
                let center_y = rng.gen_range(0..grid_size);
                let radius = config.toxic_zone_radius;
                environment::create_zone(
                    &mut state.zones,
                    center_x,
                    center_y,
                    radius,
                    ZoneType::Toxic,
                    0.8,
                );
            }

            // Competitor zones
            for _ in 0..config.competitor_zone_count {
                let center_x = rng.gen_range(0..grid_size);
                let center_y = rng.gen_range(0..grid_size);
                let radius = config.competitor_zone_radius;
                environment::create_zone(
                    &mut state.zones,
                    center_x,
                    center_y,
                    radius,
                    ZoneType::Competitor,
                    0.7,
                );
            }

            // Deadwood patches (nutrient-rich but may have mild effects)
            for _ in 0..config.deadwood_patch_count {
                let center_x = rng.gen_range(0..grid_size);
                let center_y = rng.gen_range(0..grid_size);
                let radius = 6.0;
                environment::create_zone(
                    &mut state.zones,
                    center_x,
                    center_y,
                    radius,
                    ZoneType::Deadwood,
                    0.5,
                );
                // Add nutrients to deadwood patches
                for dx in -radius as isize..=radius as isize {
                    for dy in -radius as isize..=radius as isize {
                        let dist = ((dx * dx + dy * dy) as f32).sqrt();
                        if dist <= radius {
                            let x =
                                (center_x as isize + dx).clamp(0, grid_size as isize - 1) as usize;
                            let y =
                                (center_y as isize + dy).clamp(0, grid_size as isize - 1) as usize;
                            let intensity = 1.0 - (dist / radius);
                            state.nutrients.add_sugar(x, y, intensity * 0.3);
                            state.nutrients.add_nitrogen(x, y, intensity * 0.2);
                        }
                    }
                }
            }
        }

        // Initialize hyphae: around the centre, or one cluster per species on a ring
        let species_count = config.species_count();
        let count = if species_count > 1 {
            config.initial_hyphae_count.max(species_count)
        } else {
            config.initial_hyphae_count
        };
        let max_bound = (grid_size as f32 - 2.0).max(1.0);
        state.hyphae = Vec::with_capacity(count);
        for k in 0..count {
            let species = (k % species_count) as u8;
            let (sx, sy) = Self::seed_position(&config, species);
            let cx = (sx + rng.gen_range(-10.0..10.0)).clamp(1.0, max_bound);
            let cy = (sy + rng.gen_range(-10.0..10.0)).clamp(1.0, max_bound);
            let angle = rng.gen_range(0.0..std::f32::consts::TAU);
            state.hyphae.push(Hypha::new(cx, cy, angle, species));
        }

        // Shaded and sunlit patches
        environment::initialize_light(&mut state.light_exposure, &config, rng);

        Self::from_parts(state, config)
    }

    fn from_parts(state: SimulationState, config: SimulationConfig) -> Self {
        Self {
            state,
            config,
            paused: false,
            connections_visible: true,
            minimap_visible: false,
            hyphae_visible: true,
            memory_visible: false,
            enhanced_visualization: false,
            show_flow: true,
            show_stress: true,
            help_popup_visible: false,
            heatmap_nutrients: true, // Default: show nutrients
            heatmap_moisture: false,
            heatmap_age: false,
            heatmap_flow: false,
            heatmap_growth: false,
            speed_multiplier: 1.0,
            speed_accumulator: 0.0,
            hypha_flow_cache: Vec::new(),
        }
    }

    /// Where a species starts: the grid centre for a single species, otherwise
    /// evenly spaced on a ring around it.
    fn seed_position(config: &SimulationConfig, species: u8) -> (f32, f32) {
        let center = config.grid_size as f32 / 2.0;
        let species_count = config.species_count();
        if species_count == 1 {
            return (center, center);
        }
        let angle = std::f32::consts::TAU * species as f32 / species_count as f32;
        let radius = config.grid_size as f32 / 4.0;
        (center + angle.cos() * radius, center + angle.sin() * radius)
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }
    pub fn toggle_connections(&mut self) {
        self.connections_visible = !self.connections_visible;
    }
    pub fn toggle_minimap(&mut self) {
        self.minimap_visible = !self.minimap_visible;
    }
    pub fn toggle_hyphae_visibility(&mut self) {
        self.hyphae_visible = !self.hyphae_visible;
    }
    pub fn toggle_memory_visibility(&mut self) {
        self.memory_visible = !self.memory_visible;
    }
    pub fn toggle_enhanced_visualization(&mut self) {
        self.enhanced_visualization = !self.enhanced_visualization;
    }
    pub fn toggle_flow_visualization(&mut self) {
        self.show_flow = !self.show_flow;
    }
    pub fn toggle_stress_visualization(&mut self) {
        self.show_stress = !self.show_stress;
    }
    pub fn toggle_heatmap_nutrients(&mut self) {
        self.heatmap_nutrients = !self.heatmap_nutrients;
    }
    pub fn toggle_heatmap_moisture(&mut self) {
        self.heatmap_moisture = !self.heatmap_moisture;
    }
    pub fn toggle_heatmap_age(&mut self) {
        self.heatmap_age = !self.heatmap_age;
    }
    pub fn toggle_heatmap_flow(&mut self) {
        self.heatmap_flow = !self.heatmap_flow;
    }
    pub fn toggle_heatmap_growth(&mut self) {
        self.heatmap_growth = !self.heatmap_growth;
    }

    pub fn toggle_help_popup(&mut self) {
        self.help_popup_visible = !self.help_popup_visible;
    }

    pub fn increase_speed(&mut self) {
        self.speed_multiplier = (self.speed_multiplier * 1.5).min(10.0);
    }
    pub fn decrease_speed(&mut self) {
        self.speed_multiplier = (self.speed_multiplier / 1.5).max(0.1);
    }
    pub fn reset_speed(&mut self) {
        self.speed_multiplier = 1.0;
    }
    pub fn reset<R: Rng>(&mut self, rng: &mut R) {
        self.state.hyphae.clear();
        self.state.spores.clear();
        self.state.segments.clear();
        self.state.connections.clear();
        self.state.connection_set.clear();
        self.state.fruit_bodies.clear();
        self.state.graph.clear();
        self.state.fruit_cooldown_timer = 0.0;
        self.state.fruiting_failed_attempts = 0;
        self.hypha_flow_cache.clear();

        // Network Intelligence: Clear memory
        self.state.nutrient_memory.fill(0.0);

        // Regenerate nutrients with new realistic distribution
        environment::initialize_realistic_nutrients(
            &mut self.state.nutrients,
            self.config.grid_size,
            rng,
        );

        // One fresh tip per species
        for species in 0..self.config.species_count() as u8 {
            let (cx, cy) = Self::seed_position(&self.config, species);
            self.spawn_hypha_of_species(rng, cx, cy, species);
        }
    }
    pub fn clear_segments(&mut self) {
        self.state.segments.clear();
    }
    pub fn spawn_hypha_at<R: Rng>(&mut self, rng: &mut R, gx: f32, gy: f32) {
        self.spawn_hypha_of_species(rng, gx, gy, 0);
    }
    pub fn spawn_hypha_of_species<R: Rng>(&mut self, rng: &mut R, gx: f32, gy: f32, species: u8) {
        let angle = rng.gen_range(0.0..std::f32::consts::TAU);
        self.state.hyphae.push(Hypha::new(gx, gy, angle, species));
    }
    pub fn add_nutrient_patch(&mut self, gx: usize, gy: usize) {
        let grid_size = self.config.grid_size;
        for dx in -3..=3 {
            for dy in -3..=3 {
                let nx = (gx as i32 + dx).clamp(0, grid_size as i32 - 1) as usize;
                let ny = (gy as i32 + dy).clamp(0, grid_size as i32 - 1) as usize;
                let dist = ((dx * dx + dy * dy) as f32).sqrt();
                if dist < 3.0 {
                    self.state.nutrients.add_sugar(nx, ny, 1.0);
                }
            }
        }
    }
    pub fn add_nitrogen_patch(&mut self, gx: usize, gy: usize) {
        let grid_size = self.config.grid_size;
        for dx in -3..=3 {
            for dy in -3..=3 {
                let nx = (gx as i32 + dx).clamp(0, grid_size as i32 - 1) as usize;
                let ny = (gy as i32 + dy).clamp(0, grid_size as i32 - 1) as usize;
                let dist = ((dx * dx + dy * dy) as f32).sqrt();
                if dist < 3.0 {
                    self.state.nutrients.add_nitrogen(nx, ny, 1.0);
                }
            }
        }
    }
    pub fn add_nutrient_cell(&mut self, gx: usize, gy: usize) {
        self.state.nutrients.add_sugar(gx, gy, 1.0);
    }
    pub fn add_nitrogen_cell(&mut self, gx: usize, gy: usize) {
        self.state.nutrients.add_nitrogen(gx, gy, 1.0);
    }

    pub fn stats(&self) -> (usize, usize, usize, usize, f32, f32) {
        // Avoid Vec allocation - iterate directly
        let mut hyphae_count = 0;
        let mut total_energy = 0.0f32;
        for h in &self.state.hyphae {
            if h.alive {
                hyphae_count += 1;
                total_energy += h.energy;
            }
        }
        let avg_energy = if hyphae_count > 0 {
            total_energy / hyphae_count as f32
        } else {
            0.0
        };
        let spores_count = self.state.spores.iter().filter(|s| s.alive).count();
        let connections_count = self.state.connections.len();
        (
            hyphae_count,
            spores_count,
            connections_count,
            self.state.fruit_bodies.len(),
            avg_energy,
            total_energy,
        )
    }

    /// Living hyphae per species, indexed by species id.
    pub fn species_counts(&self) -> Vec<usize> {
        let mut counts = vec![0; self.config.species_count()];
        for h in self.state.hyphae.iter().filter(|h| h.alive) {
            if let Some(count) = counts.get_mut(h.species as usize) {
                *count += 1;
            }
        }
        counts
    }

    /// Age of a trail segment in the units of `max_segment_age`.
    pub fn segment_age(&self, segment: &Segment) -> f32 {
        segment.age(self.state.frame_index, self.config.segment_age_increment)
    }

    /// Run `n` simulation steps.
    pub fn step_n<R: Rng>(&mut self, rng: &mut R, n: usize) {
        for _ in 0..n {
            self.step(rng);
        }
    }

    /// Apply an environmental shock (drought, flood, heat, cold, pollution).
    /// Pollution also plants a toxic zone at the grid center.
    pub fn apply_stress(&mut self, stress: EnvironmentalStress) {
        self.state.weather.apply_stress(stress);
        if stress == EnvironmentalStress::Pollution {
            let center = self.config.grid_size / 2;
            let radius = (self.config.grid_size as f32 * 0.18).max(6.0);
            environment::create_zone(
                &mut self.state.zones,
                center,
                center,
                radius,
                ZoneType::Toxic,
                0.9,
            );
        }
        if stress == EnvironmentalStress::Drought || stress == EnvironmentalStress::HeatShock {
            for cell in self.state.soil_moisture.iter_mut() {
                *cell *= 0.25;
            }
        }
        if stress == EnvironmentalStress::Flood {
            for cell in self.state.soil_moisture.iter_mut() {
                *cell = (*cell + 0.6).min(1.0);
            }
        }
    }

    pub fn step<R: Rng>(&mut self, rng: &mut R) {
        self.state.frame_index += 1;

        self.update_weather(rng);
        self.update_soil_moisture();
        self.decay_memory_and_signals();
        self.expire_segments();

        self.grow_hyphae(rng);
        self.fuse_hyphae();
        self.form_connections();
        self.flow_along_connections();
        self.prune_weak();

        self.update_flow_field(rng);
        self.update_zones();
        self.update_density_map();
        self.diffuse_nutrients();
        self.regenerate_nutrients(rng);

        self.update_spores(rng);
        self.try_fruiting(rng);
        self.update_fruit_bodies(rng);

        self.enforce_hypha_limit();
        self.compact_hyphae();
        self.update_flow_cache();
    }

    fn expire_segments(&mut self) {
        let frame = self.state.frame_index;
        let increment = self.config.segment_age_increment;
        let max_age = self.config.max_segment_age;
        while let Some(oldest) = self.state.segments.front() {
            if oldest.age(frame, increment) < max_age {
                break;
            }
            self.state.segments.pop_front();
        }
    }

    /// Performance: Growth limits - kill excess hyphae if over limit.
    /// Weak tips go first, then the oldest.
    fn enforce_hypha_limit(&mut self) {
        let max_hyphae = self.config.max_hyphae;
        if max_hyphae == 0 {
            return;
        }
        let hyphae = &mut self.state.hyphae;
        let alive = hyphae.iter().filter(|h| h.alive).count();
        if alive <= max_hyphae {
            return;
        }
        let mut excess = alive - max_hyphae;

        for h in hyphae.iter_mut() {
            if excess == 0 {
                break;
            }
            if h.alive && h.energy < 0.3 {
                h.alive = false;
                excess -= 1;
            }
        }

        if excess > 0 {
            let mut by_age: Vec<(f32, usize)> = hyphae
                .iter()
                .enumerate()
                .filter(|(_, h)| h.alive)
                .map(|(i, h)| (h.age, i))
                .collect();
            by_age.sort_by(|a, b| b.0.total_cmp(&a.0)); // Oldest first
            for &(_, idx) in by_age.iter().take(excess) {
                hyphae[idx].alive = false;
            }
        }
    }

    /// Drop dead hyphae and rewrite every index that pointed past them.
    /// Order is preserved, so a parent keeps a lower index than its children.
    fn compact_hyphae(&mut self) {
        let state = &mut self.state;
        if state.hyphae.iter().all(|h| h.alive) {
            return;
        }

        const DEAD: usize = usize::MAX;
        let mut remap = vec![DEAD; state.hyphae.len()];
        let mut next = 0;
        for (i, h) in state.hyphae.iter().enumerate() {
            if h.alive {
                remap[i] = next;
                next += 1;
            }
        }

        state.hyphae.retain(|h| h.alive);
        for (i, h) in state.hyphae.iter_mut().enumerate() {
            h.parent = h
                .parent
                .and_then(|p| remap.get(p).copied())
                .filter(|&p| p != DEAD && p != i);
        }

        state.connections.retain_mut(|c| {
            let a = remap.get(c.hypha1).copied().unwrap_or(DEAD);
            let b = remap.get(c.hypha2).copied().unwrap_or(DEAD);
            if a == DEAD || b == DEAD {
                return false;
            }
            c.hypha1 = a;
            c.hypha2 = b;
            true
        });
        state.rebuild_connection_set();
    }

    /// Performance: Pre-compute hypha flow cache for visualization
    /// (only if enhanced visualization is enabled).
    fn update_flow_cache(&mut self) {
        if !(self.enhanced_visualization && self.show_flow) {
            return;
        }
        self.hypha_flow_cache.clear();
        self.hypha_flow_cache.resize(self.state.hyphae.len(), 0.0);
        for conn in &self.state.connections {
            if let Some(flow) = self.hypha_flow_cache.get_mut(conn.hypha1) {
                *flow += conn.flow_accumulator;
            }
            if let Some(flow) = self.hypha_flow_cache.get_mut(conn.hypha2) {
                *flow += conn.flow_accumulator;
            }
        }
    }
}
