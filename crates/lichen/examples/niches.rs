//! Where each of the default lichens can live.
//!
//! Prints, for every species, what a year of the default sky leaves one cell
//! of it, in cells of lichen, on rock from shaded to exposed and from bare to
//! water holding. Below zero it starves there.
//!
//!     cargo run --release -p mycorust-lichen --example niches

use mycorust_lichen::{yearly, Climate, Species};
use rand::rngs::StdRng;
use rand::SeedableRng;

/// Years of weather each number is averaged over.
const SKIES: u32 = 40;
const EXPOSURES: [f32; 7] = [0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 1.0];
const HOLDINGS: [f32; 4] = [0.2, 0.4, 0.6, 0.8];

fn main() {
    let climate = Climate::default();
    let mut rng = StdRng::seed_from_u64(7);
    let sky = climate.years(SKIES, &mut rng);
    for species in Species::defaults() {
        println!("{}", species.name);
        print!("  holding \\ exposure");
        for exposure in EXPOSURES {
            print!("{exposure:>7.2}");
        }
        println!();
        for holding in HOLDINGS {
            print!("  {holding:>18.1}");
            for exposure in EXPOSURES {
                let net = yearly(&species, &sky, exposure, holding, 0.0, 0.0).net();
                print!("{net:>7.2}");
            }
            println!();
        }
        println!();
    }
}
