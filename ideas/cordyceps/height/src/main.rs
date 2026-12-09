//! The height of the bite.
//!
//! The ants this fungus kills in a Thai forest hang about 25 cm above the
//! ground, and when dead ones were moved, those put on the ground were gone
//! in a day and those put up in the canopy never grew a stalk (Andersen et
//! al., 2009). Here the same fungus is tried at ten heights, from the ground
//! to the canopy.
//!
//!     cargo run --release -p cordyceps-height [FORESTS]
//!
//! Both ends of the table are put in by hand: a dead ant near the ground is
//! soon lost, and the air gets drier with every metre. What the rules were
//! not told is what lies between the two: the higher she hangs, the wider and
//! the thinner her spores fall, and whether that makes one height better than
//! another is left to the ants that walk under her.

use mycorust_cordyceps::{Config, Floor, Forest, Strain};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
const FORESTS: u64 = 8;
const SEED: u64 = 1;
/// How high above the ground she bites, in metres.
const HEIGHTS: [f32; 10] = [0.0, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0];
/// Days the colony forages before the fungus comes, which is then in the wet
/// season, and foragers it is given to.
const SETTLE: u32 = 150;
const GIVEN: u32 = 40;
/// Days after which the stalks of the ants it was given to are ripe, if they
/// are ever going to be, and no others can be.
const ALL_RIPE: u32 = 57;
/// Years the forest is watched for, with no spores from elsewhere.
const YEARS: u32 = 10;

/// What the fungus did from one height, summed over the forests.
#[derive(Default)]
struct Outcome {
    bitten: u32,
    /// What became of the ants it was given to, eight weeks on.
    lost: u32,
    dried: u32,
    waiting: u32,
    ripe: u32,
    /// Ants that caught it from them in the first year.
    caught: u32,
    /// The years it lasted, and the dead of all of them.
    lasted: f32,
    dead: u32,
}

fn try_height(height: f32, forests: u64) -> Outcome {
    let mut outcome = Outcome::default();
    let strain = Strain {
        height,
        ..Strain::default()
    };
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
        forest.live_days(ALL_RIPE, &mut rng);
        let tally = forest.tally.clone();
        outcome.bitten += tally.bitten;
        outcome.lost += tally.lost;
        outcome.dried += tally.dried;
        outcome.ripe += tally.fruited;
        outcome.waiting += forest.census().growing;

        let mut last = forest.day;
        for _ in ALL_RIPE..YEARS * 365 {
            forest.live_days(1, &mut rng);
            let census = forest.census();
            if census.infected + census.growing + census.fruiting > 0 {
                last = forest.day;
            }
            if forest.day == SETTLE + 365 {
                outcome.caught += forest.tally.infections - GIVEN;
            }
        }
        outcome.lasted += (last - SETTLE) as f32 / 365.0;
        outcome.dead += forest.tally.bitten;
    }
    outcome
}

fn main() {
    let forests = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(FORESTS);
    println!("The height of the bite\n");
    println!("The fungus is given to {GIVEN} foragers of a colony, once, and nothing arrives");
    println!("from elsewhere afterwards. Means of {forests} forests:\n");
    println!(
        "{:>7} {:>7} {:>6} {:>6} {:>8} {:>6} {:>8} {:>10} {:>7}",
        "height", "bitten", "lost", "dried", "growing", "ripe", "caught", "lasted", "dead"
    );
    for height in HEIGHTS {
        let outcome = try_height(height, forests);
        let each = |sum: u32| sum as f32 / forests as f32;
        println!(
            "{:>5} m {:>7.1} {:>6.1} {:>6.1} {:>8.1} {:>6.1} {:>8.1} {:>4.1} years {:>7.0}",
            height,
            each(outcome.bitten),
            each(outcome.lost),
            each(outcome.dried),
            each(outcome.waiting),
            each(outcome.ripe),
            each(outcome.caught),
            outcome.lasted / forests as f32,
            each(outcome.dead),
        );
    }
    println!("\nbitten: of the {GIVEN} ants, those the fungus killed; the rest died of");
    println!("  something else first");
    println!("lost, dried, growing, ripe: what had become of them eight weeks on: fallen or");
    println!("  eaten, dried out, a stalk still growing, a ripe stalk. The rest were taken");
    println!("  by another fungus");
    println!("caught: ants that caught the fungus in the year after");
    println!("lasted: years until no ant and no dead ant had the fungus alive in it,");
    println!("  of {YEARS} at most");
    println!("dead: ants the fungus killed in those {YEARS} years");
}
