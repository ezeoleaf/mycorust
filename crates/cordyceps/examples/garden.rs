//! A forest floor without a window.
//!
//! Lets a colony forage for a year, hangs one dead ant with a ripe stalk
//! beside its busiest trail, and prints a count every quarter of the years
//! that follow.
//!
//!     cargo run --release -p mycorust-cordyceps --example garden [seed] [years]

use mycorust_cordyceps::{Config, Floor, Forest};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
const QUARTER: u32 = 91;

fn main() {
    let mut args = std::env::args().skip(1);
    let seed = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let years = args.next().and_then(|s| s.parse().ok()).unwrap_or(10);
    let mut rng = StdRng::seed_from_u64(seed);
    let mut forest = Forest::new(Config::default(), Floor::forest(SIZE, &mut rng));

    println!("A colony, the foragers with the fungus in them and the dead on the leaves\n");
    println!(
        "{:>5}  {:>7} {:>8} {:>6}  {:>8}  {:>7} {:>4} {:>5}  {:>6} {:>5} {:>5} {:>4}",
        "year",
        "workers",
        "foragers",
        "stores",
        "infected",
        "growing",
        "ripe",
        "husks",
        "bitten",
        "taken",
        "dried",
        "lost"
    );
    for quarter in 1..=years * 4 {
        forest.live_days(QUARTER, &mut rng);
        if quarter == 4 {
            let (x, y) = forest.busiest();
            forest.hang(x, y);
        }
        let census = forest.census();
        let tally = &forest.tally;
        println!(
            "{:>5.2}  {:>7} {:>8} {:>6.0}  {:>8}  {:>7} {:>4} {:>5}  {:>6} {:>5} {:>5} {:>4}",
            forest.years(),
            census.workers,
            census.foragers,
            forest.colony.stores,
            census.infected,
            census.growing,
            census.fruiting,
            census.husks,
            tally.bitten,
            tally.taken,
            tally.dried,
            tally.lost
        );
    }
}
