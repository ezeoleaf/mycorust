use mycorust_world::{Map, Season};
use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::carbon::{carbon, yearly};
use crate::community::{Community, Config};
use crate::sky::{Climate, Day};
use crate::species::{Partner, Propagule, Species};
use crate::surface::Surface;

const CRUST: usize = 0;
const ROSETTE: usize = 1;
const BEARD: usize = 2;
const JELLY: usize = 3;

/// A spring day with this many three-hour showers, or dew if there are none.
fn day(showers: u32) -> Day {
    Day {
        season: Season::Spring,
        showers,
        shower_hours: 3.0,
        dew_hours: if showers == 0 { 3.0 } else { 0.0 },
        temperature: 10.0,
        daylight: 12.0,
    }
}

/// Nothing arriving from elsewhere, so that only what a test plants grows.
fn closed() -> Config {
    Config {
        arrivals_per_year: 0.0,
        ..Config::default()
    }
}

/// Rock with light and water enough for every default lichen but the jelly.
fn good_rock(size: usize) -> Surface {
    let mut surface = Surface::plain(size);
    surface.exposure.fill(0.6);
    surface.holding.fill(0.8);
    surface
}

fn cells_of(rock: &Community, thallus: usize) -> Vec<(usize, usize)> {
    let size = rock.size();
    (0..size)
        .flat_map(|x| (0..size).map(move |y| (x, y)))
        .filter(|&at| rock.owner[at] == thallus as u32 + 1)
        .collect()
}

#[test]
fn a_dry_day_changes_nothing() {
    let dry = Day {
        dew_hours: 0.0,
        ..day(0)
    };
    for species in Species::defaults() {
        let cell = carbon(&species, &dry, 0.5, 0.5, 0.0, 0.0);
        assert_eq!((cell.gain, cell.loss, cell.wet_hours), (0.0, 0.0, 0.0));
    }

    let never = Climate {
        showers_per_year: 0.0,
        dew_nights: 0.0,
        ..Climate::default()
    };
    let mut rng = StdRng::seed_from_u64(1);
    let mut rock = Community::new(
        Config {
            climate: never,
            ..closed()
        },
        Surface::plain(16),
    );
    rock.plant(ROSETTE, 8, 8).unwrap();
    let saved = rock.reserve[(8, 8)];
    rock.grow_years(5.0, &mut rng);
    assert_eq!(rock.thalli[0].cells, 1);
    assert_eq!(rock.reserve[(8, 8)], saved);
}

#[test]
fn dew_wakes_an_alga_but_not_a_cyanobacterium() {
    let dewy = day(0);
    let rosette = carbon(&Species::sun_rosette(), &dewy, 0.5, 0.5, 0.0, 0.0);
    let jelly = carbon(&Species::rain_jelly(), &dewy, 0.5, 0.5, 0.0, 0.0);
    assert!(rosette.wet_hours > 0.0 && rosette.gain > rosette.loss);
    assert_eq!(jelly.wet_hours, 0.0);
    assert!(carbon(&Species::rain_jelly(), &day(1), 0.5, 0.5, 0.0, 0.0).wet_hours > 3.0);
}

#[test]
fn sheltered_rock_stays_wet_longer() {
    let rosette = Species::sun_rosette();
    let wet = |exposure, holding| carbon(&rosette, &day(1), exposure, holding, 0.0, 0.0).wet_hours;
    assert!(wet(0.5, 0.8) > wet(0.5, 0.5));
    assert!(wet(0.5, 0.5) > wet(0.9, 0.5));
    // However many showers there are, a day has 24 hours.
    assert!(carbon(&rosette, &day(9), 0.1, 1.0, 0.0, 0.0).wet_hours <= 24.0);
}

