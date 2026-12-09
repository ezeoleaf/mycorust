//! A parasite of the parasite.
//!
//! The fungus that kills the ant is not left alone with her. Other fungi grow
//! over the dead ant and her stalk, and in a Brazilian forest more than half
//! of the dead ants found had one on them, and only a few had a ripe stalk
//! (Andersen et al., 2012). Here the chance that another fungus finds a dead
//! ant is turned from nothing up to four times what the forest is given
//! otherwise.
//!
//!     cargo run --release -p cordyceps-hyper [FORESTS]
//!
//! One rule here is a guess of this model and comes from no paper: the more
//! dead ants hang near one, the sooner another fungus finds her. The last row
//! takes it out, to show what rests on it.

use mycorust_cordyceps::{Config, Floor, Forest, Stage};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
const FORESTS: u64 = 8;
const SEED: u64 = 1;
const YEARS: u32 = 20;
/// The chance in a day that another fungus takes a dead ant that hangs alone,
/// as so many times the usual one.
const TIMES: [f32; 6] = [0.0, 0.25, 0.5, 1.0, 2.0, 4.0];
/// Days between two counts of the dead that hang.
const COUNTED: u32 = 30;
/// The stages a hanging dead ant is counted in.
const STAGES: [Stage; 5] = [
    Stage::Growing,
    Stage::Fruiting,
    Stage::Spent,
    Stage::Taken,
    Stage::Dried,
];
/// What was found on 432 dead ants in five graveyards (Andersen et al.,
/// 2012), in percent: fresh or with a stalk growing, with a ripe stalk, with
/// another fungus on them, and damaged with nothing growing.
const FOUND: [f32; 4] = [25.4, 6.5, 55.4, 12.7];

/// What some forests saw, summed over them.
#[derive(Default)]
struct Outcome {
    dead: u32,
    taken: u32,
    /// The fewest ants a colony ever had, after its first year.
    fewest: u32,
    /// The dead that hung at the counts, by stage.
    hanging: [u32; STAGES.len()],
}

fn try_config(config: &Config, forests: u64) -> Outcome {
    let mut outcome = Outcome {
        fewest: u32::MAX,
        ..Outcome::default()
    };
    for forest in 0..forests {
        let mut rng = StdRng::seed_from_u64(SEED + forest);
        let mut forest = Forest::new(config.clone(), Floor::forest(SIZE, &mut rng));
        for day in 0..YEARS * 365 {
            forest.live_days(1, &mut rng);
            if day >= 365 {
                outcome.fewest = outcome.fewest.min(forest.colony.size());
            }
            if day.is_multiple_of(COUNTED) {
                for (count, stage) in outcome.hanging.iter_mut().zip(STAGES) {
                    let at = forest.cadavers.iter().filter(|c| c.stage == stage);
                    *count += at.count() as u32;
                }
            }
        }
        outcome.dead += forest.tally.bitten;
        outcome.taken += forest.tally.taken;
    }
    outcome
}

fn report(label: &str, outcome: &Outcome, forests: u64) {
    let hanging = outcome.hanging.iter().sum::<u32>().max(1) as f32;
    let share = |count: u32| count as f32 / hanging * 100.0;
    let [growing, ripe, spent, taken, dried] = outcome.hanging;
    println!(
        "{label:<15} {:>11.0} {:>7} {:>8.0}%   {:>7.0}% {:>5.0}% {:>6.0}% {:>6.0}% {:>6.0}%",
        outcome.dead as f32 / (forests as f32 * YEARS as f32),
        outcome.fewest,
        outcome.taken as f32 / outcome.dead.max(1) as f32 * 100.0,
        share(growing),
        share(ripe),
        share(spent),
        share(taken),
        share(dried),
    );
}

fn main() {
    let forests = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(FORESTS);
    println!("A parasite of the parasite\n");
    println!("Colonies with the fungus for {YEARS} years, and another fungus that grows over");
    println!("the dead. Means of {forests} forests:\n");
    println!(
        "{:<15} {:>11} {:>7} {:>9}   {:>8} {:>6} {:>7} {:>7} {:>7}",
        "other fungus",
        "dead a year",
        "fewest",
        "taken",
        "growing",
        "ripe",
        "spent",
        "taken",
        "dried"
    );
    let usual = Config::default();
    for times in TIMES {
        let config = Config {
            hyperparasites: usual.hyperparasites * times,
            ..usual.clone()
        };
        let label = match times {
            0.0 => "none".to_string(),
            1.0 => "as usual".to_string(),
            _ => format!("{times} times"),
        };
        report(&label, &try_config(&config, forests), forests);
    }
    let config = Config {
        crowd: f32::INFINITY,
        ..usual
    };
    report("blind to crowds", &try_config(&config, forests), forests);
    println!(
        "{:<15} {:>11} {:>7} {:>9}   {:>7.0}% {:>5.1}% {:>7} {:>6.0}% {:>6.0}%",
        "in the field", "", "", "", FOUND[0], FOUND[1], "", FOUND[2], FOUND[3]
    );

    println!("\ndead a year: ants the fungus killed in a year, to a colony");
    println!("fewest: the fewest ants a colony ever had");
    println!("taken: dead ants another fungus grew over while theirs was alive");
    println!("growing to dried: of the dead hanging on a day, those with a stalk growing,");
    println!("  with a ripe one, with one that has shed all it had, with another fungus on");
    println!("  them, and dried out");
    println!("blind to crowds: as usual, but a dead ant among others is found no sooner");
    println!("  than one alone");
    println!("in the field: 432 dead ants in five graveyards in Brazil (Andersen et al.,");
    println!("  2012): fresh or with a stalk growing, a ripe stalk, another fungus on them,");
    println!("  damaged with nothing growing");
}
