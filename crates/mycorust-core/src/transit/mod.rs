//! Transit scenarios: let the mycelium loose on a map with food on the towns,
//! then thin what it explored into a transport network.
//!
//! This follows the slime mould experiment of Tero et al., "Rules for
//! Biologically Inspired Adaptive Network Design" (Science, 2010), in which
//! *Physarum polycephalum* joined oat flakes laid out like the towns around
//! Tokyo with a network much like the region's railways. That map comes with
//! the engine ([`Scenario::tokyo`]); others are read from map files
//! ([`Scenario::from_file`]).
//!
//! A run has two phases. First the engine's hyphae forage outwards from the
//! home town, kept off the water and slowed by the mountains, until they have
//! found every town. What they explored then goes to the paper's tube model
//! ([`TransitNetwork::adapt`]): flow is pushed between pairs of towns, tubes
//! that carry it thicken, and the rest wither away.

mod map;
mod network;
#[cfg(test)]
mod tests;

use rand::Rng;

use crate::config::SimulationConfig;
use crate::grid::Grid;
use crate::simulation::Simulation;

pub use map::{MapError, GRID_RANGE};
pub use network::{Adaptation, Measures, TransitNetwork, Tube};

/// Tips the mycelium starts with, all on the home town.
const START_TIPS: usize = 12;
/// Sugar in open ground, enough to keep a foraging tip alive.
const SOIL_SUGAR: f32 = 0.1;
/// Nitrogen as a share of sugar that gives the 10:1 ratio hyphae grow best on.
const NITROGEN_SHARE: f32 = 0.2;
/// Size of the food on a town, in grid cells.
const FOOD_RADIUS: f32 = 3.0;
/// Sugar added to the middle of each town's food every step.
const FOOD_PER_STEP: f32 = 0.05;
/// The spanning tree may cross this much water in one link, in grid cells.
const WIDEST_CROSSING: f32 = 4.0;
/// Exploring goes on at least this many steps per cell of the map's side, so
/// the towns get more than one way in.
const SHORTEST_EXPLORATION: f32 = 7.5;
/// Exploring stops after this many steps per cell of the map's side, even if a
/// town is still missing.
const LONGEST_EXPLORATION: f32 = 25.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Town {
    pub name: String,
    /// Position in grid cells.
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: String,
    pub title: String,
    pub grid_size: usize,
    pub km_per_cell: f32,
    pub towns: Vec<Town>,
    /// Index of the town the mycelium starts from.
    pub home: usize,
    /// Sea and lakes, which nothing grows across.
    pub water: Grid<bool>,
    /// Height of the ground, from 0 on the plain to 1 in the mountains.
    pub relief: Grid<f32>,
    /// Today's rail links between the towns, as pairs of town indices. A map
    /// may have none.
    pub rail: Vec<(usize, usize)>,
}

impl Scenario {
    /// Engine settings for the exploring phase: a single colony on a quiet
    /// map, with no weather, zones, or fruiting to distract it.
    pub fn config(&self) -> SimulationConfig {
        SimulationConfig {
            grid_size: self.grid_size,
            initial_hyphae_count: 0,
            obstacle_count: 0,
            zones_enabled: false,
            weather_enabled: false,
            seasonal_cycles_enabled: false,
            soil_moisture_enabled: false,
            senescence_enabled: false,
            flow_enabled: false,
            tropism_strength: 0.0,
            // Branch freely, so the plain is covered from every side
            branch_prob: 0.02,
            fruiting_min_hyphae: usize::MAX,
            // The mountains are the only light on the map
            shaded_zone_count: 0,
            sunlit_zone_count: 0,
            light_growth_penalty: 0.6,
            nutrient_regen_floor: SOIL_SUGAR,
            record_segments: false,
            record_graph: true,
            graph_node_spacing: network::NODE_SPACING,
            ..SimulationConfig::default()
        }
    }

    /// A simulation with the map laid out and the mycelium planted on the home town.
    pub fn simulation<R: Rng>(&self, rng: &mut R) -> Simulation {
        let mut sim = Simulation::with_config(rng, self.config());
        sim.state.obstacles = self.water.clone();
        sim.state.light_exposure = self.relief.clone();
        sim.state.nutrients.clear();
        for x in 0..self.grid_size {
            for y in 0..self.grid_size {
                if !self.water[(x, y)] {
                    sim.state.nutrients.sugar[(x, y)] = SOIL_SUGAR;
                    sim.state.nutrients.nitrogen[(x, y)] = SOIL_SUGAR * NITROGEN_SHARE;
                }
            }
        }
        for town in &self.towns {
            let (x, y) = (town.x as usize, town.y as usize);
            let nutrients = &mut sim.state.nutrients;
            nutrients.add_patch(x, y, FOOD_RADIUS, 1.0, NITROGEN_SHARE);
        }

        let home = &self.towns[self.home];
        for _ in 0..START_TIPS {
            let x = home.x + rng.gen_range(-1.0..1.0);
            let y = home.y + rng.gen_range(-1.0..1.0);
            sim.spawn_hypha_at(rng, x, y);
        }
        sim
    }

    /// Top up the food on every town. Call once per step: like the oat flakes
    /// of the experiment, a town is never eaten bare.
    pub fn feed(&self, sim: &mut Simulation) {
        for town in &self.towns {
            let (x, y) = (town.x as usize, town.y as usize);
            let sugar = FOOD_PER_STEP;
            let nutrients = &mut sim.state.nutrients;
            nutrients.add_patch(x, y, FOOD_RADIUS, sugar, sugar * NITROGEN_SHARE);
        }
    }