#[test]
fn dirty_air_stops_photosynthesis_at_the_tolerance() {
    let rosette = Species::sun_rosette();
    let clean = carbon(&rosette, &day(1), 0.5, 0.5, 0.0, 0.0);
    let half = carbon(&rosette, &day(1), 0.5, 0.5, rosette.tolerance / 2.0, 0.0);
    let over = carbon(&rosette, &day(1), 0.5, 0.5, rosette.tolerance, 0.0);
    assert!((half.gain - clean.gain / 2.0).abs() < 1e-6);
    assert_eq!(over.gain, 0.0);
    assert_eq!(over.loss, clean.loss);
}

#[test]
fn ammonia_feeds_a_rosette_and_stops_a_beard() {
    let on = |species: &Species, ammonia: f32| carbon(species, &day(1), 0.5, 0.5, 0.0, ammonia);
    let crust = Species::map_crust();
    assert_eq!(on(&crust, 0.8).gain, on(&crust, 0.0).gain);

    let rosette = Species::sun_rosette();
    assert!(rosette.ammonia > 0.0);
    let fed = on(&rosette, 0.5).gain / on(&rosette, 0.0).gain;
    assert!((fed - (1.0 + 0.5 * rosette.ammonia)).abs() < 1e-5);

    for harmed in [Species::old_beard(), Species::rain_jelly()] {
        // A day with rain, for the jelly
        let clean = on(&harmed, 0.0);
        let stops = -1.0 / harmed.ammonia;
        assert!(stops > 0.0 && stops < 1.0, "{}", harmed.name);
        assert!((on(&harmed, stops / 2.0).gain - clean.gain / 2.0).abs() < 1e-5);
        assert_eq!(on(&harmed, stops).gain, 0.0);
        assert_eq!(on(&harmed, 1.0).gain, 0.0);
        // It still burns what it burnt
        assert_eq!(on(&harmed, 1.0).loss, clean.loss);
    }

    // Smoke takes its share of what ammonia leaves
    let both = carbon(&rosette, &day(1), 0.5, 0.5, rosette.tolerance / 2.0, 0.5).gain;
    assert!((both - on(&rosette, 0.5).gain / 2.0).abs() < 1e-5);
}

#[test]
fn every_default_species_has_rock_it_gains_on_and_rock_it_starves_on() {
    let climate = Climate::default();
    let mut rng = StdRng::seed_from_u64(3);
    let sky = climate.years(20, &mut rng);
    for species in Species::defaults() {
        let year =
            |exposure: f32, holding: f32| yearly(&species, &sky, exposure, holding, 0.0, 0.0).net();
        let sites = [0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 1.0]
            .into_iter()
            .flat_map(|exposure| [0.2, 0.5, 0.8].map(|holding| year(exposure, holding)));
        let (worst, best) = sites.fold((f32::MAX, f32::MIN), |(lo, hi), net| {
            (lo.min(net), hi.max(net))
        });
        assert!(best > 0.0, "{} gains nowhere", species.name);
        assert!(worst < 0.0, "{} gains everywhere", species.name);
    }
}

#[test]
fn a_thallus_grows_from_its_edge_in_one_piece() {
    let mut rng = StdRng::seed_from_u64(5);
    let config = Config {
        // Fragments would start thalli of their own.
        species: vec![Species {
            fecundity: 0.0,
            ..Species::sun_rosette()
        }],
        ..closed()
    };
    let mut rock = Community::new(config, good_rock(96));
    let thallus = rock.plant(0, 48, 48).unwrap();
    rock.grow_years(15.0, &mut rng);
    let young = cells_of(&rock, thallus);
    rock.grow_years(10.0, &mut rng);
    let old = cells_of(&rock, thallus);

    assert!(young.len() > 20, "{} cells after 15 years", young.len());
    assert!(old.len() > young.len());
    assert_eq!(old.len() as u32, rock.thalli[thallus].cells);
    // It keeps what it had, and every cell touches another: no cell was
    // dropped far from the rest.
    assert!(young.iter().all(|at| old.contains(at)));
    for &(x, y) in &old {
        let touching = old
            .iter()
            .any(|&(ox, oy)| (ox, oy) != (x, y) && ox.abs_diff(x) <= 1 && oy.abs_diff(y) <= 1);
        assert!(touching, "({x}, {y}) stands alone");
    }
    // A disc, give or take: no wider one way than about twice the other.
    let span = |pick: fn(&(usize, usize)) -> usize| {
        old.iter().map(pick).max().unwrap() - old.iter().map(pick).min().unwrap()
    };
    let (wide, tall) = (span(|at| at.0) as f32, span(|at| at.1) as f32);
    assert!(wide / tall < 2.0 && tall / wide < 2.0, "{wide} by {tall}");
}

