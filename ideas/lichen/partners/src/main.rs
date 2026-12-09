//! Finding a partner: fragments against spores.
//!
//! A lichen is a fungus and an alga, and it can travel as either of two
//! things. A fragment is a crumb of the whole lichen: it carries both, but it
//! is heavy and falls close by. A spore is the fungus alone: there are many
//! and they blow anywhere, but one that lands has to find its alga there,
//! living free on the rock or inside a lichen it can take some from.
//!
//! Two lichens alike in everything but this are let loose on open rock, and
//! then asked to cross a gap they cannot grow over.

use mycorust_lichen::{Community, Config, Propagule, Species, Surface};
use rand::rngs::StdRng;
use rand::SeedableRng;

const SIZE: usize = 96;
/// Exposure and water holding of the rock.
const ROCK: (f32, f32) = (0.7, 0.8);
const SEED: u64 = 9;

/// Years on open rock at which the lichen is measured.
const OPEN_YEARS: [u32; 4] = [10, 20, 30, 40];
/// The gap: its first column, how wide it is, and how long the lichens get
/// to cross it.
const GAP: (usize, usize) = (36, 20);
const GAP_YEARS: u32 = 100;
/// Crusts already living on the far side in the last trial, and how many
/// years they have had it to themselves.
const HOSTS: usize = 4;
const HEAD_START: f32 = 20.0;

/// The beard of the default lichens, travelling one way or the other.
fn traveller(propagule: Propagule) -> Species {
    Species {
        name: match propagule {
            Propagule::Fragments => "fragments".into(),
            Propagule::Spores => "spores".into(),
        },
        propagule,
        ..Species::old_beard()
    }
}

fn rock() -> Surface {
    let mut surface = Surface::plain(SIZE);
    surface.exposure.fill(ROCK.0);
    surface.holding.fill(ROCK.1);
    surface
}

fn community(propagule: Propagule, free_partner: f32, surface: Surface) -> Community {
    // A crust that keeps the same alga and sends nothing out: somewhere for
    // a spore to find a partner.
    let host = Species {
        fecundity: 0.0,
        ..Species::map_crust()
    };
    let config = Config {
        species: vec![traveller(propagule), host],
        arrivals_per_year: 0.0,
        free_partner,
        ..Config::default()
    };
    Community::new(config, surface)
}

/// One thallus in the middle of open rock.
fn open(propagule: Propagule, free_partner: f32) {
    let mut rng = StdRng::seed_from_u64(SEED);
    let mut community = community(propagule, free_partner, rock());
    let middle = SIZE / 2;
    community.plant(0, middle, middle);
    let mut cover = Vec::new();
    let mut grown = 0;
    for years in OPEN_YEARS {
        community.grow_years((years - grown) as f32, &mut rng);
        grown = years;
        cover.push(community.census().species[0].cover);
    }
    let label = match propagule {
        Propagule::Fragments => "fragments".to_string(),
        Propagule::Spores if free_partner == 0.0 => "spores, no free partners".to_string(),
        Propagule::Spores => format!("spores, 1 in {:.0} finds one", 1.0 / free_partner),
    };
    print!("  {label:<28}");
    for cover in cover {
        print!(" {:>6.0}%", cover * 100.0);
    }
    println!(" {:>8}", community.thalli.len());
}

/// One thallus on the near side of a gap.
fn cross(label: &str, propagule: Propagule, free_partner: f32, hosts: bool) {
    let mut rng = StdRng::seed_from_u64(SEED);
    let mut surface = rock();
    let far = GAP.0 + GAP.1;
    for x in GAP.0..far {
        for y in 0..SIZE {
            surface.rock[(x, y)] = false;
        }
    }
    let far_cells = ((SIZE - far) * SIZE) as f32;
    let mut community = community(propagule, free_partner, surface);
    if hosts {
        for host in 0..HOSTS {
            let x = far + (SIZE - far) / 2;
            let y = SIZE * (2 * host + 1) / (2 * HOSTS);
            community.plant(1, x, y);
        }
        community.grow_years(HEAD_START, &mut rng);
    }
    community.plant(0, GAP.0 / 3, SIZE / 2);

    let across = |community: &Community| {
        (far..SIZE)
            .flat_map(|x| (0..SIZE).map(move |y| (x, y)))
            .filter(|(x, y)| community.species_at(*x, *y) == Some(0))
            .count()
    };
    let mut reached = None;
    for year in 1..=GAP_YEARS {
        community.grow_years(1.0, &mut rng);
        if reached.is_none() && across(&community) > 0 {
            reached = Some(year);
        }
    }
    let reached = reached.map_or("never".into(), |year| format!("year {year}"));
    println!(
        "  {label:<36} {reached:>9} {:>6.0}%",
        across(&community) as f32 / far_cells * 100.0
    );
}

fn main() {
    println!("Finding a partner\n");
    println!("One thallus in the middle of open rock: how much of the rock it covers as");
    println!("the years go by, and how many thalli it started on the way\n");
    print!("  {:<28}", "travelling as");
    for years in OPEN_YEARS {
        print!(" {:>7}", format!("{years} y"));
    }
    println!(" {:>8}", "thalli");
    open(Propagule::Fragments, 0.0);
    for free_partner in [0.0, 0.001, 0.01, 0.1] {
        open(Propagule::Spores, free_partner);
    }

    println!(
        "\nThe same thallus with {} cells of bare ground between it and more rock,",
        GAP.1
    );
    println!("{GAP_YEARS} years on:\n");
    println!("  {:<36} {:>9} {:>7}", "travelling as", "across", "cover");
    cross("fragments", Propagule::Fragments, 0.0, false);
    cross("spores, no free partners", Propagule::Spores, 0.0, false);
    cross("spores, 1 in 100 finds one", Propagule::Spores, 0.01, false);
    cross(
        "spores, none free but crusts across",
        Propagule::Spores,
        0.0,
        true,
    );
}
