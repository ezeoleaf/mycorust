//! Chronic, not epidemic.
//!
//! A disease that spreads from ant to ant inside a nest can empty it. This
//! fungus cannot spread there at all: it has to kill a forager outside, grow
//! a stalk from her for weeks and wait for another forager to walk under it.
//! Colonies watched in Brazil for twenty months lost ants to it nearly every
//! month, and none of them died of it (Loreto et al., 2014). Here colonies
//! live with the fungus for twenty years.
//!
//!     cargo run --release -p cordyceps-chronic [FORESTS]
//!
//! The second table asks what the slowness is for. The same spores are shed
//! by a ripe stalk over one month, over three, and over eight.

use mycorust_cordyceps::{Config, Floor, Forest, Strain};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
const FORESTS: u64 = 12;
const SEED: u64 = 1;
const YEARS: u32 = 20;
const MONTHS: usize = 12;
const NAMES: [&str; MONTHS] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
/// Days a ripe stalk sheds for in the second table. Every stalk has the same
/// spores to shed in all.
const SHEDS: [u32; 3] = [30, 90, 240];
/// With nothing arriving from elsewhere: days the colony forages before the
/// fungus comes, foragers it is given to, and years it is watched for.
const SETTLE: u32 = 150;
const GIVEN: u32 = 40;
const ALONE: u32 = 10;

/// Twenty years of one colony.
struct Watched {
    /// Ants the fungus killed in each month.
    dead: Vec<u32>,
    /// The fewest ants the colony ever had, after its first year.
    smallest: u32,
    /// The largest share of its foragers that had the fungus at once.
    most_infected: f32,
}

fn config(strain: Strain) -> Config {
    Config {
        strain,
        ..Config::default()
    }
}

fn watch(strain: Strain, seed: u64) -> Watched {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut forest = Forest::new(config(strain), Floor::forest(SIZE, &mut rng));
    let mut watched = Watched {
        dead: vec![0; YEARS as usize * MONTHS],
        smallest: u32::MAX,
        most_infected: 0.0,
    };
    let killed = |forest: &Forest| {
        let tally = &forest.tally;
        tally.bitten + tally.on_ground + tally.at_home
    };
    for day in 0..YEARS * 365 {
        let before = killed(&forest);
        forest.live_days(1, &mut rng);
        let month = (day / 365) as usize * MONTHS + (day % 365) as usize * MONTHS / 365;
        watched.dead[month] += killed(&forest) - before;
        let census = forest.census();
        if day >= 365 {
            watched.smallest = watched.smallest.min(forest.colony.size());
        }
        let share = census.infected as f32 / census.foragers.max(1) as f32;
        watched.most_infected = watched.most_infected.max(share);
    }
    watched
}

/// Years the fungus lasts in a colony it is given to once, with no spores
/// from elsewhere.
fn alone(strain: Strain, seed: u64) -> f32 {
    let mut rng = StdRng::seed_from_u64(seed);
    let config = Config {
        arrivals_per_year: 0.0,
        ..config(strain)
    };
    let mut forest = Forest::new(config, Floor::forest(SIZE, &mut rng));
    forest.live_days(SETTLE, &mut rng);
    for _ in 0..GIVEN {
        forest.infect(&mut rng);
    }
    for _ in 0..ALONE * 365 {
        forest.live_days(1, &mut rng);
        let census = forest.census();
        if census.infected + census.growing + census.fruiting == 0 {
            break;
        }
    }
    (forest.day - SETTLE) as f32 / 365.0
}

/// The longest run of months without a dead ant.
fn quiet(dead: &[u32]) -> usize {
    let spells = dead.split(|month| *month > 0);
    spells.map(|spell| spell.len()).max().unwrap_or(0)
}

fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
    sum / count.max(1) as f32
}