#[test]
fn growth_widens_at_a_steadier_pace_than_area() {
    // Only a band behind the edge feeds it, so the width of a grown thallus
    // rises by about as much each decade while its area rises faster.
    let mut rng = StdRng::seed_from_u64(9);
    let mut rock = Community::new(
        Config {
            species: vec![Species {
                fecundity: 0.0,
                ..Species::sun_rosette()
            }],
            ..closed()
        },
        good_rock(200),
    );
    let thallus = rock.plant(0, 100, 100).unwrap();
    let mut widths = Vec::new();
    for _ in 0..3 {
        rock.grow_years(15.0, &mut rng);
        widths.push(rock.thalli[thallus].diameter());
    }
    let (first, second) = (widths[1] - widths[0], widths[2] - widths[1]);
    assert!(first > 5.0, "widths {widths:?}");
    assert!(second / first < 2.5, "widths {widths:?}");
}

#[test]
fn a_lichen_dies_where_the_air_is_too_dirty_for_it() {
    let mut rng = StdRng::seed_from_u64(2);
    // Open rock in air half as dirty again as the rosette can stand, and a
    // third as dirty as the crust can.
    let mut surface = good_rock(32);
    surface.exposure.fill(1.0);
    surface.pollution.fill(0.3);
    let mut rock = Community::new(closed(), surface);
    let rosette = rock.plant(ROSETTE, 8, 8).unwrap();
    let crust = rock.plant(CRUST, 24, 24).unwrap();
    rock.grow_years(30.0, &mut rng);
    assert_eq!(rock.thalli[rosette].cells, 0);
    assert!(rock.thalli[crust].cells > 1);
    // What died is still there as soil.
    assert!(rock.soil[(8, 8)] > 0.0);
    assert_eq!(rock.species_at(8, 8), None);
}

#[test]
fn a_farm_takes_the_beard_around_it_and_feeds_the_rosette() {
    // The same rock with a farm in the middle of it and without
    let grow = |farm: bool| {
        let mut rng = StdRng::seed_from_u64(2);
        let mut surface = good_rock(48);
        if farm {
            surface.manure(24.0, 24.0, 0.6, 4.0);
        }
        let mut rock = Community::new(closed(), surface);
        let near = rock.plant(BEARD, 20, 24).unwrap();
        let far = rock.plant(BEARD, 4, 44).unwrap();
        let rosette = rock.plant(ROSETTE, 28, 24).unwrap();
        rock.grow_years(15.0, &mut rng);
        [near, far, rosette].map(|thallus| rock.thalli[thallus].cells)
    };
    let [near, far, rosette] = grow(true);
    let [unharmed, _, unfed] = grow(false);
    assert_eq!(near, 0);
    assert!(far > 1 && unharmed > 1);
    assert!(
        rosette > unfed,
        "{rosette} cells by the farm, {unfed} with none"
    );
}

