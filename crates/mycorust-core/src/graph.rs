//! Persistent mycelium graph.
//!
//! `SimulationState::hyphae` only holds the growing tips, so the body of the
//! network is lost once a tip moves on or dies. With `record_graph` enabled the
//! simulation also lays down a node every `graph_node_spacing` of travel and at
//! every branch, fusion, and anastomosis, which makes the whole mycelium
//! available for path, loop, and length queries.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphNode {
    pub x: f32,
    pub y: f32,
    /// `frame_index` of the step that created the node.
    pub born: u64,
    pub species: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeKind {
    /// A tip growing forward (or branching off).
    Growth,
    /// Two tips merged into one.
    Fusion,
    /// A cross-link between two nearby tips.
    Anastomosis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdge {
    pub a: u32,
    pub b: u32,
    pub kind: EdgeKind,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MyceliumGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

impl MyceliumGraph {
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.edges.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn add_node(&mut self, x: f32, y: f32, born: u64, species: u8) -> u32 {
        self.nodes.push(GraphNode {
            x,
            y,
            born,
            species,
        });
        (self.nodes.len() - 1) as u32
    }

    /// Add an edge. Self-loops are ignored.
    pub fn add_edge(&mut self, a: u32, b: u32, kind: EdgeKind) {
        if a != b {
            self.edges.push(GraphEdge { a, b, kind });
        }
    }

    pub fn edge_length(&self, edge: &GraphEdge) -> f32 {
        let a = &self.nodes[edge.a as usize];
        let b = &self.nodes[edge.b as usize];
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    /// Total length of all edges, in grid units.
    pub fn total_length(&self) -> f32 {
        self.edges.iter().map(|e| self.edge_length(e)).sum()
    }

    /// Node closest to a grid point.
    pub fn nearest_node(&self, x: f32, y: f32) -> Option<u32> {
        let mut best = None;
        let mut best_d = f32::INFINITY;
        for (i, n) in self.nodes.iter().enumerate() {
            let d = (n.x - x).powi(2) + (n.y - y).powi(2);
            if d < best_d {
                best_d = d;
                best = Some(i as u32);
            }
        }
        best
    }

    /// Neighbours of every node with the Euclidean length of the joining edge.
    pub fn adjacency(&self) -> Vec<Vec<(usize, f32)>> {
        let mut adj = vec![Vec::new(); self.nodes.len()];
        for e in &self.edges {
            let w = self.edge_length(e);
            adj[e.a as usize].push((e.b as usize, w));
            adj[e.b as usize].push((e.a as usize, w));
        }
        adj
    }

    /// Shortest route along the mycelium: `(length, nodes from start to goal)`.
    pub fn shortest_path(&self, start: u32, goal: u32) -> Option<(f32, Vec<u32>)> {
        let (length, path) = dijkstra(&self.adjacency(), start as usize, goal as usize)?;
        Some((length, path.into_iter().map(|n| n as u32).collect()))
    }

    /// Number of connected components.
    pub fn component_count(&self) -> usize {
        let mut parent: Vec<u32> = (0..self.nodes.len() as u32).collect();
        fn find(parent: &mut [u32], mut x: u32) -> u32 {
            while parent[x as usize] != x {
                parent[x as usize] = parent[parent[x as usize] as usize];
                x = parent[x as usize];
            }
            x
        }
        let mut components = self.nodes.len();
        for e in &self.edges {
            let ra = find(&mut parent, e.a);
            let rb = find(&mut parent, e.b);
            if ra != rb {
                parent[ra as usize] = rb;
                components -= 1;
            }
        }
        components
    }

    /// Independent loops: `edges - nodes + components`.
    pub fn cycle_count(&self) -> usize {
        (self.edges.len() + self.component_count()).saturating_sub(self.nodes.len())
    }
}

#[derive(PartialEq)]
struct Visit {
    cost: f32,
    node: usize,
}

impl Eq for Visit {}

impl Ord for Visit {
    // Reversed so `BinaryHeap` pops the cheapest node first.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.node.cmp(&self.node))
    }
}

impl PartialOrd for Visit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Dijkstra over an adjacency list: `(cost, nodes from start to goal)`.
pub(crate) fn dijkstra(
    adj: &[Vec<(usize, f32)>],
    start: usize,
    goal: usize,
) -> Option<(f32, Vec<usize>)> {
    let n = adj.len();
    if start >= n || goal >= n {
        return None;
    }
    let mut dist = vec![f32::INFINITY; n];
    let mut prev = vec![usize::MAX; n];
    let mut heap = BinaryHeap::new();
    dist[start] = 0.0;
    heap.push(Visit {
        cost: 0.0,
        node: start,
    });

    while let Some(Visit { cost, node }) = heap.pop() {
        if node == goal {
            let mut path = vec![goal];
            let mut at = goal;
            while at != start {
                at = prev[at];
                path.push(at);
            }
            path.reverse();
            return Some((cost, path));
        }
        if cost > dist[node] {
            continue;
        }
        for &(next, weight) in &adj[node] {
            let next_cost = cost + weight;
            if next_cost < dist[next] {
                dist[next] = next_cost;
                prev[next] = node;
                heap.push(Visit {
                    cost: next_cost,
                    node: next,
                });
            }
        }
    }
    None
}

/// Cost of the cheapest route from `start` to every node; unreachable nodes are infinite.
pub(crate) fn distances(adj: &[Vec<(usize, f32)>], start: usize) -> Vec<f32> {
    let mut dist = vec![f32::INFINITY; adj.len()];
    if start >= adj.len() {
        return dist;
    }
    let mut heap = BinaryHeap::new();
    dist[start] = 0.0;
    heap.push(Visit {
        cost: 0.0,
        node: start,
    });
    while let Some(Visit { cost, node }) = heap.pop() {
        if cost > dist[node] {
            continue;
        }
        for &(next, weight) in &adj[node] {
            let next_cost = cost + weight;
            if next_cost < dist[next] {
                dist[next] = next_cost;
                heap.push(Visit {
                    cost: next_cost,
                    node: next,
                });
            }
        }
    }
    dist
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square_with_tail() -> MyceliumGraph {
        // 0 - 1
        // |   |
        // 3 - 2 - 4      5 (isolated)
        let mut g = MyceliumGraph::default();
        for (x, y) in [
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (3.0, 1.0),
            (9.0, 9.0),
        ] {
            g.add_node(x, y, 0, 0);
        }
        g.add_edge(0, 1, EdgeKind::Growth);
        g.add_edge(1, 2, EdgeKind::Growth);
        g.add_edge(2, 3, EdgeKind::Growth);
        g.add_edge(3, 0, EdgeKind::Anastomosis);
        g.add_edge(2, 4, EdgeKind::Growth);
        g.add_edge(4, 4, EdgeKind::Fusion); // ignored
        g
    }

    #[test]
    fn topology_queries() {
        let g = square_with_tail();
        assert_eq!(g.edges.len(), 5);
        assert_eq!(g.component_count(), 2);
        assert_eq!(g.cycle_count(), 1);
        assert!((g.total_length() - 6.0).abs() < 1e-6);
        assert_eq!(g.nearest_node(2.9, 1.2), Some(4));
    }

    #[test]
    fn shortest_path_follows_edges() {
        let g = square_with_tail();
        let (length, path) = g.shortest_path(0, 4).unwrap();
        assert!((length - 4.0).abs() < 1e-6);
        assert!(path == vec![0, 1, 2, 4] || path == vec![0, 3, 2, 4]);
        assert_eq!(g.shortest_path(0, 0).unwrap().0, 0.0);
        assert!(g.shortest_path(0, 5).is_none());
    }

    #[test]
    fn distances_reach_every_connected_node() {
        let dist = distances(&square_with_tail().adjacency(), 0);
        assert_eq!(&dist[..5], &[0.0, 1.0, 2.0, 1.0, 4.0]);
        assert!(dist[5].is_infinite());
    }
}
