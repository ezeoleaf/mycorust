//! The per-tip update: steering, movement, feeding, ageing, and branching.

use rand::Rng;

use super::{in_bounds, pair_mut, Simulation, SimulationState, SpatialHash};
use crate::config::SimulationConfig;
use crate::graph::{EdgeKind, MyceliumGraph};
use crate::hypha::Hypha;
use crate::nutrients::{memory_gradient, nutrient_gradient};
use crate::types::{Connection, Segment, Vec2, ZoneType};

/// Growth-rate multiplier from soil moisture. Full growth between 0.3 and 0.8;
/// `sensitivity` (`moisture_growth_multiplier`) scales the dry and wet penalties.
pub fn moisture_growth_factor(moisture: f32, sensitivity: f32) -> f32 {
    let penalty = if moisture < 0.3 {
        // Too dry: reduced growth
        1.2 - 0.8 * (moisture / 0.3)
    } else if moisture <= 0.8 {
        // Optimal: full growth
        0.0
    } else {
        // Too wet: slightly reduced growth
        0.6 * (moisture - 0.8) / 0.2
    };
    (1.0 - sensitivity * penalty).max(0.0)
}

/// Growth-rate multiplier from light exposure (fungi avoid bright light).
pub fn light_growth_factor(light: f32, penalty: f32) -> f32 {
    (1.0 - light * penalty).max(0.0)
}

/// Bring the graph up to a tip's current position and return the node there.
pub(super) fn flush_tip(graph: &mut MyceliumGraph, h: &mut Hypha, frame: u64) -> u32 {
    let last = h.node.filter(|&n| (n as usize) < graph.nodes.len());
    if let Some(node) = last {
        let n = &graph.nodes[node as usize];
        if (n.x - h.x).powi(2) + (n.y - h.y).powi(2) < 0.0625 {
            return node;
        }
    }
    let node = graph.add_node(h.x, h.y, frame, h.species);
    if let Some(prev) = last {
        graph.add_edge(prev, node, EdgeKind::Growth);
    }
    h.node = Some(node);
    node
}

/// Where a tip was, and how it was doing, before this step moved anything.
#[derive(Clone, Copy)]
struct TipSnapshot {
    x: f32,
    y: f32,
    alive: bool,
    energy: f32,
}

/// What each tip's anastomosis links give it, as of the start of the step.
struct LinkSupport {
    flow: Vec<f32>,       // Summed flow accumulators of the tip's links
    linked: Vec<bool>,    // Tip has at least one link
    nearest_sq: Vec<f32>, // Squared distance to the closest linked tip
}

impl LinkSupport {
    fn new(snapshot: &[TipSnapshot], connections: &[Connection]) -> Self {
        let n = snapshot.len();
        let mut support = Self {
            flow: vec![0.0; n],
            linked: vec![false; n],
            nearest_sq: vec![f32::INFINITY; n],
        };
        for conn in connections {
            let (a, b) = (conn.hypha1, conn.hypha2);
            if a >= n || b >= n {
                continue;
            }
            for (tip, other) in [(a, b), (b, a)] {
                support.flow[tip] += conn.flow_accumulator;
                support.linked[tip] = true;
                if snapshot[other].alive {
                    let dx = snapshot[tip].x - snapshot[other].x;
                    let dy = snapshot[tip].y - snapshot[other].y;
                    let dist_sq = dx * dx + dy * dy;
                    support.nearest_sq[tip] = support.nearest_sq[tip].min(dist_sq);
                }
            }
        }
        support
    }
}

/// Extra death probability when the temperature is far outside the comfortable band.
fn weather_extreme_death_probability(config: &SimulationConfig, temp: f32) -> f32 {
    if !config.weather_enabled {
        return 0.0;
    }
    let optimal_min = 0.8;
    let optimal_max = 1.2;
    let margin = config.senescence_weather_extreme_threshold;
    if temp >= optimal_min - margin && temp <= optimal_max + margin {
        return 0.0;
    }
    let extreme_factor = if temp < optimal_min {
        (optimal_min - margin - temp) / margin
    } else {
        (temp - optimal_max - margin) / margin
    }
    .min(1.0);
    extreme_factor * 0.0002 // 0.02% max
}

