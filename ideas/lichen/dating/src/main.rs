//! Dating a surface by its largest lichen.
//!
//! After a slow start a crust grows outwards at a steady pace, so the widest
//! one on a rock says how long the rock has lain bare: a moraine, a rockfall,
//! a gravestone. The pace is read off surfaces whose age is known, and then
//! used on one whose age is not. Here the surfaces of known age and the unknown one come out of
//! the same model, so the true age is there to compare with, and the unknown
//! surface can be made to differ from the known ones in the ways a real one
//! does.

use mycorust_lichen::{Climate, Community, Config, Species, Surface};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 128;
/// Exposure and water holding of the rock the pace is measured on.
const ROCK: (f32, f32) = (0.55, 0.7);
/// Ages of the surfaces the pace is measured on, in years, and how many
/// there are of each.
const KNOWN: [u32; 5] = [15, 30, 45, 60, 75];
const SURFACES: u64 = 4;
/// The age to find.
const UNKNOWN: u32 = 50;

/// One kind of surface to date.
struct Site {
    name: &'static str,
    size: usize,
    exposure: f32,
    climate: Climate,
    /// Whether the other default lichens grow there too.
    crowded: bool,
    /// Fragments of each lichen that arrive in a year.
    arrivals_per_year: f32,
    losses_per_year: f32,
}

impl Site {
    fn calibration() -> Self {
        Self {
            name: "the same as the known ones",
            size: SIZE,
            exposure: ROCK.0,
            climate: Climate::default(),
            crowded: false,
            arrivals_per_year: Config::default().arrivals_per_year,
            losses_per_year: 0.0,
        }
    }

    /// Width of the largest crust on such a surface at each of some ages, in
    /// cells.
    fn largest(&self, ages: &[u32], seed: u64) -> Vec<f32> {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut surface = Surface::plain(self.size);
        surface.exposure.fill(self.exposure);
        surface.holding.fill(ROCK.1);
        let species = if self.crowded {
            Species::defaults()
        } else {
            vec![Species::map_crust()]
        };
        let config = Config {
            species,
            climate: self.climate.clone(),
            arrivals_per_year: self.arrivals_per_year,
            losses_per_year: self.losses_per_year,
            ..Config::default()
        };
        let mut community = Community::new(config, surface);
        let mut grown = 0;
        ages.iter()
            .map(|age| {
                community.grow_years((age - grown) as f32, &mut rng);
                grown = *age;
                widest(&community)
            })
            .collect()
    }

    /// The same, averaged over a few surfaces.
    fn mean_largest(&self, ages: &[u32], seed: u64) -> Vec<f32> {
        let mut mean = vec![0.0; ages.len()];
        for surface in 0..SURFACES {
            for (mean, width) in mean.iter_mut().zip(self.largest(ages, seed + surface)) {
                *mean += width / SURFACES as f32;
            }
        }
        mean
    }
}

/// Width of the widest crust, the first species of the community: across the
/// largest circle around the point a thallus started from that is crust all
/// through. Measured so, a thallus gains nothing by growing together with
/// its neighbours, which a surveyor leaves out as well.
fn widest(community: &Community) -> f32 {
    let size = community.size();
    let crust = |x: usize, y: usize| community.species_at(x, y) == Some(0);
    let others: Vec<(f32, f32)> = (0..size * size)
        .map(|at| (at / size, at % size))
        .filter(|(x, y)| !crust(*x, *y))
        .map(|(x, y)| (x as f32, y as f32))
        .collect();
    community
        .thalli
        .iter()
        .filter(|thallus| crust(thallus.x, thallus.y))
        .map(|thallus| {
            let (x, y) = (thallus.x as f32, thallus.y as f32);
            let edge = (x.min(y) + 1.0).min(size as f32 - x.max(y));
            let nearest = others
                .iter()
                .map(|(ox, oy)| (ox - x).hypot(oy - y))
                .fold(edge, f32::min);
            2.0 * nearest - 1.0
        })
        .fold(0.0, f32::max)
}

/// The age a width stands for, read off the line through the known surfaces
/// on either side of it.
fn age_of(width: f32, curve: &[(f32, f32)]) -> f32 {
    let last = curve.len() - 2;
    let segment = (0..last).find(|i| width < curve[i + 1].1).unwrap_or(last);
    let ((age, narrow), (older, wide)) = (curve[segment], curve[segment + 1]);
    age + (older - age) * (width - narrow) / (wide - narrow).max(1e-3)
}

fn main() {
    println!("Dating a surface by its largest lichen\n");
    println!("Surfaces of known age:\n");
    println!("{:>6} {:>8}", "years", "widest");
    let known = Site::calibration().mean_largest(&KNOWN, 100);
    let curve: Vec<(f32, f32)> = KNOWN.iter().map(|age| *age as f32).zip(known).collect();
    for (age, width) in &curve {
        println!("{age:>6.0} {width:>8.1}");
    }
    let (before, last) = (curve[curve.len() - 2], curve[curve.len() - 1]);
    println!(
        "\nOnce it is going, the widest crust gains {:.1} cells a year.\n",
        (last.1 - before.1) / (last.0 - before.0)
    );

    let usual = Site::calibration();
    let sites = [
        Site::calibration(),
        Site {
            name: "shadier rock",
            exposure: 0.4,
            ..Site::calibration()
        },
        Site {
            name: "a sunnier, windier face",
            exposure: 0.8,
            ..Site::calibration()
        },
        Site {
            name: "a drier sky, a third less rain",
            climate: Climate {
                showers_per_year: usual.climate.showers_per_year * 2.0 / 3.0,
                ..usual.climate.clone()
            },
            ..Site::calibration()
        },
        Site {
            name: "other lichens growing there too",
            crowded: true,
            ..Site::calibration()
        },
        Site {
            name: "one thallus in fifty lost a year",
            losses_per_year: 0.02,
            ..Site::calibration()
        },
        Site {
            // As much smaller a target for whatever drifts by.
            name: "a boulder a sixteenth the area",
            size: SIZE / 4,
            arrivals_per_year: usual.arrivals_per_year / 16.0,
            ..Site::calibration()
        },
    ];
    println!("A surface {UNKNOWN} years old, dated with that pace:\n");
    println!(
        "{:<34} {:>7} {:>7} {:>7}",
        "the surface", "widest", "dated", "error"
    );
    for site in sites {
        let width = site.mean_largest(&[UNKNOWN], 200)[0];
        if width < 1.0 {
            println!("{:<34} {width:>7.1}  no crust to measure", site.name);
            continue;
        }
        let dated = age_of(width, &curve);
        println!(
            "{:<34} {width:>7.1} {dated:>7.0} {:>+7.0}",
            site.name,
            dated - UNKNOWN as f32
        );
    }
}
