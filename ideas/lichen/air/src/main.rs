//! An air-quality map read from lichens.
//!
//! Every town of a map dirties the air around it, and each lichen stands only
//! so much of that. Nobody measures the air here: each of the default lichens
//! is given the land to itself for some decades, and then the map is read
//! from how many of them live at each place, the way surveys of lichens on
//! trees and walls once mapped the smoke of whole countries.
//!
//!     cargo run --release -p lichen-air [MAP]
//!
//! MAP is a built-in map (tokyo, the default) or a map file, see
//! maps/README.md. A cell of the map is a place, not a patch of rock: room
//! for every lichen that can live in its air, which is why each is grown
//! alone, and only where a lichen lives means anything, not how fast it got
//! there.

use mycorust_lichen::{Community, Config, Species, Surface};
use mycorust_world::Map;
use rand::rngs::StdRng;
use rand::SeedableRng;

/// How dirty the air is in the middle of a town, and the distance over which
/// that falls to about a third, in cells.
const STRENGTH: f32 = 0.6;
const REACH: f32 = 5.0;
const YEARS: f32 = 40.0;
const QUIET: f32 = 5.0;
/// Fragments of a lichen that land on the map in a year: so many that where
/// it is missing, it is missing because it cannot live there.
const ARRIVALS: f32 = 300.0;
/// Outer edges of the rings around the nearest town, in cells.
const RINGS: [f32; 7] = [2.0, 4.0, 8.0, 12.0, 16.0, 24.0, f32::MAX];
/// Cells of the map that share one character of the picture, across and
/// down.
const BLOCK: (usize, usize) = (2, 4);
const SEED: u64 = 5;

/// What the number of lichens living at a place says about its air.
const READINGS: [&str; 5] = ["lichen desert", "dirty", "poor", "fair", "clean"];

fn main() {
    let name = std::env::args().nth(1).unwrap_or_else(|| "tokyo".into());
    let map = match Map::open(&name) {
        Ok(map) => map,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let mut rng = StdRng::seed_from_u64(SEED);
    // The smoke of the towns is what is read here: the farms of the map are
    // left out, see lichen-farms for them.
    let surface = Surface::from_map(&map, (STRENGTH, REACH), (0.0, REACH));
    let size = surface.size();
    let lichens = Config::default().species;

    // Where each lichen lives when it has the land to itself.
    let lives: Vec<Vec<bool>> = lichens
        .iter()
        .map(|lichen| {
            // Places a kilometre apart do not feed each other.
            let apart = Species {
                sharing: 0.0,
                ..lichen.clone()
            };
            let config = Config {
                species: vec![apart],
                arrivals_per_year: ARRIVALS,
                ..Config::default()
            };
            let mut land = Community::new(config, surface.clone());
            land.grow_years(YEARS, &mut rng);
            // Then nothing lands for a while, and what fell where it cannot
            // live is gone.
            land.config.arrivals_per_year = 0.0;
            land.grow_years(QUIET, &mut rng);
            (0..size * size)
                .map(|at| land.species_at(at / size, at % size).is_some())
                .collect()
        })
        .collect();
    let count = |x: usize, y: usize| lives.iter().filter(|lives| lives[x * size + y]).count();
    let from_town = |x: usize, y: usize| {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        map.towns
            .iter()
            .map(|town| (town.x - x).hypot(town.y - y))
            .fold(f32::MAX, f32::min)
    };

    // What lives in each ring.
    let mut places = [0usize; RINGS.len()];
    let mut air = [0.0f32; RINGS.len()];
    let mut living = vec![[0usize; RINGS.len()]; lichens.len()];
    let mut counted = [0usize; RINGS.len()];
    for x in 0..size {
        for y in 0..size {
            if !surface.rock[(x, y)] {
                continue;
            }
            let away = from_town(x, y);
            let ring = RINGS.iter().position(|edge| away < *edge).unwrap_or(0);
            places[ring] += 1;
            air[ring] += surface.pollution[(x, y)];
            counted[ring] += count(x, y);
            for (living, lives) in living.iter_mut().zip(&lives) {
                living[ring] += usize::from(lives[x * size + y]);
            }
        }
    }

    println!("Air quality read from lichens: {}", map.title);
    println!(
        "{} towns, each lichen alone for {YEARS:.0} years, a cell is {:.1} km\n",
        map.towns.len(),
        map.km_per_cell
    );
    println!("Share of the places at each distance from the nearest town where a lichen");
    println!(
        "lives, and how many of the {} live at a place there\n",
        lichens.len()
    );
    print!("{:>13} {:>7} {:>6}", "from a town", "places", "air");
    for lichen in &lichens {
        print!(" {:>11}", lichen.name);
    }
    println!("  {:>7}  reading", "lichens");
    let mut inner = 0.0;
    for (ring, outer) in RINGS.iter().enumerate() {
        let km = map.km_per_cell;
        let span = if *outer == f32::MAX {
            format!("over {:.0} km", inner * km)
        } else {
            format!("{:.0}-{:.0} km", inner * km, outer * km)
        };
        inner = *outer;
        if places[ring] == 0 {
            continue;
        }
        let here = places[ring] as f32;
        print!("{span:>13} {:>7} {:>6.2}", places[ring], air[ring] / here);
        for living in &living {
            print!(" {:>10.0}%", living[ring] as f32 / here * 100.0);
        }
        let mean = counted[ring] as f32 / here;
        let reading = READINGS[(mean.round() as usize).min(READINGS.len() - 1)];
        println!("  {mean:>7.1}  {reading}");
    }

    println!("\nThe map: how many of the lichens live at each place, * on a town\n");
    let mut picture = Vec::new();
    for top in (0..size).step_by(BLOCK.1) {
        let row: String = (0..size)
            .step_by(BLOCK.0)
            .map(|left| {
                let block = || {
                    (left..(left + BLOCK.0).min(size))
                        .flat_map(|x| (top..(top + BLOCK.1).min(size)).map(move |y| (x, y)))
                        .filter(|at| surface.rock[*at])
                };
                let land = block().count();
                if land == 0 {
                    return ' ';
                }
                if block().any(|(x, y)| from_town(x, y) < 1.0) {
                    return '*';
                }
                let mean = block().map(|(x, y)| count(x, y)).sum::<usize>() as f32 / land as f32;
                char::from_digit(mean.round() as u32, 10).unwrap_or('?')
            })
            .collect();
        picture.push(row.trim_end().to_string());
    }
    // The sea above and below the land is left out.
    let land = |row: &String| !row.is_empty();
    let first = picture.iter().position(land).unwrap_or(0);
    let last = picture.iter().rposition(land).unwrap_or(0);
    for row in &picture[first..=last] {
        println!("{row}");
    }
}
