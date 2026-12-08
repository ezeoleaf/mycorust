//! Lichens coming back to cleaner air.
//!
//! A boulder in a town. Smoke builds up until the rock is bare, stays, and
//! then clears: within ten years in one telling, over a century and a half in
//! the other. Fragments and spores of every lichen keep arriving from the
//! country all the while. The experiment notes how much smoke each lichen can
//! live in, when the air was that clean again, and when the lichen was back.
//!
//!     cargo run --release -p lichen-recovery [BOULDERS]
//!
//! Two things are looked for, both seen in London after its air was cleaned:
//! lichens come back later than the air allows, and they do not come back in
//! the order of the smoke they stand.

use mycorust_lichen::{yearly, Community, Config, Day, Surface};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
/// Years the lichens have the rock in clean air before the smoke comes.
const SETTLE: u32 = 150;
/// The smoke builds up slowly at first, to tell apart the lichens that leave
/// early, and then fast: to `LOW` in the first span of years, and on to
/// `PEAK`, more than any default lichen lives in, in the second.
const LOW: f32 = 0.2;
const PEAK: f32 = 0.8;
const RISE: (u32, u32) = (100, 30);
/// Years the smoke stays at its worst.
const STAY: u32 = 30;
/// Years the smoke takes to clear, in each telling.
const CLEARING: [u32; 2] = [10, 150];
/// Years a rock is watched for, from when the smoke starts to clear.
const WATCHED: u32 = 250;
/// Share of the rock a lichen has to cover to count as there.
const THERE: f32 = 0.005;
/// Years of weather a lichen's year on a cell is averaged over.
const SKIES: u32 = 3;
const BOULDERS: u64 = 8;
const SEED: u64 = 40;

/// One lichen on one rock, before the smoke clears.
#[derive(Clone, Copy, Default)]
struct Before {
    /// The year it first settled the bare rock.
    settled: Option<u32>,
    /// The most smoke it can live in somewhere on the rock.
    stands: f32,
    /// The smoke it was gone at.
    gone: Option<f32>,
}

/// One lichen on one rock while the smoke clears, in years from when it
/// began to.
#[derive(Clone, Copy, Default)]
struct Return {
    /// The year the air was clean enough for it again, and the year it was
    /// back.
    fit: Option<u32>,
    back: Option<u32>,
}

/// One year in air with this much smoke. Returns the share of the rock each
/// lichen covers after it.
fn year(rock: &mut Community, smoke: f32, rng: &mut StdRng) -> Vec<f32> {
    rock.surface.pollution.fill(smoke);
    rock.grow_years(1.0, rng);
    let census = rock.census();
    census.species.iter().map(|lichen| lichen.cover).collect()
}

/// The most smoke each lichen can live in on this rock: above it, no cell
/// earns in a year what it burns. Smoke takes the same share of a lichen's
/// photosynthesis everywhere, all of it at the lichen's tolerance, so the
/// cell that burns the least of what it earns lasts longest.
fn stands(rock: &Community, sky: &[Day]) -> Vec<f32> {
    let surface = &rock.surface;
    let size = surface.size();
    let lichens = &rock.config.species;
    lichens
        .iter()
        .map(|lichen| {
            let burnt = (0..size * size)
                .map(|at| (at / size, at % size))
                .filter(|at| surface.rock[*at])
                .map(|at| {
                    let (exposure, holding) = (surface.exposure[at], surface.holding[at]);
                    let year = yearly(lichen, sky, exposure, holding, 0.0, 0.0);
                    year.loss / year.gain.max(f32::MIN_POSITIVE)
                })
                .fold(f32::MAX, f32::min);
            lichen.tolerance * (1.0 - burnt).max(0.0)
        })
        .collect()
}

/// The lichens settle a bare rock, and smoke builds up over it.
fn dirty(rock: &mut Community, sky: &[Day], rng: &mut StdRng) -> Vec<Before> {
    let mut before: Vec<Before> = stands(rock, sky)
        .into_iter()
        .map(|stands| Before {
            stands,
            ..Before::default()
        })
        .collect();
    let mut there = vec![false; before.len()];
    for now in 1..=SETTLE {
        let cover = year(rock, 0.0, rng);
        for (lichen, before) in before.iter_mut().enumerate() {
            there[lichen] = cover[lichen] >= THERE;
            if there[lichen] && before.settled.is_none() {
                before.settled = Some(now);
            }
        }
    }
    for now in 1..=RISE.0 + RISE.1 + STAY {
        let fast = now.saturating_sub(RISE.0).min(RISE.1) as f32 / RISE.1 as f32;
        let smoke = LOW * (now.min(RISE.0) as f32 / RISE.0 as f32) + (PEAK - LOW) * fast;
        let cover = year(rock, smoke, rng);
        for (lichen, before) in before.iter_mut().enumerate() {
            if there[lichen] && before.gone.is_none() && cover[lichen] < THERE {
                before.gone = Some(smoke);
            }
        }
    }
    before
}

/// The smoke clears over so many years.
fn clear(rock: &mut Community, before: &[Before], over: u32, rng: &mut StdRng) -> Vec<Return> {
    let mut returns = vec![Return::default(); before.len()];
    for now in 1..=WATCHED {
        let smoke = PEAK * (1.0 - now as f32 / over as f32).max(0.0);
        let cover = year(rock, smoke, rng);
        for (lichen, back) in returns.iter_mut().enumerate() {
            if back.fit.is_none() && smoke < before[lichen].stands {
                back.fit = Some(now);
            }
            if back.back.is_none() && cover[lichen] >= THERE {
                back.back = Some(now);
            }
        }
    }
    returns
}

