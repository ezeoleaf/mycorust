//! Tube networks: the mycelium merged into a graph between the towns, the
//! flow-driven thinning of Tero et al., and the measures their paper compares.

use std::collections::HashMap;

use rand::Rng;

use super::Scenario;
use crate::graph::{distances, MyceliumGraph};

/// Distance between the nodes the mycelium lays down, in grid cells.
pub(super) const NODE_SPACING: f32 = 2.0;
/// Side of the lattice cells the mycelium is merged onto. Trails through the
/// same cell become one node, which joins trails that crossed without their
/// tips ever meeting.
const LATTICE: f32 = NODE_SPACING;
/// How close a tip must come to a town to have found it, in grid cells.
pub(super) const TIP_REACH: f32 = 2.0;
/// A tip that found a town left a node no more than one spacing further away.
const NODE_REACH: f32 = TIP_REACH + NODE_SPACING;

/// The spanning tree may cross this much water in one link, in grid cells.
pub(super) const WIDEST_CROSSING: f32 = 4.0;
/// Extra effort of pushing flow over the highest ground, as a multiple of the length.
const RELIEF_EFFORT: f32 = 2.0;
/// Conductance never falls below this, so the pressures stay solvable.
const THINNEST: f32 = 1e-6;
/// Tubes this much thinner than the thickest one are removed.
const PRUNE_BELOW: f32 = 1e-3;
/// Iterations between rounds of removing tubes.
const PRUNE_EVERY: usize = 10;
/// The network has settled once this many iterations pass without a removal.
const SETTLE_AFTER: usize = 400;

/// Parameters of the tube model: each iteration pushes `flow` between two
/// random towns and moves every conductance towards `q^gamma / (1 + q^gamma)`
/// of the flux `q` it carried.
///
/// `flow` is the knob the paper turns. A trickle leaves little more than a
/// tree; a flood keeps the alternative routes open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adaptation {
    pub flow: f32,
    pub gamma: f32,
    /// Fraction of the way a conductance moves each iteration.
    pub rate: f32,
    pub max_iterations: usize,
}

