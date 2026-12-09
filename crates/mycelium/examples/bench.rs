//! Seeded timing run of the engine with the default configuration.
//!
//! ```text
//! cargo run --release -p mycorust-mycelium --example bench            # 20000 steps per seed
//! cargo run --release -p mycorust-mycelium --example bench -- 5000    # any other step count
//! ```
//!
//! Prints one line per seed: milliseconds per step, the most trail segments
//! held at once, and where the colony stands at the end. The same seed gives
//! the same colony, so the end state doubles as a check that a change meant
//! to be a pure optimisation did not alter behaviour.

use std::time::Instant;

use mycorust_mycelium::{Simulation, SimulationConfig};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SEEDS: [u64; 8] = [1, 2, 3, 4, 5, 6, 7, 42];

fn main() {
    let steps: usize = match std::env::args().nth(1) {
        Some(arg) => arg.parse().unwrap_or_else(|_| {
            eprintln!("usage: bench [steps]");
            std::process::exit(2);
        }),
        None => 20_000,
    };

    let mut total_ms = 0.0;
    for seed in SEEDS {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut sim = Simulation::with_config(&mut rng, SimulationConfig::default());
        let mut max_segments = 0;

        let started = Instant::now();
        for _ in 0..steps {
            sim.step(&mut rng);
            max_segments = max_segments.max(sim.state.segments.len());
        }
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        total_ms += ms;

        let (hyphae, spores, connections, fruit_bodies, avg_energy, _) = sim.stats();
        println!(
            "seed {seed:>2}: {:.3} ms/step, max segments {max_segments} | \
             {hyphae} hyphae, {connections} connections, {fruit_bodies} fruit bodies, \
             {spores} spores, avg energy {avg_energy:.2}",
            ms / steps as f64
        );
    }
    println!(
        "mean: {:.3} ms/step over {} seeds x {steps} steps",
        total_ms / (SEEDS.len() * steps) as f64,
        SEEDS.len()
    );
}
