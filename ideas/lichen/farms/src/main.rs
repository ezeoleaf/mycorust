//! Farms read from the lichens around them.
//!
//! A farm with livestock leaves ammonia in the air around it. Some lichens
//! gain from that, the nitrophytes, and others sicken in it, the acidophytes.
//! Nobody measures the air here: the default lichens grow together on the
//! land of a map for some decades, and then the land is read from how much of
//! it each kind holds, the way the lichens on oaks were counted to map the
//! ammonia of the Netherlands.
//!
//!     cargo run --release -p lichen-farms [MAP]
//!
//! MAP is a built-in map (tokyo, the default) or a map file with farms on
//! it, see maps/README.md. The land is grown with its farms and without
//! them, to tell what they did from what the lichens do anyway, and all of
//! that twice: with the air of the towns clean, and with their smoke in it,
//! which hides a farm.

use mycorust_lichen::{Community, Config, Surface};
use mycorust_world::Map;
use rand::rngs::StdRng;
use rand::SeedableRng;

/// How dirty the air is in the middle of a town, and the distance over which
/// that falls to about a third, in cells. The same for the ammonia of a farm.
const TOWN_AIR: (f32, f32) = (0.6, 5.0);
const FARM_AIR: (f32, f32) = (0.6, 5.0);
const YEARS: f32 = 60.0;
/// Fragments of each lichen that land on the map in a year.
const ARRIVALS: f32 = 40.0;
/// Outer edges of the rings around the nearest farm or town, in cells.
const RINGS: [f32; 7] = [2.0, 4.0, 8.0, 12.0, 16.0, 24.0, f32::MAX];
/// Cells of the map that share one character of the picture, across and
/// down.
const BLOCK: (usize, usize) = (2, 4);
/// Times the land is grown over: which lichen takes a district is partly
/// luck, as it is which takes a tree, and a survey counts many trees.
const LANDS: u64 = 4;
const SEED: u64 = 5;

/// The land after its decades: the air over it, and how often each cell was
/// held by a lichen that gains from ammonia and by one it harms, as shares of
/// the times it was grown.
struct Land {
    surface: Surface,
    fed: Vec<f32>,
    harmed: Vec<f32>,
}

/// What lies in one ring.
#[derive(Clone, Default)]
struct Ring {
    places: usize,
    ammonia: f32,
    smoke: f32,
    /// Places held by a lichen that gains from ammonia, and by one it harms.
    fed: f32,
    harmed: f32,
}

impl Ring {
    fn share(&self, places: f32) -> f32 {
        places / self.places.max(1) as f32 * 100.0
    }
}

/// The lichens together on the land of the map, with towns and farms of
/// this strength and reach. `kinds` says of each lichen whether ammonia feeds
/// it, harms it or neither.
fn grow(map: &Map, towns: (f32, f32), farms: (f32, f32), kinds: &[f32]) -> Land {
    let surface = Surface::from_map(map, towns, farms);
    let mut config = Config {
        arrivals_per_year: ARRIVALS,
        ..Config::default()
    };
    // Places a kilometre apart do not feed each other.
    for lichen in &mut config.species {
        lichen.sharing = 0.0;
    }
    let size = surface.size();
    let mut land = Land {
        fed: vec![0.0; size * size],
        harmed: vec![0.0; size * size],
        surface,
    };
    for again in 0..LANDS {
        let mut rng = StdRng::seed_from_u64(SEED + again);
        let mut grown = Community::new(config.clone(), land.surface.clone());
        grown.grow_years(YEARS, &mut rng);
        for at in 0..size * size {
            if let Some(lichen) = grown.species_at(at / size, at % size) {
                land.fed[at] += f32::from(kinds[lichen] > 0.0) / LANDS as f32;
                land.harmed[at] += f32::from(kinds[lichen] < 0.0) / LANDS as f32;
            }
        }
    }
    land
}

fn nearest(places: &[(f32, f32)], x: usize, y: usize) -> f32 {
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
    places
        .iter()
        .map(|place| (place.0 - x).hypot(place.1 - y))
        .fold(f32::MAX, f32::min)
}

/// The land in rings around the nearest of these places.
fn rings(land: &Land, around: &[(f32, f32)]) -> Vec<Ring> {
    let size = land.surface.size();
    let mut rings = vec![Ring::default(); RINGS.len()];
    for x in 0..size {
        for y in 0..size {
            if !land.surface.rock[(x, y)] {
                continue;
            }
            let away = nearest(around, x, y);
            let ring = &mut rings[RINGS.iter().position(|edge| away < *edge).unwrap_or(0)];
            ring.places += 1;
            ring.ammonia += land.surface.ammonia[(x, y)];
            ring.smoke += land.surface.pollution[(x, y)];
            ring.fed += land.fed[x * size + y];
            ring.harmed += land.harmed[x * size + y];
        }
    }
    rings
}

/// The names of the rings that have land in them, in kilometres.
fn spans(rings: &[Ring], km: f32) -> Vec<(usize, String)> {
    let mut inner = 0.0;
    let mut spans = Vec::new();
    for (ring, outer) in RINGS.iter().enumerate() {
        let span = if *outer == f32::MAX {
            format!("over {:.0} km", inner * km)
        } else {
            format!("{:.0}-{:.0} km", inner * km, outer * km)
        };
        inner = *outer;
        if rings[ring].places > 0 {
            spans.push((ring, span));
        }
    }
    spans
}

