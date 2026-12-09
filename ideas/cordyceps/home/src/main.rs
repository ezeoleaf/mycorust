//! Why not die at home.
//!
//! A fungus that kills an ant has a dead ant to grow from wherever she dies.
//! This one does not leave it at that: it drives her out of the colony's way
//! and up a plant before it kills her. Here the same fungus is given to the
//! same colonies three times over: one that lets the ant die wherever she is,
//! one that drives her off but leaves her on the ground, and one that has her
//! bite a leaf.
//!
//!     cargo run --release -p cordyceps-home [FORESTS]
//!
//! What becomes of a dead ant in the nest and on the ground is put in by hand,
//! from what was seen when dead ants were moved there in the field. So the
//! first table says what those rules add up to, and no more. The second is not
//! decided by hand: how far she walks before she bites.

use mycorust_cordyceps::{Config, Floor, Forest, Strain, CELL};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
const FORESTS: u64 = 16;
const SEED: u64 = 1;
/// Days the colony forages before the fungus comes, which is then in the wet
/// season, and foragers it is given to.
const SETTLE: u32 = 150;
const GIVEN: u32 = 40;
/// Days after which every ant it was given to is dead and no ant that caught
/// it from them can be, and days after which their stalks are ripe and no
/// others can be.
const ALL_DEAD: u32 = 43;
const ALL_RIPE: u32 = 57;
/// Years the forest is watched for, with no spores from elsewhere.
const YEARS: u32 = 10;
/// Steps a driven ant walks before she bites, in the second table.
const WALKS: [u32; 5] = [0, 6, 12, 24, 36];

/// What one strain did in some forests, summed over them.
#[derive(Default)]
struct Outcome {
    at_home: u32,
    on_ground: u32,
    bitten: u32,
    ripe: u32,
    /// Ants that caught it from the dead in the first year.
    caught: u32,
    /// Forests it was still in at the end, and the dead of all those years.
    still: u32,
    dead: u32,
}

fn try_strain(strain: Strain, forests: u64) -> Outcome {
    let mut outcome = Outcome::default();
    for forest in 0..forests {
        let mut rng = StdRng::seed_from_u64(SEED + forest);
        let config = Config {
            strain,
            arrivals_per_year: 0.0,
            ..Config::default()
        };
        let mut forest = Forest::new(config, Floor::forest(SIZE, &mut rng));
        forest.live_days(SETTLE, &mut rng);
        for _ in 0..GIVEN {
            forest.infect(&mut rng);
        }
        forest.live_days(ALL_DEAD, &mut rng);
        outcome.at_home += forest.tally.at_home;
        // A bite at no height at all leaves her on the ground
        let (ground, leaf) = if strain.height > 0.0 {
            (forest.tally.on_ground, forest.tally.bitten)
        } else {
            (forest.tally.bitten, 0)
        };
        outcome.on_ground += ground;
        outcome.bitten += leaf;
        forest.live_days(ALL_RIPE - ALL_DEAD, &mut rng);
        outcome.ripe += forest.tally.fruited;
        forest.live_days(365 - ALL_RIPE, &mut rng);
        outcome.caught += forest.tally.infections - GIVEN;
        forest.live_days((YEARS - 1) * 365, &mut rng);
        let census = forest.census();
        outcome.still += u32::from(census.infected + census.growing + census.fruiting > 0);
        let tally = &forest.tally;
        outcome.dead += tally.at_home + tally.on_ground + tally.bitten;
    }
    outcome
}

fn report(label: &str, outcome: &Outcome, forests: u64) {
    let each = |sum: u32| sum as f32 / forests as f32;
    println!(
        "{label:<22} {:>7.1} {:>9.1} {:>9.1} {:>6.1} {:>8.1} {:>4} of {forests} {:>7.0}",
        each(outcome.at_home),
        each(outcome.on_ground),
        each(outcome.bitten),
        each(outcome.ripe),
        each(outcome.caught),
        outcome.still,
        each(outcome.dead),
    );
}

fn heading(first: &str) {
    println!(
        "{first:<22} {:>7} {:>9} {:>9} {:>6} {:>8} {:>9} {:>7}",
        "at home", "on ground", "on a leaf", "ripe", "caught", "still in", "dead"
    );
}

fn main() {
    let forests = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(FORESTS);
    println!("Why not die at home\n");
    println!("The fungus is given to {GIVEN} foragers of a colony, once, and nothing arrives");
    println!("from elsewhere afterwards. Means of {forests} forests:\n");
    heading("the fungus");
    let leaf = Strain::default();
    let strains = [
        (
            "lets her die",
            Strain {
                drives: 0.0,
                ..leaf
            },
        ),
        (
            "drives her off",
            Strain {
                height: 0.0,
                ..leaf
            },
        ),
        ("has her bite a leaf", leaf),
    ];
    for (label, strain) in strains {
        report(label, &try_strain(strain, forests), forests);
    }
    println!("\nat home, on ground, on a leaf: where the ants it was given to died;");
    println!("  the rest died of something else first");
    println!("ripe: of those, the ones a ripe stalk grew from");
    println!("caught: ants that caught the fungus in the year after");
    println!("still in: forests the fungus was still alive in after {YEARS} years");
    println!("dead: ants the fungus killed in those {YEARS} years\n");

    println!("How far she walks before she bites the leaf:\n");
    heading("she walks");
    for steps in WALKS {
        let strain = Strain {
            stray: steps,
            ..leaf
        };
        let label = format!("{:.1} m", steps as f32 * CELL);
        report(&label, &try_strain(strain, forests), forests);
    }
}
