//! Territory: what happens where two lichens meet.
//!
//! Two thalli are set down a little apart on the same rock and left for a
//! century. Some pairs stop at a line neither crosses, in some one grows over
//! the other, and two of a kind grow together. Then the same pair is tried on
//! poorer and poorer rock, where the slower lichen is the one left standing.

use mycorust_lichen::{Community, Config, Species, Surface};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
/// Cells between the two thalli at the start.
const APART: usize = 16;
const YEARS: u32 = 100;
const SEED: u64 = 31;
/// Exposure and water holding of rock all four default lichens can live on.
const ROCK: (f32, f32) = (0.55, 0.7);

/// How a meeting went.
struct Meeting {
    /// The year the two first touched, if they did.
    met: Option<u32>,
    /// Cells each held at the end.
    cells: [usize; 2],
    /// Cells each took from the other.
    taken: [usize; 2],
    /// Whether the two became one thallus.
    fused: bool,
}

fn meet(pair: [&Species; 2], rock: (f32, f32), seed: u64) -> Meeting {
    let mut rng = StdRng::seed_from_u64(seed);
    let quiet = |species: &Species| Species {
        // No propagules: the two thalli are the whole experiment.
        fecundity: 0.0,
        ..species.clone()
    };
    let mut surface = Surface::plain(SIZE);
    surface.exposure.fill(rock.0);
    surface.holding.fill(rock.1);
    // Two of a kind are one species, so that they can grow together.
    let alike = pair[0] == pair[1];
    let config = Config {
        species: pair[..if alike { 1 } else { 2 }]
            .iter()
            .map(|species| quiet(species))
            .collect(),
        arrivals_per_year: 0.0,
        ..Config::default()
    };
    let mut community = Community::new(config, surface);
    let middle = SIZE / 2;
    let first = community
        .plant(0, middle - APART / 2, middle)
        .expect("bare rock");
    let second = community
        .plant(usize::from(!alike), middle + APART / 2, middle)
        .expect("bare rock");

    let cells = |community: &Community| -> Vec<Option<usize>> {
        (0..SIZE * SIZE)
            .map(|at| community.species_at(at / SIZE, at % SIZE))
            .collect()
    };
    let mut meeting = Meeting {
        met: None,
        cells: [0; 2],
        taken: [0; 2],
        fused: false,
    };
    let mut before = cells(&community);
    for year in 1..=YEARS {
        community.grow_years(1.0, &mut rng);
        let now = cells(&community);
        for (was, is) in before.iter().zip(&now) {
            if let (Some(was), Some(is)) = (was, is) {
                if was != is {
                    meeting.taken[*is] += 1;
                }
            }
        }
        let fused = community.thalli[first].cells == 0 || community.thalli[second].cells == 0;
        if meeting.met.is_none() && (touching(&now) || (alike && fused)) {
            meeting.met = Some(year);
        }
        before = now;
    }
    meeting.cells = [first, second].map(|thallus| community.thalli[thallus].cells as usize);
    meeting.fused = alike && meeting.met.is_some();
    meeting
}

/// Whether a cell of one species lies beside a cell of the other.
fn touching(cells: &[Option<usize>]) -> bool {
    (0..SIZE * SIZE).any(|at| {
        let beside = [
            (at % SIZE + 1 < SIZE).then_some(at + 1),
            (at + SIZE < SIZE * SIZE).then_some(at + SIZE),
        ];
        beside
            .into_iter()
            .flatten()
            .any(|next| matches!((cells[at], cells[next]), (Some(a), Some(b)) if a != b))
    })
}

fn verdict(names: [&str; 2], meeting: &Meeting) -> String {
    let [a, b] = meeting.taken;
    match (meeting.met, meeting.cells) {
        _ if meeting.fused => "they grow together into one".into(),
        (_, [0, 0]) => "both die".into(),
        (_, [0, _]) if a + b == 0 => format!("{} dies on its own", names[0]),
        (_, [_, 0]) if a + b == 0 => format!("{} dies on its own", names[1]),
        (None, _) => "they never meet".into(),
        _ if a + b == 0 => "they stop where they meet".into(),
        _ if a > 3 * b => format!("{} grows over {}", names[0], names[1]),
        _ if b > 3 * a => format!("{} grows over {}", names[1], names[0]),
        _ => "they push each other back and forth".into(),
    }
}

fn report(label: &str, pair: [&Species; 2], rock: (f32, f32)) {
    let meeting = meet(pair, rock, SEED);
    let names = [pair[0].name.as_str(), pair[1].name.as_str()];
    let met = meeting
        .met
        .map_or("    -".into(), |year| format!("{year:>5}"));
    println!(
        "  {label:<23} {met}  {:>5} {:>5}  {:>5} {:>5}  {}",
        meeting.cells[0],
        meeting.cells[1],
        meeting.taken[0],
        meeting.taken[1],
        verdict(names, &meeting)
    );
}

fn heading(label: &str) {
    println!(
        "  {label:<23} {:>5}  {:>11}  {:>11}",
        "met", "cells held", "cells taken"
    );
}

fn main() {
    let species = Species::defaults();
    println!("Lichen territory");
    println!(
        "Two thalli {APART} cells apart, left for {YEARS} years on rock that suits all four.\n"
    );
    heading("first       second");
    for (i, first) in species.iter().enumerate() {
        for second in &species[i..] {
            let label = format!("{:<11} {}", first.name, second.name);
            report(&label, [first, second], ROCK);
        }
    }

    println!("\nA crust and a rosette again, on rock that holds less and less water:\n");
    heading("water holding");
    let pair = [&species[0], &species[1]];
    for holding in [0.8, 0.6, 0.5, 0.4, 0.3, 0.2] {
        report(&format!("{holding:.1}"), pair, (ROCK.0, holding));
    }
}
