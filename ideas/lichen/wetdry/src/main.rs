//! Wet and dry: the same rain, dealt out differently.
//!
//! A lichen is switched on by water and off by drying, and both the switching
//! and the staying wet cost it something. Here every sky drops the same hours
//! of rain in a year, as many short showers or as a few long ones, and each
//! of the default lichens is asked what a year of it leaves a cell on the
//! same rock. Then one of them is grown under three of the skies to see the
//! difference as width.

use mycorust_lichen::{yearly, Climate, Community, Config, Species, Surface};
use rand::rngs::StdRng;
use rand::SeedableRng;

/// Hours of rain in a year under every sky.
const RAIN_HOURS: f32 = 450.0;
/// How long one shower lasts under each sky, in hours.
const SHOWERS: [f32; 7] = [0.5, 1.0, 2.0, 3.0, 6.0, 12.0, 24.0];
/// Years of weather each number is averaged over.
const SKIES: u32 = 40;
/// Exposure and water holding of the rock: a place all four can live on
/// under the default sky.
const ROCK: (f32, f32) = (0.55, 0.7);
/// The skies the rosette is grown under, by the length of their showers, and
/// for how long.
const GROWN: [f32; 3] = [1.0, 3.0, 12.0];
const YEARS: f32 = 30.0;

fn sky(shower_hours: f32, dew: bool) -> Climate {
    let usual = Climate::default();
    Climate {
        showers_per_year: RAIN_HOURS / shower_hours,
        shower_hours,
        dew_nights: if dew { usual.dew_nights } else { 0.0 },
        ..usual
    }
}

fn table(species: &[Species], dew: bool, rng: &mut StdRng) {
    print!("{:>8} {:>8}", "showers", "hours");
    for lichen in species {
        print!("  {:>11}", lichen.name);
    }
    println!();
    let mut best = vec![(f32::MIN, 0.0); species.len()];
    for hours in SHOWERS {
        let climate = sky(hours, dew);
        let days = climate.years(SKIES, rng);
        print!("{:>8.0} {:>8.1}", climate.showers_per_year, hours);
        for (lichen, best) in species.iter().zip(&mut best) {
            let net = yearly(lichen, &days, ROCK.0, ROCK.1, 0.0, 0.0).net();
            if net > best.0 {
                *best = (net, hours);
            }
            print!("  {net:>+11.2}");
        }
        println!();
    }
    print!("{:>17}", "best showers");
    for (_, hours) in best {
        print!("  {:>9.1} h", hours);
    }
    println!();
}

fn main() {
    let mut rng = StdRng::seed_from_u64(11);
    let species = Species::defaults();
    println!("Lichen wet and dry");
    println!("{RAIN_HOURS} hours of rain a year, as showers of different lengths.");
    println!("Carbon one cell is left with after a year, in cells of lichen:\n");
    println!("With dew on three rainless nights in ten");
    table(&species, true, &mut rng);
    println!("\nWith no dew at all");
    table(&species, false, &mut rng);

    println!("\nWidth of one Sun rosette after {YEARS} years, in cells:");
    for hours in GROWN {
        let rosette = Species {
            fecundity: 0.0,
            ..Species::sun_rosette()
        };
        let mut surface = Surface::plain(160);
        surface.exposure.fill(ROCK.0);
        surface.holding.fill(ROCK.1);
        let config = Config {
            species: vec![rosette],
            climate: sky(hours, true),
            arrivals_per_year: 0.0,
            ..Config::default()
        };
        let mut rock = Community::new(config, surface);
        let thallus = rock.plant(0, 80, 80).expect("bare rock");
        rock.grow_years(YEARS, &mut rng);
        let width = rock.thalli[thallus].diameter();
        println!("  {hours:>4.1} h showers  {width:>6.1}");
    }
}
