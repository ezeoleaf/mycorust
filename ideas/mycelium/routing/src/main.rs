//! Fungal network as a routing algorithm.
//!
//! Two nutrient patches are placed at opposite corners. After growth, we
//! compare the mycelium path with the Euclidean straight-line distance.
//!
//! The route follows the recorded mycelium body (`record_graph`), so it also
//! exists where the tips that laid it have since died or fused. The older
//! tip-to-tip measure is printed next to it for comparison.

use mycorust_mycelium::{
    analyze, nearest_hypha, shortest_path_length, EdgeKind, Simulation, SimulationConfig,
};
use rand::rngs::StdRng;
use rand::SeedableRng;

fn experiment_config() -> SimulationConfig {
    SimulationConfig {
        grid_size: 80,
        max_hyphae: 500,
        max_hyphae_branching_threshold: 400,
        obstacle_count: 80,
        zones_enabled: false,
        weather_enabled: false,
        initial_hyphae_count: 3,
        record_segments: false,
        record_graph: true,
        ..SimulationConfig::default()
    }
}

/// Patch radius: a route end further than this from its patch never reached it.
const PATCH_RADIUS: f32 = 7.0;

fn main() {
    let mut rng = StdRng::seed_from_u64(11);
    let mut config = experiment_config();
    config.nutrient_regen_rate = 0.0;
    let size = config.grid_size;
    let mut sim = Simulation::with_config(&mut rng, config);

    sim.state.nutrients.clear();
    let src = (8usize, 8usize);
    let dst = (size - 9, size - 9);
    sim.state
        .nutrients
        .add_patch(src.0, src.1, PATCH_RADIUS, 1.0, 0.6);
    sim.state
        .nutrients
        .add_patch(dst.0, dst.1, PATCH_RADIUS, 1.0, 0.6);

    println!("MycoRust routing");
    println!(
        "Nutrient patches at ({}, {}) and ({}, {})",
        src.0, src.1, dst.0, dst.1
    );
    sim.step_n(&mut rng, 600);

    let metrics = analyze(&sim);
    let graph = &sim.state.graph;
    let (sx, sy) = (src.0 as f32, src.1 as f32);
    let (dx, dy) = (dst.0 as f32, dst.1 as f32);
    let euclidean = (dx - sx).hypot(dy - sy);

    println!(
        "Network: {} hyphae, {} connections, {:.1} extra loops",
        metrics.hyphae_alive, metrics.connections, metrics.cycle_count as f32
    );
    println!(
        "Mycelium body: {} nodes, {} edges, {:.1} total length, {} loops",
        graph.nodes.len(),
        graph.edges.len(),
        graph.total_length(),
        graph.cycle_count()
    );

    // A patch is served only if the body actually grew into it
    let reached = |x: f32, y: f32| {
        graph.nearest_node(x, y).is_some_and(|id| {
            let node = &graph.nodes[id as usize];
            (node.x - x).hypot(node.y - y) <= PATCH_RADIUS
        })
    };

    if reached(sx, sy) && reached(dx, dy) {
        // Separate colonies can share a patch, so the node nearest to a patch
        // centre may sit on a body that never got to the other patch. Route
        // centre to centre instead: each centre is a hub joined to every body
        // node inside its patch.
        let mut routes = graph.clone();
        let mut hub_at = |x: f32, y: f32| {
            let hub = routes.add_node(x, y, sim.state.frame_index, 0);
            for id in 0..hub {
                let node = &routes.nodes[id as usize];
                if (node.x - x).hypot(node.y - y) <= PATCH_RADIUS {
                    routes.add_edge(hub, id, EdgeKind::Growth);
                }
            }
            hub
        };
        let start = hub_at(sx, sy);
        let goal = hub_at(dx, dy);

        match routes.shortest_path(start, goal) {
            Some((path, nodes)) => {
                let stretch = path / euclidean.max(0.001);
                println!("Euclidean distance: {euclidean:.2}");
                println!(
                    "Mycelium path:      {path:.2} (via {} body nodes)",
                    nodes.len() - 2
                );
                println!("Stretch (path/euclid): {stretch:.3}");
                println!("Redundancy (mean degree): {:.2}", metrics.mean_degree);
            }
            None => println!("Network did not connect the two patches."),
        }
    } else {
        println!("Mycelium did not reach one of the patches.");
    }

    // Straight hops between living tips: shorter than the body, and lost once
    // the tips linking the patches die.
    let tip_path = match (nearest_hypha(&sim, sx, sy), nearest_hypha(&sim, dx, dy)) {
        (Some(s), Some(g)) => shortest_path_length(&sim, s, g),
        _ => None,
    };
    match tip_path {
        Some(path) => println!("Live-tip path:      {path:.2}"),
        None => println!("Live-tip path:      none (living tips no longer link the patches)"),
    }
}
