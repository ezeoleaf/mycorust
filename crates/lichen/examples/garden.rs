//! A rock garden without a window.
//!
//! Lets the four default lichens settle a bare boulder for a century, prints
//! a count every ten years and, at the end, the boulder as letters: one for
//! each species, a dot for bare rock.
//!
//!     cargo run --release -p mycorust-lichen --example garden [seed] [years]

use mycorust_lichen::{Community, Config, Surface};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 128;
/// Cells of the boulder that share one letter of the picture.
const BLOCK: usize = 2;

fn main() {
    let mut args = std::env::args().skip(1);
    let seed = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let years = args.next().and_then(|s| s.parse().ok()).unwrap_or(100);
    let mut rng = StdRng::seed_from_u64(seed);
    let mut garden = Community::new(Config::default(), Surface::boulder(SIZE, &mut rng));

    let names: Vec<String> = garden
        .config
        .species
        .iter()
        .map(|s| s.name.clone())
        .collect();
    println!("Share of the rock each lichen covers, and how many of it there are\n");
    print!("{:>5}", "year");
    for name in &names {
        print!("  {name:>16}");
    }
    println!("  {:>5}", "bare");
    for decade in 1..=years / 10 {
        garden.grow_years(10.0, &mut rng);
        let census = garden.census();
        print!("{:>5}", decade * 10);
        for standing in &census.species {
            print!("  {:>9.1}% {:>5}", standing.cover * 100.0, standing.thalli);
        }
        println!("  {:>4.0}%", census.bare * 100.0);
    }

    println!();
    for y in (0..SIZE).step_by(BLOCK) {
        let row: String = (0..SIZE)
            .step_by(BLOCK)
            .map(|x| match garden.species_at(x, y) {
                Some(species) => names[species].chars().next().unwrap_or('?'),
                None if garden.surface.rock[(x, y)] => '.',
                None => ' ',
            })
            .collect();
        println!("{}", row.trim_end());
    }
}
