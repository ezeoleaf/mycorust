//! Bottom-up infrastructure: nutrients as demand, obstacles as terrain.

use mycorust_core::{analyze, Simulation, SimulationConfig};
use rand::rngs::StdRng;
use rand::SeedableRng;

fn experiment_config() -> SimulationConfig {
    SimulationConfig {
        grid_size: 80,
        max_hyphae: 500,
        max_hyphae_branching_threshold: 400,
        obstacle_count: 0,
        zones_enabled: false,
        weather_enabled: false,
        initial_hyphae_count: 5,
        record_segments: false,
        record_graph: true,
        ..SimulationConfig::default()
    }
}

fn main() {
    let mut rng = StdRng::seed_from_u64(21);
    let mut sim = Simulation::with_config(&mut rng, experiment_config());
    let n = sim.config.grid_size;

    // Terrain: a river band that roads/hyphae must go around.
    for x in 0..n {
        for y in n / 2 - 3..n / 2 + 3 {
            sim.state.obstacles[(x, y)] = x % 12 != 0; // sparse bridges
        }
    }

    // Demand: three towns.
    sim.state.nutrients.clear();
    sim.state.nutrients.add_patch(12, 12, 8.0, 1.0, 0.4);
    sim.state.nutrients.add_patch(n - 12, 14, 8.0, 1.0, 0.4);
    sim.state.nutrients.add_patch(n / 2, n - 12, 9.0, 1.0, 0.5);

    println!("MycoRust infrastructure");
    println!("Towns = nutrient demand, river = obstacle band with rare bridges");
    sim.step_n(&mut rng, 550);

    let m = analyze(&sim);
    // Roads are the recorded body; drawing trails stay off
    let roads = &sim.state.graph;
    println!(
        "Grown network: {} segments as candidate roads ({:.0} cells of road), {} junctions",
        roads.edges.len(),
        roads.total_length(),
        m.connections
    );
    println!(
        "Fault tolerance: {:.2} mean degree, {} loops, fragmentation={:.3}",
        m.mean_degree,
        m.cycle_count.max(0),
        m.fragmentation
    );
    println!("Resilience score: {:.3}", m.resilience_score());
}
