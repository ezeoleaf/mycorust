//! Bottom-up infrastructure: nutrients as demand, obstacles as terrain.
//!
//! With a map (`tokyo`, or a map file such as `maps/island.yaml`), runs that
//! map's transit scenario instead: `mycorust-infrastructure <map> [seed] [flow]`.

use mycorust_mycelium::transit::{Measures, Phase, Scenario, TransitNetwork, TransitRun};
use mycorust_mycelium::{analyze, Simulation, SimulationConfig};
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

/// Let the mycelium find the towns of a map, thin what it explored with
/// `flow` between the towns, and set the result beside the map's railways and
/// its shortest tree.
fn transit(scenario: Scenario, seed: u64, flow: Option<f32>) {
    let mut rng = StdRng::seed_from_u64(seed);
    let km = scenario.km_per_cell;
    let towns = scenario.towns.len();
    let tree = TransitNetwork::spanning_tree(&scenario).measures();
    // A map need not come with railways to compare with
    let rail = (!scenario.rail.is_empty()).then(|| TransitNetwork::railways(&scenario).measures());

    println!("MycoRust infrastructure: {}", scenario.title);
    let mut run = TransitRun::new(scenario, &mut rng);
    if let Some(flow) = flow {
        run.adaptation.flow = flow;
    }
    println!("Seed {}, flow {}", seed, run.adaptation.flow);

    while run.phase() == Phase::Exploring {
        run.step(&mut rng);
    }
    println!(
        "Explored for {} steps: {} of {} towns found",
        run.sim.state.frame_index,
        run.towns_found(),
        towns
    );
    run.finish(&mut rng);
    let Some(network) = &run.network else {
        return;
    };
    println!(
        "Thinned for {} rounds: {} tubes join {} towns",
        network.iterations,
        network.tubes.len(),
        network.towns_connected()
    );

    println!();
    println!(
        "{:14} {:>9}  {:>5}  {:>9}  {:>7}  {:>15}",
        "", "length", "cost", "mean trip", "vs tree", "fault tolerance"
    );
    let row = |label: &str, m: Measures| {
        println!(
            "{:14} {:6.0} km  {:5.2}  {:6.0} km  {:7.2}  {:15.2}",
            label,
            m.length * km,
            m.length / tree.length,
            m.mean_distance * km,
            m.mean_distance / tree.mean_distance,
            m.fault_tolerance
        );
    };
    row("Mycelium", network.measures());
    if let Some(rail) = rail {
        row("Railways", rail);
    }
    row("Shortest tree", tree);
    println!();
    println!("cost and vs tree are multiples of the shortest tree's length and mean trip;");
    println!("fault tolerance is the chance that one broken link leaves every town connected.");
}

fn main() {
    let mut args = std::env::args().skip(1);
    if let Some(name) = args.next() {
        let scenario = Scenario::open(&name).unwrap_or_else(|e| {
            eprintln!("{}", e);
            std::process::exit(2);
        });
        let seed = args.next().and_then(|s| s.parse().ok()).unwrap_or(21);
        let flow = args.next().and_then(|s| s.parse().ok());
        transit(scenario, seed, flow);
        return;
    }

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
