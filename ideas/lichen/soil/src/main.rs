//! From rock to soil: the lichens first, then a mycelium.
//!
//! Nothing that feeds on dead matter can live on bare rock. Lichens can, and
//! what they wear off the rock and leave behind when they die is the first
//! soil; those that keep a cyanobacterium put nitrogen in it as well. Here a
//! boulder is left to the lichens for a while, and then a mycelium of the
//! other engine is planted in the middle of it with nothing to eat but what
//! they made.

use mycorust_lichen::{Community, Config, Partner, Species, Surface};
use mycorust_mycelium::{Simulation, SimulationConfig};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
const SEED: u64 = 1;
/// How long the lichens have the boulder before the mycelium comes.
const AGES: [u32; 5] = [0, 25, 50, 100, 200];
/// Food a mycelium finds in a cell for each unit of soil there, up to a full
/// cell.
const FOOD_IN_SOIL: f32 = 0.1;
/// Hyphal tips planted, and the longest they are watched.
const TIPS: usize = 12;
const STEPS: usize = 20000;

/// What became of a mycelium.
struct Outcome {
    food: f32,
    nitrogen: f32,
    /// The most hyphae alive at once.
    peak: usize,
    /// Steps until the last one died.
    lasted: usize,
}

/// The same boulder after each of some ages under the given lichens.
fn boulders(species: Vec<Species>, ages: &[u32]) -> Vec<Community> {
    let mut rng = StdRng::seed_from_u64(SEED);
    let config = Config {
        species,
        ..Config::default()
    };
    let mut community = Community::new(config, Surface::boulder(SIZE, &mut rng));
    let mut grown = 0;
    let mut snapshots = Vec::new();
    for age in ages {
        community.grow_years((age - grown) as f32, &mut rng);
        grown = *age;
        snapshots.push(community.clone());
    }
    snapshots
}

/// A mycelium planted in the middle of a boulder, living on its soil.
fn mycelium(boulder: &Community) -> Outcome {
    let mut rng = StdRng::seed_from_u64(SEED);
    let config = SimulationConfig {
        grid_size: SIZE,
        initial_hyphae_count: 0,
        obstacle_count: 0,
        zones_enabled: false,
        weather_enabled: false,
        seasonal_cycles_enabled: false,
        soil_moisture_enabled: false,
        fruiting_min_hyphae: usize::MAX,
        shaded_zone_count: 0,
        sunlit_zone_count: 0,
        // Nothing grows back: the soil is all there is.
        nutrient_regen_rate: 0.0,
        record_segments: false,
        ..SimulationConfig::default()
    };
    let mut sim = Simulation::with_config(&mut rng, config);
    sim.state.nutrients.clear();
    for x in 0..SIZE {
        for y in 0..SIZE {
            let at = (x, y);
            // Off the boulder there is nowhere to go.
            sim.state.obstacles[at] = !boulder.surface.rock[at];
            sim.state.nutrients.sugar[at] = (boulder.soil[at] * FOOD_IN_SOIL).min(1.0);
            sim.state.nutrients.nitrogen[at] = (boulder.nitrogen[at] * FOOD_IN_SOIL).min(1.0);
        }
    }
    let rock = boulder.surface.area() as f32;
    let food = sim.state.nutrients.sugar.iter().sum::<f32>();
    let nitrogen = sim.state.nutrients.nitrogen.iter().sum::<f32>();

    let middle = SIZE as f32 / 2.0;
    for tip in 0..TIPS {
        let turn = tip as f32 / TIPS as f32 * std::f32::consts::TAU;
        sim.spawn_hypha_at(&mut rng, middle + turn.cos(), middle + turn.sin());
    }
    let mut outcome = Outcome {
        food: food / rock,
        nitrogen: nitrogen / rock,
        peak: 0,
        lasted: STEPS,
    };
    for step in 0..STEPS {
        sim.step(&mut rng);
        let alive = sim.state.hyphae.iter().filter(|hypha| hypha.alive).count();
        outcome.peak = outcome.peak.max(alive);
        if alive == 0 {
            outcome.lasted = step + 1;
            break;
        }
    }
    outcome
}

fn report(label: &str, outcome: &Outcome) {
    let lasted = if outcome.lasted == STEPS {
        "to the end".to_string()
    } else {
        format!("{} steps", outcome.lasted)
    };
    println!(
        "  {label:<22} {:>6.3} {:>9.4} {:>7} {:>11}",
        outcome.food, outcome.nitrogen, outcome.peak, lasted
    );
}

fn main() {
    println!("From rock to soil\n");
    println!("A mycelium planted in the middle of a boulder the lichens have had for");
    println!("so many years, and watched until it has eaten what there is:\n");
    println!(
        "  {:<22} {:>6} {:>9} {:>7} {:>11}",
        "lichens for", "food", "nitrogen", "hyphae", "lived"
    );
    for (age, boulder) in AGES.iter().zip(boulders(Species::defaults(), &AGES)) {
        report(&format!("{age} years"), &mycelium(&boulder));
    }

    // The same boulder without the one lichen that fixes nitrogen.
    let oldest = AGES[AGES.len() - 1];
    let algal: Vec<Species> = Species::defaults()
        .into_iter()
        .filter(|species| species.partner == Partner::Alga)
        .collect();
    let boulder = &boulders(algal, &[oldest])[0];
    report(&format!("{oldest}, no cyanobacteria"), &mycelium(boulder));

    println!("\nfood and nitrogen: what an average cell of the boulder holds for the mycelium");
    println!("hyphae: the most alive at once");
    println!("lived: steps until the last hypha died, with nothing growing back");
}
