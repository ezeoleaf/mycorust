//! Links between tips: fusion, anastomosis, flow along connections, pruning.

use super::growth::flush_tip;
use super::{pair_mut, Simulation, SimulationState, SpatialHash, SPATIAL_CELL};
use crate::graph::EdgeKind;
use crate::types::Connection;

impl Simulation {
    // Fusion: When hyphae are very close, merge them instead of just connecting
    // This is true biological fusion (anastomosis with merging)
    pub(super) fn fuse_hyphae(&mut self) {
        let config = &self.config;
        if !config.fusion_enabled {
            return;
        }
        let SimulationState {
            hyphae,
            connections,
            connection_set,
            obstacles,
            spatial,
            graph,
            frame_index,
            ..
        } = &mut self.state;
        let fusion_dist_sq = config.fusion_distance * config.fusion_distance;
        let mut fused: Vec<(usize, usize)> = Vec::new(); // (absorbed, into)

        for i in 0..hyphae.len() {
            // Skip fusion if either hypha is too young (just branched)
            // This prevents immediate fusion of newly branched hyphae
            if !hyphae[i].alive || hyphae[i].age < config.fusion_min_age {
                continue;
            }
            let bx = SpatialHash::coord(hyphae[i].x);
            let by = SpatialHash::coord(hyphae[i].y);

            // Check nearby hyphae for fusion
            'search: for cx in (bx - 1)..=(bx + 1) {
                for cy in (by - 1)..=(by + 1) {
                    for &j in spatial.bucket(cx, cy) {
                        let j = j as usize;
                        if j <= i {
                            continue;
                        }
                        let Some((h1, h2)) = pair_mut(hyphae, i, j) else {
                            continue;
                        };
                        if !h2.alive || h2.species != h1.species || h2.age < config.fusion_min_age {
                            continue;
                        }
                        let dx = h1.x - h2.x;
                        let dy = h1.y - h2.y;
                        if dx * dx + dy * dy >= fusion_dist_sq {
                            continue;
                        }

                        // Merge positions (average), unless an obstacle lies between the two
                        let (mid_x, mid_y) = ((h1.x + h2.x) * 0.5, (h1.y + h2.y) * 0.5);
                        if obstacles.get(mid_x as usize, mid_y as usize) != Some(&true) {
                            h1.x = mid_x;
                            h1.y = mid_y;
                        }

                        // Merge strength (take maximum)
                        h1.strength = h1.strength.max(h2.strength);

                        // Transfer energy from j to i, then remove j
                        let energy_transfer = h2.energy * config.fusion_energy_transfer;
                        h1.energy = (h1.energy + energy_transfer).min(1.0);
                        h2.alive = false;
                        fused.push((j, i));

                        // Both trails end in one node at the merged position
                        if config.record_graph {
                            let node = graph.add_node(h1.x, h1.y, *frame_index, h1.species);
                            if let Some(own) = h1.node {
                                graph.add_edge(own, node, EdgeKind::Growth);
                            }
                            if let Some(other) = h2.node {
                                graph.add_edge(other, node, EdgeKind::Fusion);
                            }
                            h1.node = Some(node);
                        }

                        break 'search; // Only fuse with one hypha at a time
                    }
                }
            }
        }

        if fused.is_empty() {
            return;
        }

        // Whatever pointed at an absorbed tip now points at the tip that absorbed it.
        // An absorbing tip is never absorbed itself, so one hop is enough.
        const KEPT: usize = usize::MAX;
        let mut redirect = vec![KEPT; hyphae.len()];
        for &(absorbed, into) in &fused {
            redirect[absorbed] = into;
        }
        let resolve = |idx: usize| match redirect.get(idx) {
            Some(&into) if into != KEPT => into,
            _ => idx,
        };

        for (child, h) in hyphae.iter_mut().enumerate() {
            if let Some(parent) = h.parent {
                let into = resolve(parent);
                if into != parent {
                    h.parent = (into < child).then_some(into);
                }
            }
        }