#[test]
fn spores_need_a_partner_and_fragments_do_not() {
    // Propagules of one lichen rain on a rock where its partner does not live
    // free, with or without a crust there that keeps the same alga.
    let settled = |propagule, host: bool| {
        let lichen = Species {
            propagule,
            ..Species::sun_rosette()
        };
        let quiet_crust = Species {
            fecundity: 0.0,
            ..Species::map_crust()
        };
        let mut rng = StdRng::seed_from_u64(4);
        let mut rock = Community::new(
            Config {
                species: vec![lichen, quiet_crust],
                arrivals_per_year: 4.0,
                free_partner: 0.0,
                ..Config::default()
            },
            good_rock(48),
        );
        if host {
            rock.plant(1, 24, 24).unwrap();
        }
        rock.grow_years(5.0, &mut rng);
        let reach = rock.config.partner_radius + 12;
        let new: Vec<_> = rock.thalli.iter().filter(|t| t.species == 0).collect();
        let by_host = new
            .iter()
            .all(|t| t.x.abs_diff(24) <= reach && t.y.abs_diff(24) <= reach);
        (new.len(), by_host)
    };
    assert_eq!(settled(Propagule::Spores, false).0, 0);
    // With a host, spores take beside it, and then beside each other.
    let (hosted, by_host) = settled(Propagule::Spores, true);
    assert!(hosted > 0, "no spore settled by the host");
    assert!(by_host, "a spore settled far from any partner");
    // Fragments bring their partner and settle anywhere.
    let (crumbs, by_host) = settled(Propagule::Fragments, false);
    assert!(crumbs > 5, "only {crumbs} fragments settled");
    assert!(!by_host);
}

#[test]
fn crusts_stop_where_they_meet_and_a_rosette_grows_over_them() {
    let mut rng = StdRng::seed_from_u64(6);
    let quiet = |species: Species| Species {
        fecundity: 0.0,
        ..species
    };
    let other_crust = Species {
        name: "Other crust".into(),
        ..Species::map_crust()
    };
    let mut rock = Community::new(
        Config {
            species: vec![
                quiet(Species::map_crust()),
                quiet(other_crust),
                quiet(Species::sun_rosette()),
            ],
            ..closed()
        },
        good_rock(72),
    );
    let left = rock.plant(0, 30, 36).unwrap();
    let right = rock.plant(1, 42, 36).unwrap();
    rock.grow_years(40.0, &mut rng);
    let (held_left, held_right) = (cells_of(&rock, left), cells_of(&rock, right));
    let meet = held_left.iter().any(|&(x, y)| {
        held_right
            .iter()
            .any(|&(ox, oy)| ox.abs_diff(x) <= 1 && oy.abs_diff(y) <= 1)
    });
    assert!(
        meet,
        "the crusts have not met: {} and {} cells",
        held_left.len(),
        held_right.len()
    );
    rock.grow_years(20.0, &mut rng);
    assert!(held_left
        .iter()
        .all(|&at| rock.owner[at] == left as u32 + 1));
    assert!(held_right
        .iter()
        .all(|&at| rock.owner[at] == right as u32 + 1));

    // A rosette set down in a corner still bare reaches them and pushes in.
    let rosette = rock.plant(2, 2, 2).expect("a bare corner");
    rock.grow_years(80.0, &mut rng);
    let taken = held_left
        .iter()
        .chain(&held_right)
        .filter(|&&at| rock.owner[at] == rosette as u32 + 1)
        .count();
    assert!(taken > 0, "the rosette took nothing");
}