fn main() {
    let forests = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(FORESTS);
    let seeds = SEED..SEED + forests;
    println!("Chronic, not epidemic\n");
    println!("{forests} colonies, each with the fungus for {YEARS} years:\n");
    let colonies: Vec<Watched> = seeds
        .clone()
        .map(|seed| watch(Strain::default(), seed))
        .collect();
    let months = colonies.iter().flat_map(|colony| &colony.dead);
    let with_dead = months.clone().filter(|month| **month > 0).count();
    let smallest = colonies.iter().map(|colony| colony.smallest).min();
    let capacity = Config::default().capacity;
    println!(
        "colonies that died                    {:>5} of {forests}",
        colonies
            .iter()
            .filter(|colony| colony.smallest == 0)
            .count()
    );
    println!(
        "the fewest ants a colony ever had     {:>5} of the {capacity} its nest holds",
        smallest.unwrap_or(0)
    );
    println!(
        "the most foragers with it at once     {:>4.0}%",
        colonies
            .iter()
            .map(|colony| colony.most_infected)
            .fold(0.0, f32::max)
            * 100.0
    );
    println!(
        "dead in a month, to a colony          {:>5.1}",
        mean(months.clone().map(|month| *month as f32))
    );
    println!(
        "months with a dead ant                {:>4.0}%",
        with_dead as f32 / months.count().max(1) as f32 * 100.0
    );
    println!(
        "the longest a colony went without one {:>5.0} months, on average",
        mean(colonies.iter().map(|colony| quiet(&colony.dead) as f32))
    );

    println!("\nThe dead of an average year, by the month they died in:\n");
    let by_month: Vec<f32> = (0..MONTHS)
        .map(|month| {
            let each = colonies.iter().flat_map(|colony| {
                let years = colony.dead.chunks(MONTHS);
                years.map(move |year| year[month] as f32)
            });
            mean(each)
        })
        .collect();
    let most = by_month.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
    for (name, dead) in NAMES.iter().zip(&by_month) {
        let bar = "#".repeat((dead / most * 40.0).round() as usize);
        println!("  {name} {dead:>5.1}  {bar}");
    }

    println!("\nThe same spores from every ripe stalk, shed over a shorter or a longer time:\n");
    println!(
        "{:>10} {:>12} {:>13} {:>14} {:>10} {:>14}",
        "shed over", "dead a year", "months with", "longest quiet", "fewest", "lasts alone"
    );
    let usual = Strain::default();
    for sheds in SHEDS {
        let strain = Strain {
            sheds,
            spores: usual.spores * usual.sheds as f32 / sheds as f32,
            ..usual
        };
        let watched: Vec<Watched> = if strain == usual {
            Vec::new()
        } else {
            seeds.clone().map(|seed| watch(strain, seed)).collect()
        };
        let colonies = if strain == usual { &colonies } else { &watched };
        let months = colonies.iter().flat_map(|colony| &colony.dead);
        let with_dead = months.clone().filter(|month| **month > 0).count();
        let lasted = mean(seeds.clone().map(|seed| alone(strain, seed)));
        println!(
            "{:>5} days {:>12.0} {:>12.0}% {:>7.0} months {:>10} {:>8.1} years",
            sheds,
            mean(months.clone().map(|month| *month as f32)) * MONTHS as f32,
            with_dead as f32 / months.count().max(1) as f32 * 100.0,
            mean(colonies.iter().map(|colony| quiet(&colony.dead) as f32)),
            colonies
                .iter()
                .map(|colony| colony.smallest)
                .min()
                .unwrap_or(0),
            lasted,
        );
    }
    println!("\ndead a year: ants the fungus killed in a year, to a colony");
    println!("months with: months with a dead ant");
    println!("longest quiet: the longest a colony went without one, on average");
    println!("fewest: the fewest ants a colony ever had");
    println!("lasts alone: years the fungus lasts in a colony it is given to once, with");
    println!("  no spores from elsewhere, of {ALONE} at most");
}