        connection_set.clear();
        connections.retain_mut(|c| {
            let a = resolve(c.hypha1);
            let b = resolve(c.hypha2);
            if a == b {
                return false;
            }
            c.hypha1 = a.min(b);
            c.hypha2 = a.max(b);
            connection_set.insert((c.hypha1, c.hypha2))
        });

        spatial.rebuild(hyphae);
    }

    // connections - use spatial hash grid to avoid O(n²) check
    pub(super) fn form_connections(&mut self) {
        let config = &self.config;
        let SimulationState {
            hyphae,
            connections,
            connection_set,
            spatial,
            graph,
            frame_index,
            ..
        } = &mut self.state;
        let anastomosis_dist_sq = config.anastomosis_distance_sq();
        // Enough buckets on every side to cover the anastomosis distance
        let reach = ((config.anastomosis_distance / SPATIAL_CELL).ceil() as isize).max(1);
        let mut new_connections: Vec<(usize, usize, f32)> = Vec::new();

        for i in 0..hyphae.len() {
            if !hyphae[i].alive {
                continue;
            }
            let bx = SpatialHash::coord(hyphae[i].x);
            let by = SpatialHash::coord(hyphae[i].y);

            for cx in (bx - reach)..=(bx + reach) {
                for cy in (by - reach)..=(by + reach) {
                    for &j in spatial.bucket(cx, cy) {
                        let j = j as usize;
                        if j <= i {
                            continue; // Only check pairs once (j > i)
                        }
                        let Some((h1, h2)) = pair_mut(hyphae, i, j) else {
                            continue;
                        };
                        if !h2.alive || h2.species != h1.species {
                            continue;
                        }
                        let dx = h1.x - h2.x;
                        let dy = h1.y - h2.y;
                        if dx * dx + dy * dy >= anastomosis_dist_sq {
                            continue;
                        }
                        if !connection_set.insert((i, j)) {
                            continue; // Already linked
                        }
                        connections.push(Connection {
                            hypha1: i,
                            hypha2: j,
                            strength: config.min_connection_strength,
                            signal: 0.0,
                            flow_accumulator: 0.0,
                        });
                        let energy_diff = h1.energy - h2.energy;
                        if energy_diff.abs() > 0.1 {
                            new_connections.push((i, j, energy_diff * 0.1));
                        }

                        if config.record_graph {
                            let a = flush_tip(graph, h1, *frame_index);
                            let b = flush_tip(graph, h2, *frame_index);
                            graph.add_edge(a, b, EdgeKind::Anastomosis);
                        }
                    }
                }
            }
        }

        // Apply energy transfers from new connections
        for (i, j, transfer) in new_connections {
            let Some((h1, h2)) = pair_mut(hyphae, i, j) else {
                continue;
            };
            h1.energy = (h1.energy - transfer).clamp(0.0, 1.0);
            h2.energy = (h2.energy + transfer).clamp(0.0, 1.0);

            // Pressure-based nutrient flow: share nutrients when connecting
            if config.pressure_flow_enabled {
                // Carbon balance
                let carbon_share = (h1.carbon - h2.carbon) * 0.1; // Share 10% of difference
                h1.carbon = (h1.carbon - carbon_share).clamp(0.0, 1.0);
                h2.carbon = (h2.carbon + carbon_share).clamp(0.0, 1.0);

                // Nitrogen balance
                let nitrogen_share = (h1.nitrogen - h2.nitrogen) * 0.1; // Share 10% of difference
                h1.nitrogen = (h1.nitrogen - nitrogen_share).clamp(0.0, 1.0);
                h2.nitrogen = (h2.nitrogen + nitrogen_share).clamp(0.0, 1.0);
            }
        }
    }

    // Resource allocation along connections (diffusive flow)
    // Also handle signal propagation and adaptive growth
    pub(super) fn flow_along_connections(&mut self) {
        let config = &self.config;
        let SimulationState {
            hyphae,
            connections,
            ..
        } = &mut self.state;

        for c in connections.iter_mut() {
            let Some((h1, h2)) = pair_mut(hyphae, c.hypha1, c.hypha2) else {
                continue;
            };
            if !h1.alive || !h2.alive {
                continue;
            }

            // Energy flow (diffusive)
            let diff = h1.energy - h2.energy;
            let base_flow = diff * config.connection_flow_rate;
            // Scale flow by connection strength for adaptive growth
            let flow = (base_flow * c.strength).clamp(-0.02, 0.02);
            h1.energy = (h1.energy - flow).clamp(0.0, 1.0);
            h2.energy = (h2.energy + flow).clamp(0.0, 1.0);

            // Pressure-based nutrient flow: nutrients flow from high to low concentration
            if config.pressure_flow_enabled {
                // Carbon flow (pressure-based: high → low)
                let carbon_diff = h1.carbon - h2.carbon;
                let carbon_flow =
                    (carbon_diff * config.nutrient_flow_rate * c.strength).clamp(-0.01, 0.01);
                h1.carbon = (h1.carbon - carbon_flow).clamp(0.0, 1.0);
                h2.carbon = (h2.carbon + carbon_flow).clamp(0.0, 1.0);

                // Nitrogen flow (pressure-based: high → low)
                let nitrogen_diff = h1.nitrogen - h2.nitrogen;
                let nitrogen_flow =
                    (nitrogen_diff * config.nutrient_flow_rate * c.strength).clamp(-0.01, 0.01);
                h1.nitrogen = (h1.nitrogen - nitrogen_flow).clamp(0.0, 1.0);
                h2.nitrogen = (h2.nitrogen + nitrogen_flow).clamp(0.0, 1.0);
            }

            // Network Intelligence: Track flow for reinforcement learning
            let abs_flow = flow.abs();
            let strength = c.strength;
            c.flow_accumulator += abs_flow;

            // Adaptive Growth: Strengthen connections with high flow
            if config.adaptive_growth_enabled {
                if abs_flow > 0.001 {
                    // Strengthen based on flow
                    c.strength = (c.strength + abs_flow * config.flow_strengthening_rate).min(1.0);
                } else {
                    // Decay strength when no flow
                    c.strength =
                        (c.strength * config.flow_decay_rate).max(config.min_connection_strength);
                }
                c.flow_accumulator *= 0.99; // Decay accumulator
            }

            // Network Intelligence: Signal propagation through connections
            if config.signal_propagation_enabled {
                // Propagate signals from hyphae to connections
                let signal_from_h1 = h1.signal_received * strength;
                let signal_from_h2 = h2.signal_received * strength;
                let new_signal = (signal_from_h1 + signal_from_h2) * 0.5;

                // Propagate signals from connections back to hyphae
                if new_signal > config.signal_strength_threshold {
                    h1.signal_received = (h1.signal_received + new_signal * 0.3).min(1.0);
                    h2.signal_received = (h2.signal_received + new_signal * 0.3).min(1.0);
                }

                // Decay signals on connections
                c.signal = new_signal * config.signal_decay_rate;
            }
        }
    }

    // Network Intelligence: Prune weak connections and branches
    pub(super) fn prune_weak(&mut self) {
        let config = &self.config;
        if !config.adaptive_growth_enabled {
            return;
        }
        let SimulationState {
            hyphae,
            connections,
            connection_set,
            ..
        } = &mut self.state;

        connections.retain(|c| {
            let keep = c.strength >= config.pruning_threshold;
            if !keep {
                connection_set.remove(&(c.hypha1, c.hypha2));
            }
            keep
        });

        // Prune weak hyphae branches (those with very low strength and energy)
        for h in hyphae.iter_mut() {
            if h.alive
                && h.strength < config.pruning_threshold * 0.5
                && h.energy < config.min_energy_to_live * 2.0
            {
                // Weak branch - reduce strength further, may die soon
                h.strength *= 0.9;
                if h.strength < 0.01 {
                    h.alive = false;
                }
            }
        }
    }
}