    /// Distance between two towns in grid cells.
    pub fn distance(&self, a: usize, b: usize) -> f32 {
        let (a, b) = (&self.towns[a], &self.towns[b]);
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    /// Water under the straight line between two towns, in grid cells.
    fn water_between(&self, a: usize, b: usize) -> f32 {
        const STRIDE: f32 = 0.5;
        let (from, to) = (&self.towns[a], &self.towns[b]);
        let samples = (self.distance(a, b) / STRIDE).ceil().max(1.0) as usize;
        let wet = (0..=samples)
            .filter(|&i| {
                let t = i as f32 / samples as f32;
                let x = from.x + (to.x - from.x) * t;
                let y = from.y + (to.y - from.y) * t;
                self.water.get(x as usize, y as usize) == Some(&true)
            })
            .count();
        wet as f32 * STRIDE
    }

    /// Today's railways, as straight links between the towns.
    pub fn rail_network(&self) -> TransitNetwork {
        TransitNetwork::between_towns(self, &self.rail)
    }

    /// The shortest set of straight links that joins every town without a long
    /// water crossing: the cheapest network there could be, and the most fragile.
    pub fn spanning_tree(&self) -> TransitNetwork {
        const AFLOAT: f32 = 1e6;
        let cost = |a: usize, b: usize| {
            let crossing = self.water_between(a, b) > WIDEST_CROSSING;
            self.distance(a, b) + if crossing { AFLOAT } else { 0.0 }
        };

        // Prim's algorithm: grow the tree from the home town by its cheapest link out
        let count = self.towns.len();
        let mut joined = vec![false; count];
        let mut nearest: Vec<(f32, usize)> = (0..count)
            .map(|t| (cost(self.home, t), self.home))
            .collect();
        joined[self.home] = true;
        let mut links = Vec::with_capacity(count.saturating_sub(1));
        for _ in 1..count {
            let Some(next) = (0..count)
                .filter(|&t| !joined[t])
                .min_by(|&a, &b| nearest[a].0.total_cmp(&nearest[b].0))
            else {
                break;
            };
            joined[next] = true;
            links.push((nearest[next].1, next));
            for town in (0..count).filter(|&t| !joined[t]) {
                let link = cost(next, town);
                if link < nearest[town].0 {
                    nearest[town] = (link, next);
                }
            }
        }
        TransitNetwork::between_towns(self, &links)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The mycelium is still looking for the towns.
    Exploring,
    /// Flow is thinning what the mycelium explored.
    Refining,
    /// The network has stopped changing.
    Settled,
}

/// One run of a scenario, from the first tips to the settled network.
pub struct TransitRun {
    pub scenario: Scenario,
    pub sim: Simulation,
    pub adaptation: Adaptation,
    /// Towns the mycelium has found so far.
    pub found: Vec<bool>,
    /// Everything the mycelium explored, kept so the thinning can be run again.
    pub explored: Option<TransitNetwork>,
    /// The network being thinned.
    pub network: Option<TransitNetwork>,
}

impl TransitRun {
    pub fn new<R: Rng>(scenario: Scenario, rng: &mut R) -> Self {
        let sim = scenario.simulation(rng);
        let mut found = vec![false; scenario.towns.len()];
        found[scenario.home] = true;
        Self {
            scenario,
            sim,
            adaptation: Adaptation::default(),
            found,
            explored: None,
            network: None,
        }
    }

    pub fn phase(&self) -> Phase {
        match &self.network {
            None => Phase::Exploring,
            Some(network) if network.is_settled(&self.adaptation) => Phase::Settled,
            Some(_) => Phase::Refining,
        }
    }

    pub fn towns_found(&self) -> usize {
        self.found.iter().filter(|&&f| f).count()
    }

    /// Advance by one simulation step while exploring, or by one round of the
    /// tube model while refining.
    pub fn step<R: Rng>(&mut self, rng: &mut R) {
        let Some(network) = &mut self.network else {
            self.explore(rng);
            return;
        };
        network.adapt(rng, &self.adaptation, 1);
    }

    fn explore<R: Rng>(&mut self, rng: &mut R) {
        self.scenario.feed(&mut self.sim);
        self.sim.step(rng);

        let reach_sq = network::TIP_REACH * network::TIP_REACH;
        let mut tips = 0;
        for h in self.sim.state.hyphae.iter().filter(|h| h.alive) {
            tips += 1;
            for (town, found) in self.scenario.towns.iter().zip(&mut self.found) {
                *found |= (h.x - town.x).powi(2) + (h.y - town.y).powi(2) <= reach_sq;
            }
        }

        let steps = self.sim.state.frame_index as f32;
        let side = self.scenario.grid_size as f32;
        let complete = steps >= SHORTEST_EXPLORATION * side && self.found.iter().all(|&f| f);
        if complete || steps >= LONGEST_EXPLORATION * side || tips == 0 {
            self.begin_refining();
        }
    }

    /// Stop exploring and hand the mycelium over to the tube model. While
    /// refining or settled, this starts the thinning over.
    pub fn begin_refining(&mut self) {
        let explored = self.explored.get_or_insert_with(|| {
            TransitNetwork::from_mycelium(&self.sim.state.graph, &self.scenario)
        });
        self.network = Some(explored.clone());
    }

    /// Run until the network has settled.
    pub fn finish<R: Rng>(&mut self, rng: &mut R) {
        while self.phase() != Phase::Settled {
            self.step(rng);
        }
    }
}
