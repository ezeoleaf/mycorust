//! How fast each of the default lichens grows on its own.
//!
//! Prints, for every species, what a year of the default sky leaves a cell of
//! it on rock all four can live on, and how wide one thallus alone on that
//! rock is as the decades pass. `niches` shows the rock each prefers.
//!
//!     cargo run --release -p mycorust-lichen --example growth

use mycorust_lichen::{yearly, Climate, Community, Config, Species, Surface};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 256;
const YEARS: [f32; 5] = [10.0, 20.0, 40.0, 60.0, 80.0];
/// Years of weather each yearly balance is averaged over.
const SKIES: u32 = 50;
/// Exposure and water holding of the rock.
const ROCK: (f32, f32) = (0.55, 0.7);

fn main() {
    let climate = Climate::default();
    let mut rng = StdRng::seed_from_u64(7);
    let sky = climate.years(SKIES, &mut rng);
    println!(
        "{:<12} {:>6} {:>6} {:>6}  diameter in cells after {YEARS:?} years",
        "", "gain", "loss", "net"
    );
    for species in Species::defaults() {
        let year = yearly(&species, &sky, ROCK.0, ROCK.1, 0.0, 0.0);
        let mut surface = Surface::plain(SIZE);
        surface.exposure.fill(ROCK.0);
        surface.holding.fill(ROCK.1);
        let config = Config {
            // No fragments: they would start thalli of their own in the way.
            species: vec![Species {
                fecundity: 0.0,
                ..species.clone()
            }],
            arrivals_per_year: 0.0,
            ..Config::default()
        };
        let mut rock = Community::new(config, surface);
        let thallus = rock.plant(0, SIZE / 2, SIZE / 2).expect("bare rock");
        let mut widths = Vec::new();
        let mut grown = 0.0;
        for until in YEARS {
            rock.grow_years(until - grown, &mut rng);
            grown = until;
            widths.push(format!("{:6.1}", rock.thalli[thallus].diameter()));
        }
        println!(
            "{:<12} {:6.2} {:6.2} {:6.2}  {}",
            species.name,
            year.gain,
            year.loss,
            year.net(),
            widths.join(" ")
        );
    }
}