impl Simulation {
    pub(super) fn grow_hyphae<R: Rng>(&mut self, rng: &mut R) {
        let config = &self.config;
        let state = &mut self.state;
        let grid_size = config.grid_size;

        // Neighbour queries see every tip where it stood at the start of the step
        state.spatial.rebuild(&state.hyphae);
        let snapshot: Vec<TipSnapshot> = state
            .hyphae
            .iter()
            .map(|h| TipSnapshot {
                x: h.x,
                y: h.y,
                alive: h.alive,
                energy: h.energy,
            })
            .collect();
        let alive_at_start = snapshot.iter().filter(|s| s.alive).count();
        let support = config
            .senescence_enabled
            .then(|| LinkSupport::new(&snapshot, &state.connections));
        // Each species counts distance from where it was seeded
        let network_centers: Vec<(f32, f32)> = (0..config.species_count())
            .map(|s| Self::seed_position(config, s as u8))
            .collect();

        let SimulationState {
            hyphae,
            nutrients,
            nutrient_memory,
            obstacles,
            zones,
            soil_moisture,
            light_exposure,
            density_map,
            segments,
            spatial,
            weather,
            graph,
            frame_index,
            ..
        } = state;
        let frame = *frame_index;

        // Weather: effects on growth rate, energy use, and survival are the same for every tip
        let weather_growth_multiplier = if config.weather_enabled && config.weather_affects_growth {
            weather.growth_multiplier()
        } else {
            1.0
        };
        // Higher consumption = less energy retention (higher decay)
        let energy_decay_rate = if config.weather_enabled && config.weather_affects_energy {
            let consumption_mult = weather.energy_consumption_multiplier();
            let decay_multiplier = 0.9 + (consumption_mult - 1.0) * 0.15;
            (config.energy_decay_rate * decay_multiplier).min(0.999)
        } else {
            config.energy_decay_rate
        };
        let weather_death_probability =
            weather_extreme_death_probability(config, weather.temperature);

        let density_check_dist_sq = config.hyphae_avoidance_distance_sq() * 4.0;
        let collision_check_dist_sq = config.hyphae_avoidance_distance_sq();
        let density_map_size = density_map.size();
        let min_b = 1.0;
        let max_b = (grid_size as f32 - 2.0).max(min_b);

        let mut new_hyphae: Vec<Hypha> = Vec::new();
        let mut energy_transfers: Vec<(usize, usize, f32)> = Vec::new();

        for (idx, h) in hyphae.iter_mut().enumerate() {
            if !h.alive {
                continue;
            }
            let traits = config.species_traits(h.species);

            if config.record_graph && h.node.is_none() {
                h.node = Some(graph.add_node(h.x, h.y, frame, h.species));
            }

            h.prev_x = h.x;
            h.prev_y = h.y;

            let (mut gx, mut gy) = nutrient_gradient(nutrients, h.x, h.y, grid_size);

            // Network Intelligence: Blend memory gradient into growth direction
            if config.memory_enabled && config.memory_influence > 0.0 {
                let (mx, my) = memory_gradient(nutrient_memory, h.x, h.y, grid_size);
                let mem_mag = (mx * mx + my * my).sqrt();
                if mem_mag > 0.01 {
                    // Blend memory gradient with nutrient gradient
                    let influence = config.memory_influence;
                    gx = gx * (1.0 - influence) + mx * influence;
                    gy = gy * (1.0 - influence) + my * influence;
                }
            }

            // Network Intelligence: Signal influence on growth direction
            if config.signal_propagation_enabled && h.signal_received > 0.1 {
                // Signals can bias growth toward remembered nutrient locations
                if let Some((mem_x, mem_y)) = h.last_nutrient_location {
                    let dx = mem_x - h.x;
                    let dy = mem_y - h.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > 1.0 {
                        let signal_strength = h.signal_received.min(1.0) * 0.3;
                        gx += (dx / dist) * signal_strength;
                        gy += (dy / dist) * signal_strength;
                    }
                }
            }

            // Zone avoidance: detect nearby toxic/competitor zones and steer away
            if config.zones_enabled && in_bounds(h.x, h.y, grid_size) {
                let xi = h.x as isize;
                let yi = h.y as isize;
                let limit = grid_size as isize - 1;
                for dx in -2isize..=2 {
                    for dy in -2isize..=2 {
                        let check_x = (xi + dx).clamp(0, limit) as usize;
                        let check_y = (yi + dy).clamp(0, limit) as usize;
                        let check_zone = &zones[(check_x, check_y)];
                        if !matches!(check_zone.zone_type, ZoneType::Toxic | ZoneType::Competitor) {
                            continue;
                        }
                        let dist = ((dx * dx + dy * dy) as f32).sqrt();
                        if dist > 0.1 {
                            // Repulsion from zone (steer away)
                            let repulsion_strength = check_zone.intensity / (dist * dist + 0.1);
                            gx -= (dx as f32 / dist) * repulsion_strength * 0.3;
                            gy -= (dy as f32 / dist) * repulsion_strength * 0.3;
                        }
                    }
                }
            }

            let grad_mag = (gx * gx + gy * gy).sqrt();
            let steering = config.gradient_steering_strength * traits.chemotaxis;
            // Only apply gradient steering if gradient is significant (avoid noise from small gradients)
            const MIN_GRADIENT_MAG: f32 = 0.08;
            if grad_mag > MIN_GRADIENT_MAG {
                // Add tropism global bias only when gradient is weak (subtle drift)
                if grad_mag < 0.15 {
                    gx += config.tropism_angle.cos() * config.tropism_strength;
                    gy += config.tropism_angle.sin() * config.tropism_strength;
                    let new_grad_mag = (gx * gx + gy * gy).sqrt();
                    if new_grad_mag > MIN_GRADIENT_MAG {
                        let grad_angle = gy.atan2(gx);
                        h.angle += (grad_angle - h.angle) * steering;
                    }
                } else {
                    let grad_angle = gy.atan2(gx);
                    h.angle += (grad_angle - h.angle) * steering;
                }
            }
            // Apply random wander - symmetric, slightly stronger when the gradient is weak
            let wander_boost = if grad_mag < MIN_GRADIENT_MAG {
                1.5
            } else {
                1.0
            };
            if config.angle_wander_range > 0.0 {
                h.angle += rng.gen_range(-config.angle_wander_range..config.angle_wander_range)
                    * wander_boost;
            }

            // Combined neighbor density and collision check in single iteration
            let mut neighbor_count = 0.0f32;
            let mut too_close = false;
            let bx = SpatialHash::coord(h.x);
            let by = SpatialHash::coord(h.y);
            let new_x = h.x + h.angle.cos() * config.step_size;
            let new_y = h.y + h.angle.sin() * config.step_size;

            'neighbors: for cx in (bx - 1)..=(bx + 1) {
                for cy in (by - 1)..=(by + 1) {
                    for &other_idx in spatial.bucket(cx, cy) {
                        let other_idx = other_idx as usize;
                        if other_idx == idx {
                            continue;
                        }
                        let other = &snapshot[other_idx];
                        // Density check
                        let dx = h.x - other.x;
                        let dy = h.y - other.y;
                        if dx * dx + dy * dy < density_check_dist_sq {
                            neighbor_count += 1.0;
                        }
                        // Collision check
                        let dx_new = new_x - other.x;
                        let dy_new = new_y - other.y;
                        let dist2_new = dx_new * dx_new + dy_new * dy_new;
                        if dist2_new < collision_check_dist_sq && dist2_new > 0.001 {
                            too_close = true;
                            break 'neighbors;
                        }
                    }
                }
            }
            let density_slow = 1.0 / (1.0 + 0.05 * neighbor_count);

            // Mycelial Density + Self-Inhibition: Check density map for growth inhibition
            let density_inhibition = if config.density_inhibition_enabled && density_map_size > 0 {
                let resolution = config.density_map_resolution as f32;
                let density_x = ((h.x * resolution) as usize).min(density_map_size - 1);
                let density_y = ((h.y * resolution) as usize).min(density_map_size - 1);
                let local_density = density_map[(density_x, density_y)];

                if local_density > config.density_inhibition_threshold {
                    // Calculate inhibition: stronger as density exceeds threshold
                    let excess_density = local_density - config.density_inhibition_threshold;
                    let inhibition_factor = (excess_density / config.density_inhibition_threshold)
                        .min(1.0)
                        * config.density_inhibition_strength;
                    1.0 - inhibition_factor // Reduce growth by inhibition factor
                } else {
                    1.0 // No inhibition below threshold
                }
            } else {
                1.0
            };

            // Network Intelligence: Strength affects growth rate
            let strength_multiplier = if config.adaptive_growth_enabled {
                h.strength
            } else {
                1.0
            };

            // Soil moisture and light where the tip stands
            let on_grid = in_bounds(h.x, h.y, grid_size);
            let cell = (h.x as usize, h.y as usize);
            let moisture_growth_multiplier = if config.soil_moisture_enabled && on_grid {
                moisture_growth_factor(soil_moisture[cell], config.moisture_growth_multiplier)
            } else {
                1.0
            };
            let light_growth_multiplier = if config.light_exposure_enabled && on_grid {
                light_growth_factor(light_exposure[cell], config.light_growth_penalty)
            } else {
                1.0
            };

            // Carbon/Nitrogen ratio: growth efficiency based on C:N ratio
            let cn_tolerance = config.cn_ratio_required * config.cn_ratio_tolerance;
            let cn_ratio_multiplier = if h.nitrogen > 0.001 {
                let cn_ratio = h.carbon / h.nitrogen;
                let ratio_diff = (cn_ratio - config.cn_ratio_required).abs();
                if ratio_diff <= cn_tolerance {
                    1.0 // Optimal ratio - full growth
                } else {
                    // Growth slows when ratio is off, but keeps at least 50%
                    let excess = (ratio_diff - cn_tolerance).max(0.0);
                    (1.0 - (excess / (config.cn_ratio_required * 2.0))).max(0.5)
                }
            } else {
                0.7 // Reduced growth if no nitrogen
            };

            if too_close {
                h.angle += rng.gen_range(-0.5..0.5);
            }

            // Apply all growth multipliers
            let final_step_size = config.step_size
                * traits.growth
                * density_slow
                * density_inhibition
                * strength_multiplier
                * weather_growth_multiplier
                * moisture_growth_multiplier
                * light_growth_multiplier
                * cn_ratio_multiplier;
            h.x += h.angle.cos() * final_step_size;
            h.y += h.angle.sin() * final_step_size;

            if in_bounds(h.x, h.y, grid_size) && obstacles[(h.x as usize, h.y as usize)] {
                h.x = h.prev_x;
                h.y = h.prev_y;
                let mut found_clear = false;
                let mut best_angle = h.angle;
                let mut attempts = 0;
                while !found_clear && attempts < 8 {
                    let test_angle = h.angle + (attempts as f32) * std::f32::consts::PI / 4.0;
                    let test_x = h.x + test_angle.cos() * config.step_size;
                    let test_y = h.y + test_angle.sin() * config.step_size;
                    if in_bounds(test_x, test_y, grid_size)
                        && !obstacles[(test_x as usize, test_y as usize)]
                    {
                        best_angle = test_angle;
                        found_clear = true;
                    }
                    attempts += 1;
                }
                if found_clear {
                    h.angle = best_angle + rng.gen_range(-0.2..0.2);
                } else {
                    h.angle += std::f32::consts::PI + rng.gen_range(-0.5..0.5);
                }
                h.angle %= std::f32::consts::TAU;
                if h.angle < 0.0 {
                    h.angle += std::f32::consts::TAU;
                }
                h.x += h.angle.cos() * config.step_size;
                h.y += h.angle.sin() * config.step_size;
            }

            if h.x < 1.0
                || h.x >= grid_size as f32 - 1.0
                || h.y < 1.0
                || h.y >= grid_size as f32 - 1.0
            {
                h.x = h.prev_x;
                h.y = h.prev_y;
                if h.x <= min_b {
                    h.x = min_b;
                    h.angle = std::f32::consts::PI - h.angle;
                } else if h.x >= max_b {
                    h.x = max_b;
                    h.angle = std::f32::consts::PI - h.angle;
                }
                if h.y <= min_b {
                    h.y = min_b;
                    h.angle = -h.angle;
                } else if h.y >= max_b {
                    h.y = max_b;
                    h.angle = -h.angle;
                }
                h.angle += rng.gen_range(-0.15..0.15);
                h.x += h.angle.cos() * config.step_size;
                h.y += h.angle.sin() * config.step_size;
                h.x = h.x.clamp(min_b, max_b);
                h.y = h.y.clamp(min_b, max_b);
            }

            // Turning away from an obstacle or the edge can still end inside an
            // obstacle: wait a step rather than walk in
            if in_bounds(h.x, h.y, grid_size) && obstacles[(h.x as usize, h.y as usize)] {
                h.x = h.prev_x;
                h.y = h.prev_y;
            }

            let xi = h.x as usize;
            let yi = h.y as usize;
            let on_grid = in_bounds(h.x, h.y, grid_size);
            if !on_grid {
                // Only reachable with a non-finite position
                h.alive = false;
                continue;
            }
            let zone = zones[(xi, yi)];

            // Zone effects: toxic zones damage hyphae
            if config.zones_enabled && zone.zone_type == ZoneType::Toxic {
                // Toxic zones damage hyphae (reduce energy)
                let damage = config.toxic_zone_damage_rate * zone.intensity;
                h.energy = (h.energy - damage).max(0.0);
                // Increase senescence in toxic zones
                h.senescence_factor = (h.senescence_factor + damage * 2.0).min(1.0);
            }

            // Consume both sugar (primary) and nitrogen (secondary)
            let mut sugar = nutrients.sugar[(xi, yi)];
            let mut nitrogen = nutrients.nitrogen[(xi, yi)];

            // Soil moisture: higher moisture = better nutrient availability
            let moisture = soil_moisture[(xi, yi)];
            if config.soil_moisture_enabled {
                let nutrient_mult = 1.0 - config.moisture_nutrient_multiplier * (1.0 - moisture);
                sugar *= nutrient_mult.max(0.0);
                nitrogen *= nutrient_mult.max(0.0);
            }

            // Competitors consume nutrients before hyphae can
            if config.zones_enabled && zone.zone_type == ZoneType::Competitor {
                let consumption = config.competitor_nutrient_consumption * zone.intensity;
                sugar = (sugar - consumption).max(0.0);
                nitrogen = (nitrogen - consumption * 0.7).max(0.0);
            }

            // Consume nutrients and store carbon/nitrogen separately
            let total_nutrient = sugar + nitrogen * 0.5; // Nitrogen is less energy-dense
            if total_nutrient > 0.001 {
                let absorbed = total_nutrient.min(config.nutrient_decay * traits.uptake);

                // Consume proportionally from both types and store separately
                let sugar_absorb = if sugar > 0.0 {
                    (absorbed * sugar / total_nutrient).min(sugar)
                } else {
                    0.0
                };
                let nitrogen_absorb = if nitrogen > 0.0 {
                    (absorbed * nitrogen * 0.5 / total_nutrient).min(nitrogen)
                } else {
                    0.0
                };

                // Store carbon and nitrogen in hypha
                h.carbon = (h.carbon + sugar_absorb).min(1.0);
                h.nitrogen = (h.nitrogen + nitrogen_absorb).min(1.0);

                // Convert stored nutrients to energy based on C:N ratio
                let cn_ratio = if h.nitrogen > 0.001 {
                    h.carbon / h.nitrogen
                } else {
                    1000.0 // Very high ratio if no nitrogen
                };
                let ratio_diff = (cn_ratio - config.cn_ratio_required).abs();
                let efficiency = if ratio_diff <= cn_tolerance {
                    1.0 // Optimal ratio
                } else {
                    // Efficiency decreases as ratio deviates from optimal
                    let excess = (ratio_diff - cn_tolerance).max(0.0);
                    (1.0 - (excess / (config.cn_ratio_required * 2.0))).max(0.3)
                };

                // Convert nutrients to energy with efficiency penalty for poor ratios
                h.energy = (h.energy + absorbed * efficiency).min(1.0);

                // Consume nutrients from grid
                nutrients.sugar[(xi, yi)] -= sugar_absorb;
                nutrients.nitrogen[(xi, yi)] -= nitrogen_absorb;

                // Network Intelligence: Update memory when nutrients are found
                if config.memory_enabled && absorbed > 0.001 {
                    let memory = &mut nutrient_memory[(xi, yi)];
                    *memory = (*memory + absorbed * config.memory_update_strength).min(1.0);
                    h.last_nutrient_location = Some((h.x, h.y));

                    // Adaptive Growth: Strengthen hypha when it finds nutrients
                    if config.adaptive_growth_enabled {
                        h.strength = (h.strength + absorbed * 0.1).min(1.0);
                    }

                    // Trigger signal propagation if nutrient discovery is significant
                    if config.signal_propagation_enabled
                        && total_nutrient > config.signal_trigger_nutrient_threshold
                    {
                        h.signal_received = 1.0; // Trigger signal at this hypha
                    }
                }
            }

            // Metabolism: a hungrier species keeps less of its energy each step
            h.energy *= 1.0 - (1.0 - energy_decay_rate) * traits.metabolism;
            h.age += 0.01;
            if h.energy < config.min_energy_to_live {
                h.alive = false;
                continue;
            }

            // Distance to the parent, if it was alive when the step began
            let parent = h
                .parent
                .and_then(|p| snapshot.get(p).map(|s| (p, s)))
                .filter(|(_, s)| s.alive)
                .map(|(p, s)| {
                    let dist = ((h.x - s.x).powi(2) + (h.y - s.y).powi(2)).sqrt();
                    (p, s.energy, dist)
                });

            // Hyphal Senescence & Death: Biological aging and death system
            // Only apply to hyphae that are old enough to have established connections
            if let Some(support) = support
                .as_ref()
                .filter(|_| h.age >= config.senescence_min_age)
            {
                // Distance from the main network: its centre, the nearest linked tip, or the parent
                let (center_x, center_y) = network_centers
                    .get(h.species as usize)
                    .copied()
                    .unwrap_or(network_centers[0]);
                let mut min_distance_to_network =
                    ((h.x - center_x).powi(2) + (h.y - center_y).powi(2)).sqrt();
                min_distance_to_network =
                    min_distance_to_network.min(support.nearest_sq[idx].sqrt());
                if let Some((_, _, dist)) = parent {
                    min_distance_to_network = min_distance_to_network.min(dist);
                }

                let mut death_probability = config.senescence_base_probability;

                // Factor 1: Low nutrient flow increases death probability
                // Only apply if hypha has connections (otherwise it's too early to judge)
                let nutrient_flow = support.flow[idx];
                if support.linked[idx] && nutrient_flow < config.senescence_nutrient_flow_threshold
                {
                    let flow_factor =
                        1.0 - (nutrient_flow / config.senescence_nutrient_flow_threshold);
                    death_probability += flow_factor * 0.0002; // 0.02% max
                }

                // Factor 2: Distance from main network increases death probability
                if min_distance_to_network > config.senescence_distance_threshold {
                    let distance_factor = ((min_distance_to_network
                        - config.senescence_distance_threshold)
                        / config.senescence_unsupported_collapse_distance)
                        .min(1.0);
                    death_probability += distance_factor * 0.0001; // 0.01% max

                    // Collapse unsupported branches (beyond threshold distance)
                    if min_distance_to_network > config.senescence_unsupported_collapse_distance {
                        death_probability += 0.002; // 0.2% chance
                    }
                }

                // Factor 3: Weather extremes (too hot or too cold)
                death_probability += weather_death_probability;

                // Update senescence factor (accumulates over time, but slower)
                h.senescence_factor = (h.senescence_factor + death_probability * 5.0).min(1.0);

                // Apply death probability
                if rng.gen::<f32>() < death_probability {
                    h.alive = false;
                    continue;
                }
            }

            // Share energy with a nearby parent
            if let Some((parent_idx, parent_energy, dist)) = parent {
                let max_dist = 6.0f32;
                if dist < max_dist {
                    let transfer_rate = 0.002 * (1.0 - dist / max_dist).max(0.0);
                    let wanted = (h.energy - parent_energy) * 0.5;
                    let transfer = (wanted * transfer_rate).clamp(-0.01, 0.01);
                    if transfer.abs() > 0.0 {
                        energy_transfers.push((idx, parent_idx, transfer));
                    }
                }
            }

            // Performance: Growth limits - stop branching after threshold
            let can_branch = config.max_hyphae_branching_threshold == 0
                || alive_at_start + new_hyphae.len() < config.max_hyphae_branching_threshold;

            if can_branch {
                let age_branch_boost = (1.0 + h.age * 0.05).min(2.0);

                // Soil moisture: higher moisture = more branching
                let moisture_branch_mult = if config.soil_moisture_enabled {
                    (1.0 - config.moisture_branching_multiplier * (1.0 - moisture)).max(0.0)
                } else {
                    1.0
                };

                let base_branch_prob = config.branch_prob * traits.branching;
                let branch_prob = base_branch_prob
                    * age_branch_boost
                    * weather_growth_multiplier
                    * moisture_branch_mult;

                // Ensure minimum branching probability even in bad weather
                // This prevents complete stagnation while still allowing weather effects
                let branch_prob = branch_prob.max(base_branch_prob * 0.3); // At least 30% of base

                if rng.gen::<f32>() < branch_prob {
                    // Give new branch a small initial offset to prevent immediate fusion
                    // Offset in the direction of the branch angle
                    let branch_angle = h.angle + rng.gen_range(-1.2..1.2);
                    let offset_distance = 1.5; // More than fusion_distance of 1.0
                    let mut offset_x =
                        (h.x + branch_angle.cos() * offset_distance).clamp(min_b, max_b);
                    let mut offset_y =
                        (h.y + branch_angle.sin() * offset_distance).clamp(min_b, max_b);
                    // A branch cannot start inside an obstacle: it leaves from the parent instead
                    if obstacles.get(offset_x as usize, offset_y as usize) == Some(&true) {
                        offset_x = h.x;
                        offset_y = h.y;
                    }

                    if config.record_segments {
                        segments.push_back(Segment {
                            from: Vec2::new(h.x * config.cell_size, h.y * config.cell_size),
                            to: Vec2::new(offset_x * config.cell_size, offset_y * config.cell_size),
                            born: frame,
                            species: h.species,
                        });
                    }

                    // Parent and child both continue from a node at the branch point
                    let node = config.record_graph.then(|| flush_tip(graph, h, frame));

                    h.energy *= 0.5;
                    h.carbon *= 0.5; // Share nutrients with branch
                    h.nitrogen *= 0.5;
                    new_hyphae.push(Hypha {
                        prev_x: h.x, // Previous position is parent position
                        prev_y: h.y,
                        energy: h.energy,
                        parent: Some(idx),
                        strength: h.strength * 0.8, // Branches start slightly weaker
                        last_nutrient_location: h.last_nutrient_location,
                        senescence_factor: h.senescence_factor * 0.5, // Inherit some senescence
                        carbon: h.carbon,
                        nitrogen: h.nitrogen,
                        node,
                        ..Hypha::new(offset_x, offset_y, branch_angle, h.species)
                    });
                }
            }

            if config.record_segments {
                segments.push_back(Segment {
                    from: Vec2::new(h.prev_x * config.cell_size, h.prev_y * config.cell_size),
                    to: Vec2::new(h.x * config.cell_size, h.y * config.cell_size),
                    born: frame,
                    species: h.species,
                });
            }

            // Lay down a graph node once the tip has travelled far enough from the last one
            if config.record_graph {
                let travelled_sq = h
                    .node
                    .and_then(|n| graph.nodes.get(n as usize))
                    .map(|n| (n.x - h.x).powi(2) + (n.y - h.y).powi(2));
                let spacing = config.graph_node_spacing;
                if travelled_sq.is_none_or(|d| d >= spacing * spacing) {
                    flush_tip(graph, h, frame);
                }
            }
        }

        // Parent and child level out their energy
        for (from, to, amount) in energy_transfers {
            let Some((child, parent)) = pair_mut(hyphae, from, to) else {
                continue;
            };
            child.energy = (child.energy - amount).clamp(0.0, 1.0);
            parent.energy = (parent.energy + amount).clamp(0.0, 1.0);

            // Pressure-based nutrient flow: share nutrients with parent
            if config.pressure_flow_enabled {
                let carbon_share = (child.carbon - parent.carbon) * 0.05; // Small transfer
                child.carbon = (child.carbon - carbon_share).clamp(0.0, 1.0);
                parent.carbon = (parent.carbon + carbon_share).clamp(0.0, 1.0);

                let nitrogen_share = (child.nitrogen - parent.nitrogen) * 0.05; // Small transfer
                child.nitrogen = (child.nitrogen - nitrogen_share).clamp(0.0, 1.0);
                parent.nitrogen = (parent.nitrogen + nitrogen_share).clamp(0.0, 1.0);
            }
        }

        hyphae.extend(new_hyphae);

        // Fusion, anastomosis, and fruit bodies look tips up where they are now
        spatial.rebuild(hyphae);
    }
}