impl Default for Adaptation {
    fn default() -> Self {
        Self {
            flow: 2.0,
            gamma: 1.8,
            rate: 0.05,
            max_iterations: 6000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tube {
    pub a: u32,
    pub b: u32,
    /// Length in grid cells.
    pub length: f32,
    /// Length as the flow feels it: longer over high ground.
    pub effort: f32,
    pub conductance: f32,
}

/// What the paper measures a network by. Lengths are in grid cells.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measures {
    /// Total length of the tubes: what the network costs to build.
    pub length: f32,
    /// Mean length of the shortest route between two towns.
    pub mean_distance: f32,
    /// Chance that every town is still connected after one tube fails, a tube
    /// being as likely to fail as it is long.
    pub fault_tolerance: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TransitNetwork {
    /// Positions in grid cells.
    pub nodes: Vec<(f32, f32)>,
    pub tubes: Vec<Tube>,
    /// Node of each town of the scenario; `None` for a town the mycelium never found.
    pub terminals: Vec<Option<u32>>,
    /// Iterations of [`TransitNetwork::adapt`] run so far.
    pub iterations: usize,
    /// Iterations since a tube was last removed.
    quiet: usize,
    solver: Solver,
}

impl TransitNetwork {
    /// A node on every town and one straight tube per link.
    pub fn between_towns(scenario: &Scenario, links: &[(usize, usize)]) -> Self {
        let mut network = Self {
            nodes: scenario.towns.iter().map(|t| (t.x, t.y)).collect(),
            terminals: (0..scenario.towns.len() as u32).map(Some).collect(),
            ..Self::default()
        };
        for &(a, b) in links {
            network.add_tube(a as u32, b as u32, 0.0);
        }
        network
    }

    /// Today's railways, as straight links between the towns.
    pub fn railways(scenario: &Scenario) -> Self {
        Self::between_towns(scenario, &scenario.rail)
    }

    /// The shortest set of straight links that joins every town without a long
    /// water crossing: the cheapest network there could be, and the most fragile.
    pub fn spanning_tree(scenario: &Scenario) -> Self {
        const AFLOAT: f32 = 1e6;
        let cost = |a: usize, b: usize| {
            let crossing = scenario.water_between(a, b) > WIDEST_CROSSING;
            scenario.distance(a, b) + if crossing { AFLOAT } else { 0.0 }
        };

        // Prim's algorithm: grow the tree from the home town by its cheapest link out
        let count = scenario.towns.len();
        let mut joined = vec![false; count];
        let mut nearest: Vec<(f32, usize)> = (0..count)
            .map(|t| (cost(scenario.home, t), scenario.home))
            .collect();
        joined[scenario.home] = true;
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
        Self::between_towns(scenario, &links)
    }

    /// Everything the mycelium explored that hangs together with the home
    /// town, as tubes of equal conductance.
    pub fn from_mycelium(graph: &MyceliumGraph, scenario: &Scenario) -> Self {
        // One node per lattice cell the mycelium passed through, in the middle of its trails there
        let mut cells: HashMap<(i32, i32), u32> = HashMap::new();
        let mut sums: Vec<(f32, f32, f32)> = Vec::new();
        let node_of: Vec<u32> = graph
            .nodes
            .iter()
            .map(|n| {
                let cell = ((n.x / LATTICE) as i32, (n.y / LATTICE) as i32);
                let id = *cells.entry(cell).or_insert_with(|| {
                    sums.push((0.0, 0.0, 0.0));
                    (sums.len() - 1) as u32
                });
                let sum = &mut sums[id as usize];
                sum.0 += n.x;
                sum.1 += n.y;
                sum.2 += 1.0;
                id
            })
            .collect();
        let mut nodes: Vec<(f32, f32)> = sums.iter().map(|s| (s.0 / s.2, s.1 / s.2)).collect();

        // A town takes over the nearest node within reach
        let mut terminals = vec![None; scenario.towns.len()];
        for (town, terminal) in scenario.towns.iter().zip(&mut terminals) {
            let nearest = nodes
                .iter()
                .map(|n| (n.0 - town.x).powi(2) + (n.1 - town.y).powi(2))
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((node, _)) = nearest.filter(|(_, d)| *d <= NODE_REACH * NODE_REACH) {
                nodes[node] = (town.x, town.y);
                *terminal = Some(node as u32);
            }
        }

        let mut links: Vec<(u32, u32)> = graph
            .edges
            .iter()
            .map(|e| (node_of[e.a as usize], node_of[e.b as usize]))
            .filter(|(a, b)| a != b)
            .map(|(a, b)| (a.min(b), a.max(b)))
            .collect();
        links.sort_unstable();
        links.dedup();

        let mut network = Self {
            nodes,
            terminals,
            ..Self::default()
        };
        for (a, b) in links {
            let (ax, ay) = network.nodes[a as usize];
            let (bx, by) = network.nodes[b as usize];
            let middle = (((ax + bx) * 0.5) as usize, ((ay + by) * 0.5) as usize);
            let relief = scenario.relief.get(middle.0, middle.1).copied();
            network.add_tube(a, b, relief.unwrap_or(0.0));
        }
        network.keep_part_of(scenario.home);
        network.strip_dead_ends();
        network
    }

    fn add_tube(&mut self, a: u32, b: u32, relief: f32) {
        let (ax, ay) = self.nodes[a as usize];
        let (bx, by) = self.nodes[b as usize];
        let length = ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt().max(0.01);
        self.tubes.push(Tube {
            a,
            b,
            length,
            effort: length * (1.0 + RELIEF_EFFORT * relief),
            conductance: 1.0,
        });
    }

    /// Conductance of the thickest tube.
    pub fn strongest(&self) -> f32 {
        self.tubes.iter().map(|t| t.conductance).fold(0.0, f32::max)
    }

    /// Towns that are part of the network.
    pub fn towns_connected(&self) -> usize {
        self.terminals.iter().flatten().count()
    }

    /// Whether [`TransitNetwork::adapt`] has nothing left to do.
    pub fn is_settled(&self, model: &Adaptation) -> bool {
        self.quiet >= SETTLE_AFTER
            || self.iterations >= model.max_iterations
            || self.tubes.is_empty()
            || self.towns_connected() < 2
    }

    /// Run up to `iterations` rounds of the tube model. Returns whether the
    /// network has settled.
    pub fn adapt<R: Rng>(&mut self, rng: &mut R, model: &Adaptation, iterations: usize) -> bool {
        let towns: Vec<u32> = self.terminals.iter().flatten().copied().collect();
        for _ in 0..iterations {
            if self.is_settled(model) {
                break;
            }
            self.iterations += 1;
            self.quiet += 1;

            // Flow between two different towns
            let from = rng.gen_range(0..towns.len());
            let mut to = rng.gen_range(0..towns.len() - 1);
            if to >= from {
                to += 1;
            }
            let (source, sink) = (towns[from], towns[to]);
            if source != sink {
                self.solver
                    .solve(&self.tubes, self.nodes.len(), source, sink, model.flow);
                let pressure = &self.solver.pressure;
                for tube in &mut self.tubes {
                    let drop = pressure[tube.a as usize] - pressure[tube.b as usize];
                    let flux = (tube.conductance as f64 / tube.effort as f64 * drop).abs();
                    let pull = flux.powf(model.gamma as f64);
                    let target = (pull / (1.0 + pull)) as f32;
                    tube.conductance += model.rate * (target - tube.conductance);
                    tube.conductance = tube.conductance.max(THINNEST);
                }
            }

            if self.iterations.is_multiple_of(PRUNE_EVERY) && self.prune() {
                self.quiet = 0;
            }
        }
        self.is_settled(model)
    }

    /// Remove the tubes that have withered, and whatever only they held on.
    fn prune(&mut self) -> bool {
        let cut = self.strongest() * PRUNE_BELOW;
        if self.tubes.iter().all(|t| t.conductance >= cut) {
            return false;
        }
        let mut sets = DisjointSets::new(self.nodes.len());
        for tube in self.tubes.iter().filter(|t| t.conductance >= cut) {
            sets.union(tube.a, tube.b);
        }

        // A withered tube stays while it is all that holds two parts together
        let mut withered: Vec<usize> = (0..self.tubes.len())
            .filter(|&i| self.tubes[i].conductance < cut)
            .collect();
        withered.sort_by(|&a, &b| {
            self.tubes[b]
                .conductance
                .total_cmp(&self.tubes[a].conductance)
        });
        let mut keep = vec![true; self.tubes.len()];
        for i in withered {
            keep[i] = sets.union(self.tubes[i].a, self.tubes[i].b);
        }

        let before = self.tubes.len();
        self.retain_tubes(&keep);
        self.strip_dead_ends();
        self.tubes.len() < before
    }

    /// Drop everything that is not connected to the town `home`.
    fn keep_part_of(&mut self, home: usize) {
        let mut sets = DisjointSets::new(self.nodes.len());
        for tube in &self.tubes {
            sets.union(tube.a, tube.b);
        }
        let root = self.terminals[home].map(|node| sets.find(node));
        for terminal in &mut self.terminals {
            *terminal = terminal.filter(|&node| Some(sets.find(node)) == root);
        }
        let keep: Vec<bool> = self
            .tubes
            .iter()
            .map(|t| Some(sets.find(t.a)) == root)
            .collect();
        self.retain_tubes(&keep);
    }

    /// Remove the branches that end anywhere but at a town.
    fn strip_dead_ends(&mut self) {
        let incident = self.incident();
        let mut is_town = vec![false; self.nodes.len()];
        for &node in self.terminals.iter().flatten() {
            is_town[node as usize] = true;
        }
        let mut degree: Vec<usize> = incident.iter().map(Vec::len).collect();
        let mut keep = vec![true; self.tubes.len()];
        let mut ends: Vec<usize> = (0..self.nodes.len())
            .filter(|&n| degree[n] == 1 && !is_town[n])
            .collect();
        while let Some(node) = ends.pop() {
            for &(other, tube) in &incident[node] {
                let (other, tube) = (other as usize, tube as usize);
                if !keep[tube] {
                    continue;
                }
                keep[tube] = false;
                degree[other] -= 1;
                if degree[other] == 1 && !is_town[other] {
                    ends.push(other);
                }
            }
        }
        self.retain_tubes(&keep);
    }

    /// Keep the marked tubes and renumber the nodes that are still in use.
    fn retain_tubes(&mut self, keep: &[bool]) {
        let mut index = 0;
        self.tubes.retain(|_| {
            index += 1;
            keep[index - 1]
        });

        let mut used = vec![false; self.nodes.len()];
        for tube in &self.tubes {
            used[tube.a as usize] = true;
            used[tube.b as usize] = true;
        }
        for &node in self.terminals.iter().flatten() {
            used[node as usize] = true;
        }
        let mut renumbered = vec![u32::MAX; self.nodes.len()];
        let mut next = 0;
        for node in 0..self.nodes.len() {
            if used[node] {
                renumbered[node] = next as u32;
                self.nodes[next] = self.nodes[node];
                next += 1;
            }
        }
        self.nodes.truncate(next);
        for tube in &mut self.tubes {
            tube.a = renumbered[tube.a as usize];
            tube.b = renumbered[tube.b as usize];
        }
        for node in self.terminals.iter_mut().flatten() {
            *node = renumbered[*node as usize];
        }
    }

    /// For every node, the `(neighbour, tube)` pairs that meet there.
    fn incident(&self) -> Vec<Vec<(u32, u32)>> {
        let mut incident = vec![Vec::new(); self.nodes.len()];
        for (i, tube) in self.tubes.iter().enumerate() {
            incident[tube.a as usize].push((tube.b, i as u32));
            incident[tube.b as usize].push((tube.a, i as u32));
        }
        incident
    }

    pub fn measures(&self) -> Measures {
        let length: f32 = self.tubes.iter().map(|t| t.length).sum();

        let mut adjacency = vec![Vec::new(); self.nodes.len()];
        for tube in &self.tubes {
            adjacency[tube.a as usize].push((tube.b as usize, tube.length));
            adjacency[tube.b as usize].push((tube.a as usize, tube.length));
        }
        let towns: Vec<usize> = self
            .terminals
            .iter()
            .flatten()
            .map(|&n| n as usize)
            .collect();
        let mut total = 0.0f64;
        let mut pairs = 0u32;
        for (i, &from) in towns.iter().enumerate() {
            let distance = distances(&adjacency, from);
            for &to in &towns[i + 1..] {
                if distance[to].is_finite() {
                    total += distance[to] as f64;
                    pairs += 1;
                }
            }
        }

        Measures {
            length,
            mean_distance: if pairs > 0 {
                (total / pairs as f64) as f32
            } else {
                0.0
            },
            fault_tolerance: if length > 0.0 {
                (1.0 - self.severing_length() / length).max(0.0)
            } else {
                0.0
            },
        }
    }

    /// Total length of the tubes whose loss would cut a town off from another:
    /// the bridges of the network with towns on both sides.
    fn severing_length(&self) -> f32 {
        const UNSEEN: u32 = u32::MAX;
        let incident = self.incident();
        let mut towns_below = vec![0u32; self.nodes.len()];
        for &node in self.terminals.iter().flatten() {
            towns_below[node as usize] += 1;
        }
        let towns: u32 = towns_below.iter().sum();
        let mut order = vec![UNSEEN; self.nodes.len()];
        let mut low = vec![0u32; self.nodes.len()];
        let mut visited = 0;
        let mut severing = 0.0;

        for root in 0..self.nodes.len() {
            if order[root] != UNSEEN {
                continue;
            }
            order[root] = visited;
            low[root] = visited;
            visited += 1;
            // Depth-first walk: (node, tube it was entered by, next neighbour to try)
            let mut walk = vec![(root, UNSEEN, 0usize)];
            while let Some(&mut (node, entered_by, ref mut at)) = walk.last_mut() {
                if let Some(&(other, tube)) = incident[node].get(*at) {
                    *at += 1;
                    let other = other as usize;
                    if tube == entered_by {
                        continue;
                    }
                    if order[other] == UNSEEN {
                        order[other] = visited;
                        low[other] = visited;
                        visited += 1;
                        walk.push((other, tube, 0));
                    } else {
                        low[node] = low[node].min(order[other]);
                    }
                    continue;
                }
                walk.pop();
                let Some(&(parent, _, _)) = walk.last() else {
                    continue;
                };
                low[parent] = low[parent].min(low[node]);
                towns_below[parent] += towns_below[node];
                // Nothing below `node` reaches back above the tube it was entered by
                if low[node] > order[parent] && towns_below[node] > 0 && towns_below[node] < towns {
                    severing += self.tubes[entered_by as usize].length;
                }
            }
        }
        severing
    }
}

/// Pressures at the nodes for a flow between two of them (Kirchhoff's law),
/// by conjugate gradients with a diagonal preconditioner.
#[derive(Clone, Debug, Default)]
struct Solver {
    pressure: Vec<f64>,
    residual: Vec<f64>,
    direction: Vec<f64>,
    applied: Vec<f64>,
    /// One over the summed ease of the tubes at each node.
    slack: Vec<f64>,
}

impl Solver {
    const TOLERANCE: f64 = 1e-5;
    const MAX_ROUNDS: usize = 3000;

    fn solve(&mut self, tubes: &[Tube], nodes: usize, source: u32, sink: u32, flow: f32) {
        let ease = |t: &Tube| t.conductance as f64 / t.effort as f64;
        for v in [
            &mut self.pressure,
            &mut self.residual,
            &mut self.direction,
            &mut self.applied,
            &mut self.slack,
        ] {
            v.clear();
            v.resize(nodes, 0.0);
        }
        for tube in tubes {
            self.slack[tube.a as usize] += ease(tube);
            self.slack[tube.b as usize] += ease(tube);
        }
        for slack in &mut self.slack {
            *slack = if *slack > 0.0 { 1.0 / *slack } else { 0.0 };
        }
        let flow = flow as f64;
        self.residual[source as usize] = flow;
        self.residual[sink as usize] = -flow;
        let target = 2.0 * flow * flow * Self::TOLERANCE * Self::TOLERANCE;

        let mut scale = 0.0;
        for i in 0..nodes {
            self.direction[i] = self.residual[i] * self.slack[i];
            scale += self.residual[i] * self.direction[i];
        }
        for _ in 0..Self::MAX_ROUNDS {
            self.applied.fill(0.0);
            for tube in tubes {
                let (a, b) = (tube.a as usize, tube.b as usize);
                let through = ease(tube) * (self.direction[a] - self.direction[b]);
                self.applied[a] += through;
                self.applied[b] -= through;
            }
            let curvature: f64 = (0..nodes)
                .map(|i| self.direction[i] * self.applied[i])
                .sum();
            if curvature <= 0.0 {
                break;
            }
            let step = scale / curvature;
            let mut error = 0.0;
            for i in 0..nodes {
                self.pressure[i] += step * self.direction[i];
                self.residual[i] -= step * self.applied[i];
                error += self.residual[i] * self.residual[i];
            }
            if error <= target {
                break;
            }
            let mut next_scale = 0.0;
            for i in 0..nodes {
                next_scale += self.residual[i] * self.residual[i] * self.slack[i];
            }
            let carry = next_scale / scale;
            for i in 0..nodes {
                self.direction[i] = self.residual[i] * self.slack[i] + carry * self.direction[i];
            }
            scale = next_scale;
        }
    }
}

struct DisjointSets(Vec<u32>);

impl DisjointSets {
    fn new(len: usize) -> Self {
        Self((0..len as u32).collect())
    }

    fn find(&mut self, mut x: u32) -> u32 {
        while self.0[x as usize] != x {
            self.0[x as usize] = self.0[self.0[x as usize] as usize];
            x = self.0[x as usize];
        }
        x
    }

    /// Join the sets of `a` and `b`. Returns whether they were apart.
    fn union(&mut self, a: u32, b: u32) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a as usize] = b;
        a != b
    }
}