fn mean(values: impl Iterator<Item = f32>) -> Option<f32> {
    let values: Vec<f32> = values.collect();
    (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
}

fn in_year(year: Option<f32>) -> String {
    year.map_or("-".to_string(), |year| format!("year {year:.0}"))
}

/// The lichens from the one with the lowest number to the one with the
/// highest, leaving out those with none.
fn in_order(numbers: &[Option<f32>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..numbers.len())
        .filter(|lichen| numbers[*lichen].is_some())
        .collect();
    order.sort_by(|a, b| numbers[*a].partial_cmp(&numbers[*b]).expect("numbers"));
    order
}

fn main() {
    let boulders = std::env::args()
        .nth(1)
        .and_then(|boulders| boulders.parse().ok())
        .unwrap_or(BOULDERS);
    let config = Config::default();
    let names: Vec<&str> = config.species.iter().map(|l| l.name.as_str()).collect();
    let listed = |lichens: &[usize]| -> String {
        let names: Vec<&str> = lichens.iter().map(|lichen| names[*lichen]).collect();
        names.join(", ")
    };
    let sky = config
        .climate
        .years(SKIES, &mut StdRng::seed_from_u64(SEED));

    // How each lichen stood before the smoke cleared, and how it came back in
    // each telling, rock by rock.
    let mut before = Vec::new();
    let mut returns = [Vec::new(), Vec::new()];
    for boulder in 0..boulders {
        let mut rng = StdRng::seed_from_u64(SEED + boulder);
        let surface = Surface::boulder(SIZE, &mut rng);
        let mut rock = Community::new(config.clone(), surface);
        let stood = dirty(&mut rock, &sky, &mut rng);
        for (returns, over) in returns.iter_mut().zip(CLEARING) {
            // Both tellings start from the same bare rock.
            let (mut rock, mut rng) = (rock.clone(), rng.clone());
            returns.push(clear(&mut rock, &stood, over, &mut rng));
        }
        before.push(stood);
    }

    println!("Lichens coming back to cleaner air: {boulders} boulders\n");
    println!(
        "Each is settled from bare rock for {SETTLE} years in clean air. Then smoke builds up,"
    );
    println!(
        "to {LOW} over {} years and on to {PEAK} over {}, stays for {STAY} and clears. A lichen is",
        RISE.0, RISE.1
    );
    println!("there while it covers {:.1}% of the rock.\n", THERE * 100.0);

    println!("Before the smoke cleared\n");
    println!(
        "{:>12} {:>13} {:>11} {:>9} {:>8}",
        "", "settled rock", "can live in", "there on", "gone at"
    );
    let over_rocks = |pick: &dyn Fn(&Before) -> Option<f32>, lichen: usize| {
        mean(before.iter().filter_map(|rock| pick(&rock[lichen])))
    };
    let mut settled = Vec::new();
    let mut stands = Vec::new();
    for (lichen, name) in names.iter().enumerate() {
        settled.push(over_rocks(&|b| b.settled.map(|year| year as f32), lichen));
        stands.push(over_rocks(&|b| Some(b.stands), lichen));
        let there = before.iter().filter(|rock| rock[lichen].gone.is_some());
        let gone = over_rocks(&|b| b.gone, lichen);
        println!(
            "{name:>12} {:>13} {:>11} {:>4} of {boulders} {:>8}",
            in_year(settled[lichen]),
            format!("smoke {:.2}", stands[lichen].unwrap_or(0.0)),
            there.count(),
            gone.map_or("-".to_string(), |smoke| format!("{smoke:.2}")),
        );
    }
    // The scale: the lichen that stands the most smoke first.
    let mut scale = in_order(&stands);
    scale.reverse();
    println!(
        "\nThey settled bare rock in this order: {}",
        listed(&in_order(&settled))
    );
    println!(
        "By the smoke they stand, they would come back in this: {}",
        listed(&scale)
    );

    for (returns, over) in returns.iter().zip(CLEARING) {
        println!("\nThe smoke clears over {over} years\n");
        println!(
            "{:>12} {:>9} {:>14} {:>9} {:>9}",
            "", "back on", "air fit again", "back", "late by"
        );
        let mut came = Vec::new();
        for (lichen, name) in names.iter().enumerate() {
            let fit = mean(
                returns
                    .iter()
                    .filter_map(|rock| rock[lichen].fit)
                    .map(|y| y as f32),
            );
            let back = mean(
                returns
                    .iter()
                    .filter_map(|rock| rock[lichen].back)
                    .map(|y| y as f32),
            );
            let late = mean(returns.iter().filter_map(|rock| {
                let back = &rock[lichen];
                Some(back.back? as f32 - back.fit? as f32)
            }));
            let on = returns.iter().filter(|rock| rock[lichen].back.is_some());
            println!(
                "{name:>12} {:>4} of {boulders} {:>14} {:>9} {:>9}",
                on.count(),
                in_year(fit),
                in_year(back),
                late.map_or("-".to_string(), |late| format!("{late:.0} years")),
            );
            came.push(back);
        }
        println!(
            "\nThey came back in this order: {}",
            listed(&in_order(&came))
        );

        // A lichen back before one that stands more smoke than it does.
        let skipped = returns.iter().zip(&before).filter(|(rock, before)| {
            let back = |lichen: usize| rock[lichen].back.unwrap_or(u32::MAX);
            (0..names.len()).any(|early| {
                (0..names.len()).any(|late| {
                    before[early].stands < before[late].stands && back(early) < back(late)
                })
            })
        });
        println!(
            "On {} of {boulders} boulders a lichen was back before one that stands more smoke",
            skipped.count()
        );
    }
}
