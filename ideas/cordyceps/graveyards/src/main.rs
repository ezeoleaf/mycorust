//! Where the dead end up.
//!
//! The ants this fungus kills are not found all over a forest. They hang
//! together in patches, graveyards, with long stretches of forest between
//! them that have hardly any. Here a colony lives with the fungus for twenty
//! years, and every ant that dies on a leaf is put on a map of the floor.
//!
//!     cargo run --release -p cordyceps-graveyards [FORESTS]
//!
//! Nothing in the rules says where a graveyard is to be. An ant catches a
//! spore under a dead one, walks her trails for three weeks, and bites a
//! morning's walk from wherever she is on her last day.

use mycorust_cordyceps::{Config, Floor, Forest, CELL};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

const SIZE: usize = 96;
const YEARS: u32 = 20;
const FORESTS: u64 = 8;
const SEED: u64 = 1;
/// Cells along the side of a square metre.
const METRE: usize = (1.0 / CELL) as usize;
/// The scent a cell has to have to count as on a trail.
const TRAIL: f32 = 0.1;
/// Days between two counts of the dead that hang at once.
const COUNTED: u32 = 30;
/// Cells of the floor the dead are compared with, on each day one dies.
const ANYWHERE: usize = 4;

/// What twenty years left on one floor.
struct Mapped {
    /// Ants that died on a leaf over each square metre.
    dead: Vec<u32>,
    /// Their distances to the nearest trail and to the nest, in metres, summed.
    to_trail: f32,
    to_nest: f32,
    /// The same for cells of the floor picked blindly on the same days.
    anywhere: (f32, f32, u32),
    /// The dead that hung at once, over the floor and over its fullest square
    /// metre: the most there ever were.
    at_once: (u32, u32),
    forest: Forest,
}

fn metres(a: (usize, usize), b: (usize, usize)) -> f32 {
    let (dx, dy) = (a.0 as f32 - b.0 as f32, a.1 as f32 - b.1 as f32);
    (dx * dx + dy * dy).sqrt() * CELL
}

/// How far a cell is from the nearest cell of a trail outside the nest.
fn to_trail(trails: &[(usize, usize)], at: (usize, usize)) -> f32 {
    let nearest = trails.iter().map(|trail| metres(*trail, at));
    nearest.fold(f32::INFINITY, f32::min)
}

fn per_metre(forest: &Forest) -> Vec<u32> {
    let side = SIZE / METRE;
    let mut squares = vec![0; side * side];
    for cadaver in &forest.cadavers {
        squares[(cadaver.y / METRE) * side + cadaver.x / METRE] += 1;
    }
    squares
}

fn map(seed: u64) -> Mapped {
    let mut rng = StdRng::seed_from_u64(seed);
    // A second one, so that looking does not change what happens
    let mut blind = StdRng::seed_from_u64(seed ^ 0xdead);
    let forest = Forest::new(Config::default(), Floor::forest(SIZE, &mut rng));
    let side = SIZE / METRE;
    let mut mapped = Mapped {
        dead: vec![0; side * side],
        to_trail: 0.0,
        to_nest: 0.0,
        anywhere: (0.0, 0.0, 0),
        at_once: (0, 0),
        forest,
    };
    for _ in 0..YEARS * 365 {
        mapped.forest.live_days(1, &mut rng);
        let forest = &mapped.forest;
        let yesterday = forest.day - 1;
        let fresh: Vec<(usize, usize)> = forest
            .cadavers
            .iter()
            .filter(|cadaver| cadaver.died == yesterday && cadaver.height > 0.0)
            .map(|cadaver| (cadaver.x, cadaver.y))
            .collect();
        if !fresh.is_empty() {
            let cells = (0..SIZE).flat_map(|x| (0..SIZE).map(move |y| (x, y)));
            let trails: Vec<(usize, usize)> = cells
                .filter(|at| forest.trail[*at] >= TRAIL && !forest.floor.at_nest(at.0, at.1))
                .collect();
            let nest = forest.floor.nest_cell();
            for at in fresh {
                mapped.dead[(at.1 / METRE) * side + at.0 / METRE] += 1;
                mapped.to_trail += to_trail(&trails, at);
                mapped.to_nest += metres(nest, at);
                for _ in 0..ANYWHERE {
                    let cell = (blind.gen_range(0..SIZE), blind.gen_range(0..SIZE));
                    mapped.anywhere.0 += to_trail(&trails, cell);
                    mapped.anywhere.1 += metres(nest, cell);
                    mapped.anywhere.2 += 1;
                }
            }
        }
        if forest.day.is_multiple_of(COUNTED) && forest.cadavers.len() as u32 > mapped.at_once.0 {
            let fullest = per_metre(forest).into_iter().max().unwrap_or(0);
            mapped.at_once = (forest.cadavers.len() as u32, fullest);
        }
    }
    mapped
}