fn main() {
    let name = std::env::args().nth(1).unwrap_or_else(|| "tokyo".into());
    let map = match Map::open(&name) {
        Ok(map) => map,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    if map.farms.is_empty() {
        eprintln!("There are no farms on this map. Give it some, see maps/README.md.");
        std::process::exit(1);
    }
    let lichens = Config::default().species;
    let kinds: Vec<f32> = lichens.iter().map(|lichen| lichen.ammonia).collect();
    let named = |wanted: fn(f32) -> bool| -> String {
        let names: Vec<&str> = lichens
            .iter()
            .filter(|lichen| wanted(lichen.ammonia))
            .map(|lichen| lichen.name.as_str())
            .collect();
        names.join(", ")
    };
    let farms: Vec<(f32, f32)> = map.farms.iter().map(|farm| (farm.x, farm.y)).collect();
    let towns: Vec<(f32, f32)> = map.towns.iter().map(|town| (town.x, town.y)).collect();

    let km = map.km_per_cell;
    println!("Farms read from lichens: {}", map.title);
    println!(
        "{} farms and {} towns, a cell is {km:.1} km, the lichens together for {YEARS:.0} years,",
        farms.len(),
        towns.len(),
    );
    println!("the land grown {LANDS} times over\n");
    println!("Ammonia feeds: {}", named(|ammonia| ammonia > 0.0));
    println!("Ammonia harms: {}\n", named(|ammonia| ammonia < 0.0));
    println!("Share of the land at each distance from the nearest farm that each kind holds,");
    println!("and what they hold on the same land without the farms");

    // First with no smoke from the towns, then with it.
    let no_farms = (0.0, FARM_AIR.1);
    let mut lands = Vec::new();
    for (telling, smoke) in [
        ("The towns keep their air clean", (0.0, TOWN_AIR.1)),
        ("The towns smoke", TOWN_AIR),
    ] {
        let with = grow(&map, smoke, FARM_AIR, &kinds);
        let without = grow(&map, smoke, no_farms, &kinds);
        println!("\n{telling}\n");
        println!(
            "{:>13} {:>7} {:>8} {:>6} {:>6} {:>7}   {:>15}",
            "", "", "", "", "", "", "without farms"
        );
        println!(
            "{:>13} {:>7} {:>8} {:>6} {:>6} {:>7}   {:>6} {:>7}",
            "from a farm", "places", "ammonia", "smoke", "fed", "harmed", "fed", "harmed"
        );
        let around = rings(&with, &farms);
        let bare = rings(&without, &farms);
        for (ring, span) in spans(&around, km) {
            let (here, there) = (&around[ring], &bare[ring]);
            let places = here.places as f32;
            println!(
                "{span:>13} {:>7} {:>8.2} {:>6.2} {:>5.0}% {:>6.0}%   {:>5.0}% {:>6.0}%",
                here.places,
                here.ammonia / places,
                here.smoke / places,
                here.share(here.fed),
                here.share(here.harmed),
                there.share(there.fed),
                there.share(there.harmed),
            );
        }
        lands.push(with);
    }
    let (clean, smoky) = (&lands[0], &lands[1]);

    println!("\nThe land of the smoking towns, by its distance from the nearest town\n");
    println!(
        "{:>13} {:>7} {:>8} {:>6} {:>6} {:>7}",
        "from a town", "places", "ammonia", "smoke", "fed", "harmed"
    );
    let around = rings(smoky, &towns);
    for (ring, span) in spans(&around, km) {
        let here = &around[ring];
        let places = here.places as f32;
        println!(
            "{span:>13} {:>7} {:>8.2} {:>6.2} {:>5.0}% {:>6.0}%",
            here.places,
            here.ammonia / places,
            here.smoke / places,
            here.share(here.fed),
            here.share(here.harmed),
        );
    }

    println!("\nThe map while the towns keep their air clean: tenths of the land held by a");
    println!("lichen that ammonia feeds, F on a farm, * on a town\n");
    let size = clean.surface.size();
    let mut picture = Vec::new();
    for top in (0..size).step_by(BLOCK.1) {
        let row: String = (0..size)
            .step_by(BLOCK.0)
            .map(|left| {
                let block = || {
                    (left..(left + BLOCK.0).min(size))
                        .flat_map(|x| (top..(top + BLOCK.1).min(size)).map(move |y| (x, y)))
                        .filter(|at| clean.surface.rock[*at])
                };
                let land = block().count();
                if land == 0 {
                    return ' ';
                }
                if block().any(|(x, y)| nearest(&farms, x, y) < 1.0) {
                    return 'F';
                }
                if block().any(|(x, y)| nearest(&towns, x, y) < 1.0) {
                    return '*';
                }
                let fed: f32 = block().map(|(x, y)| clean.fed[x * size + y]).sum();
                let tenths = (fed / land as f32 * 10.0) as u32;
                char::from_digit(tenths.min(9), 10).unwrap_or('?')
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
