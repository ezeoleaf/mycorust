//! Network intelligence benchmark: maze, transport, memory, shock adaptation.
//!
//! Reproducible for a given seed: `mycorust-benchmark [seed]` (default 19).

use mycorust_mycelium::{
    analyze, nearest_hypha, shortest_path_length, EnvironmentalStress, Simulation, SimulationConfig,
};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::time::Instant;

const DEFAULT_SEED: u64 = 19;
const GROW_STEPS: usize = 500;
const SHOCK_STEPS: usize = 150;

fn maze_config() -> SimulationConfig {
    SimulationConfig {
        grid_size: 72,
        max_hyphae: 450,
        max_hyphae_branching_threshold: 360,
        obstacle_count: 0,
        zones_enabled: false,
        weather_enabled: true,
        seasonal_cycles_enabled: false,
        memory_enabled: true,
        initial_hyphae_count: 2,
        record_segments: false,
        ..SimulationConfig::default()
    }
}

fn build_maze(sim: &mut Simulation) {
    let n = sim.config.grid_size;
    sim.state.obstacles.fill(false);
    for x in (0..n).step_by(8) {
        for y in 0..n {
            if y % 10 != 4 {
                sim.state.obstacles[(x, y)] = true;
            }
        }
    }
    sim.state.nutrients.clear();
    sim.state.nutrients.add_patch(4, 4, 5.0, 1.0, 0.5);
    sim.state.nutrients.add_patch(n - 5, n - 5, 5.0, 1.0, 0.5);
}

fn seed_from_args() -> u64 {
    match std::env::args().nth(1) {
        None => DEFAULT_SEED,
        Some(arg) => arg.parse().unwrap_or_else(|_| {
            eprintln!("usage: mycorust-benchmark [seed]  (seed is an unsigned integer)");
            std::process::exit(2);
        }),
    }
}

fn main() {
    let seed = seed_from_args();
    let mut rng = StdRng::seed_from_u64(seed);
    let mut sim = Simulation::with_config(&mut rng, maze_config());
    build_maze(&mut sim);

    println!("MycoRust intelligence benchmark (seed {seed})");
    println!("1. Maze transport");
    let timer = Instant::now();
    sim.step_n(&mut rng, GROW_STEPS);
    let mut stepping = timer.elapsed();
    let n = sim.config.grid_size as f32;
    let start = nearest_hypha(&sim, 4.0, 4.0);
    let goal = nearest_hypha(&sim, n - 5.0, n - 5.0);
    let maze_ok = match (start, goal) {
        (Some(s), Some(g)) => shortest_path_length(&sim, s, g).is_some(),
        _ => false,
    };
    println!("   connected opposite corners: {maze_ok}");

    println!("2. Memory mass after foraging");
    let before_shock = analyze(&sim);
    println!("   memory_mass={:.1}", before_shock.memory_mass);

    println!("3. Shock adaptation");
    sim.apply_stress(EnvironmentalStress::HeatShock);
    let timer = Instant::now();
    sim.step_n(&mut rng, SHOCK_STEPS);
    stepping += timer.elapsed();
    let after = analyze(&sim);
    let adapt = after.resilience_score() / before_shock.resilience_score().max(0.001);
    println!(
        "   resilience {:.3} → {:.3} (ratio {adapt:.3})",
        before_shock.resilience_score(),
        after.resilience_score()
    );

    let score = (maze_ok as u8 as f32) * 0.4
        + (before_shock.memory_mass / 200.0).clamp(0.0, 1.0) * 0.3
        + adapt.clamp(0.0, 1.0) * 0.3;
    println!("Composite score (0–1): {score:.3}");

    // Wall-clock cost; the only line that differs between runs of one seed
    let steps = GROW_STEPS + SHOCK_STEPS;
    println!(
        "Speed: {:.3} ms/step over {steps} steps",
        stepping.as_secs_f64() * 1000.0 / steps as f64
    );
}