/// The smallest share of the floor that holds this share of its dead.
fn holds(dead: &[u32], share: f32) -> f32 {
    let mut squares = dead.to_vec();
    squares.sort_unstable_by(|a, b| b.cmp(a));
    let wanted = squares.iter().sum::<u32>() as f32 * share;
    let mut held = 0;
    let fullest = squares.iter().take_while(|square| {
        let short = (held as f32) < wanted;
        held += **square;
        short
    });
    fullest.count() as f32 / squares.len() as f32
}

/// The floor from above, a square metre to a mark: how many ants died there.
fn draw(mapped: &Mapped) {
    let side = SIZE / METRE;
    let floor = &mapped.forest.floor;
    let here = |place: (f32, f32), x: usize, y: usize| {
        (place.0 as usize / METRE, place.1 as usize / METRE) == (x, y)
    };
    for y in 0..side {
        let mut row = String::new();
        for x in 0..side {
            let dead = mapped.dead[y * side + x];
            row += &if here(floor.nest, x, y) {
                " N".to_string()
            } else if floor.food.iter().any(|food| here(*food, x, y)) {
                " T".to_string()
            } else if dead == 0 {
                " .".to_string()
            } else if dead > 9 {
                " #".to_string()
            } else {
                format!(" {dead}")
            };
        }
        println!(" {row}");
    }
}

fn main() {
    let forests = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(FORESTS);
    let width = SIZE as f32 * CELL;
    println!("Where the dead end up\n");
    println!(
        "A colony with the fungus for {YEARS} years, on {width} m by {width} m of forest floor."
    );
    println!("Every ant that died on a leaf, by the square metre it died over:\n");
    println!(
        "{:>6} {:>6} {:>10} {:>9} {:>10} {:>9}   {:>8} {:>9}",
        "forest", "dead", "no dead", "fullest", "half in", "at once", "per m2", "fullest"
    );
    let mut first = None;
    let mut sums = [0.0f32; 6];
    for forest in 0..forests {
        let mapped = map(SEED + forest);
        let dead: u32 = mapped.dead.iter().sum();
        let squares = mapped.dead.len() as f32;
        let empty = mapped.dead.iter().filter(|square| **square == 0).count();
        println!(
            "{:>6} {:>6} {:>9.0}% {:>9} {:>9.1}% {:>9}   {:>8.2} {:>9}",
            forest + 1,
            dead,
            empty as f32 / squares * 100.0,
            mapped.dead.iter().max().unwrap_or(&0),
            holds(&mapped.dead, 0.5) * 100.0,
            mapped.at_once.0,
            mapped.at_once.0 as f32 / squares,
            mapped.at_once.1,
        );
        sums[0] += mapped.to_trail;
        sums[1] += mapped.to_nest;
        sums[2] += dead as f32;
        sums[3] += mapped.anywhere.0;
        sums[4] += mapped.anywhere.1;
        sums[5] += mapped.anywhere.2 as f32;
        first.get_or_insert(mapped);
    }
    println!("\nno dead: square metres of the floor nobody died over in {YEARS} years");
    println!("fullest: the most that died over one square metre");
    println!("half in: the smallest part of the floor that half the dead died over");
    println!("at once: the most dead hanging at one time, to the square metre of the");
    println!("  floor, and over its fullest square metre\n");

    let Some(mapped) = first else {
        return;
    };
    println!("                         to a trail   to the nest");
    println!(
        "an ant that died          {:>7.1} m {:>11.1} m",
        sums[0] / sums[2].max(1.0),
        sums[1] / sums[2].max(1.0)
    );
    println!(
        "anywhere on the floor     {:>7.1} m {:>11.1} m",
        sums[3] / sums[5].max(1.0),
        sums[4] / sums[5].max(1.0)
    );
    println!("\nThe first forest, a square metre to a mark. N is the nest, T a tree");
    println!("with food, a number the ants that died there, # ten or more:\n");
    draw(&mapped);
}