#[test]
fn thalli_of_one_species_grow_together() {
    let mut rng = StdRng::seed_from_u64(14);
    let config = Config {
        species: vec![Species {
            fecundity: 0.0,
            ..Species::sun_rosette()
        }],
        ..closed()
    };
    let mut rock = Community::new(config, good_rock(48));
    let first = rock.plant(0, 18, 24).unwrap();
    let second = rock.plant(0, 30, 24).unwrap();
    rock.grow_years(20.0, &mut rng);
    let (kept, gone) = if rock.thalli[first].cells > 0 {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(rock.thalli[gone].cells, 0);
    assert_eq!(rock.census().species[0].thalli, 1);
    let held = cells_of(&rock, kept);
    assert_eq!(held.len() as u32, rock.thalli[kept].cells);
    assert!(held.contains(&(18, 24)) && held.contains(&(30, 24)));
}

#[test]
fn sharing_moves_carbon_without_making_any() {
    let mut rng = StdRng::seed_from_u64(8);
    let mut rock = Community::new(closed(), Surface::plain(64));
    rock.plant(ROSETTE, 32, 32).unwrap();
    rock.grow_years(20.0, &mut rng);
    let before: f32 = rock.reserve.iter().sum();
    let rates: Vec<_> = rock
        .config
        .species
        .iter()
        .map(|s| crate::carbon::Rates::new(s, &day(1)))
        .collect();
    for _ in 0..50 {
        rock.share(&rates);
    }
    let after: f32 = rock.reserve.iter().sum();
    assert!(
        (before - after).abs() < 1e-2 * before.abs().max(1.0),
        "{before} became {after}"
    );
}

#[test]
fn only_a_cyanobacterium_leaves_nitrogen() {
    let mut rng = StdRng::seed_from_u64(10);
    let mut surface = Surface::plain(48);
    surface.exposure.fill(0.4);
    surface.holding.fill(0.7);
    let mut rock = Community::new(closed(), surface);
    rock.plant(JELLY, 12, 24).unwrap();
    rock.plant(CRUST, 36, 24).unwrap();
    rock.grow_years(20.0, &mut rng);
    assert!(rock.nitrogen[(12, 24)] > 0.0);
    assert_eq!(rock.nitrogen[(36, 24)], 0.0);
    assert!(rock.soil[(12, 24)] > 0.0 && rock.soil[(36, 24)] > 0.0);
    assert_eq!(rock.config.species[JELLY].partner, Partner::Cyanobacterium);
    // Bare rock is left as it was.
    assert_eq!(rock.soil[(0, 0)], 0.0);
}

#[test]
fn the_census_adds_up() {
    let mut rng = StdRng::seed_from_u64(11);
    let surface = Surface::boulder(64, &mut rng);
    let rock_cells = surface.area();
    let mut garden = Community::new(
        Config {
            arrivals_per_year: 3.0,
            losses_per_year: 0.01,
            ..Config::default()
        },
        surface,
    );
    garden.grow_years(40.0, &mut rng);
    let census = garden.census();
    assert_eq!(census.years, 40.0);
    let covered: f32 = census.species.iter().map(|s| s.cover).sum();
    assert!((covered + census.bare - 1.0).abs() < 1e-4);
    assert!(covered > 0.05, "only {covered} of the rock is covered");
    let size = garden.size();
    let occupied = (0..size)
        .flat_map(|x| (0..size).map(move |y| (x, y)))
        .filter(|&at| garden.owner[at] != 0);
    let mut counted = 0;
    for at in occupied {
        assert!(garden.surface.rock[at], "lichen off the rock at {at:?}");
        counted += 1;
    }
    assert!((covered * rock_cells as f32 - counted as f32).abs() < 0.5);
    let alive: u32 = garden.thalli.iter().map(|t| t.cells).sum();
    assert_eq!(alive, counted);
}

#[test]
fn the_same_seed_grows_the_same_garden() {
    let grow = |seed| {
        let mut rng = StdRng::seed_from_u64(seed);
        let surface = Surface::boulder(48, &mut rng);
        let mut garden = Community::new(
            Config {
                arrivals_per_year: 3.0,
                ..Config::default()
            },
            surface,
        );
        garden.grow_years(25.0, &mut rng);
        (garden.census(), garden.thalli)
    };
    assert_eq!(grow(12), grow(12));
    assert_ne!(grow(12).1, grow(13).1);
}

#[test]
fn forgetting_the_dead_changes_nothing_that_grows() {
    let grow = |forgetful: bool| {
        let mut rng = StdRng::seed_from_u64(5);
        let surface = Surface::boulder(48, &mut rng);
        let mut garden = Community::new(
            Config {
                arrivals_per_year: 3.0,
                losses_per_year: 0.05,
                ..Config::default()
            },
            surface,
        );
        for _ in 0..6 {
            garden.grow_years(10.0, &mut rng);
            if forgetful {
                garden.forget_dead();
            }
        }
        garden
    };
    let (all, living) = (grow(false), grow(true));
    assert!(all.thalli.iter().any(|thallus| thallus.cells == 0));
    assert!(living.thalli.iter().all(|thallus| thallus.cells > 0));
    assert_eq!(all.census(), living.census());
    let alive: Vec<_> = all.thalli.iter().filter(|t| t.cells > 0).collect();
    assert_eq!(alive, living.thalli.iter().collect::<Vec<_>>());

    // Every cell still belongs to the thallus it belonged to
    let size = all.size();
    for at in (0..size).flat_map(|x| (0..size).map(move |y| (x, y))) {
        let thallus = |garden: &Community| match garden.owner[at] {
            0 => None,
            own => Some(garden.thalli[own as usize - 1].clone()),
        };
        assert_eq!(thallus(&all), thallus(&living), "at {at:?}");
    }
}

#[test]
fn a_map_becomes_ground_with_dirty_air_around_its_towns_and_farms() {
    let tokyo = Map::tokyo();
    let surface = Surface::from_map(&tokyo, (0.5, 8.0), (0.4, 6.0));
    let size = surface.size();
    assert_eq!(size, tokyo.grid_size);
    for x in 0..size {
        for y in 0..size {
            assert_eq!(surface.rock[(x, y)], !tokyo.water[(x, y)]);
            assert!((0.0..=1.0).contains(&surface.pollution[(x, y)]));
        }
    }
    let home = &tokyo.towns[tokyo.home];
    let at_home = surface.pollution[(home.x as usize, home.y as usize)];
    let cleanest = surface.pollution.iter().cloned().fold(f32::MAX, f32::min);
    assert!(at_home >= 0.5, "{at_home} in the middle of Tokyo");
    assert!(
        cleanest < 0.1,
        "{cleanest} at the cleanest place on the map"
    );

    // The farms leave ammonia and no smoke, the towns smoke and no ammonia
    assert!(!tokyo.farms.is_empty());
    for farm in &tokyo.farms {
        let ammonia = surface.ammonia[(farm.x as usize, farm.y as usize)];
        assert!(ammonia >= 0.3, "{ammonia} at {}", farm.name);
    }
    assert!(surface.ammonia[(home.x as usize, home.y as usize)] < 0.01);
    let no_farms = Surface::from_map(&tokyo, (0.5, 8.0), (0.0, 6.0));
    assert!(no_farms.ammonia.iter().all(|ammonia| *ammonia == 0.0));
    assert_eq!(no_farms.pollution, surface.pollution);

    let mut one = Surface::plain(40);
    one.pollute(20.0, 20.0, 0.8, 5.0);
    assert!(one.pollution[(20, 20)] > one.pollution[(25, 20)]);
    assert!(one.pollution[(25, 20)] > one.pollution[(35, 20)]);
    assert!(one.ammonia.iter().all(|ammonia| *ammonia == 0.0));

    // A farm spreads the same way, and both go when the air is cleared
    one.manure(10.0, 30.0, 0.8, 5.0);
    assert_eq!(one.ammonia[(10, 30)], one.pollution[(20, 20)]);
    assert!(one.ammonia[(10, 30)] > one.ammonia[(15, 30)]);
    let rock = one.exposure.clone();
    one.clear_air();
    assert!(one.pollution.iter().all(|smoke| *smoke == 0.0));
    assert!(one.ammonia.iter().all(|ammonia| *ammonia == 0.0));
    assert_eq!(one.exposure, rock);
}
