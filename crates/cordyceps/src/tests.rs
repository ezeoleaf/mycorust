use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::cadaver::{Cadaver, Stage};
use crate::colony::Task;
use crate::floor::Floor;
use crate::forest::{Config, Forest, Tally, NOON, STEPS_IN_DAY};
use crate::sky::Climate;
use crate::strain::Strain;

const SIZE: usize = 96;

fn rng(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed)
}

/// No spores arriving from elsewhere, so that only the fungus a test brings
/// in is there.
fn closed() -> Config {
    Config {
        arrivals_per_year: 0.0,
        ..Config::default()
    }
}

/// Rain every day of the year.
fn wet() -> Climate {
    Climate {
        rainy_days: 365.0,
        wet_season: 0.0,
        ..Climate::default()
    }
}

/// A colony that has foraged for two months, on its own.
fn settled(config: Config, rng: &mut StdRng) -> Forest {
    let mut forest = Forest::new(config, Floor::forest(SIZE, rng));
    forest.live_days(60, rng);
    forest
}

/// Gives the fungus to so many foragers of a settled colony and lives on
/// until it has killed them and their stalks have had time to grow.
fn after(strain: Strain, ants: u32, seed: u64) -> Forest {
    let mut rng = rng(seed);
    let config = Config {
        strain,
        climate: wet(),
        ..closed()
    };
    let mut forest = settled(config, &mut rng);
    for _ in 0..ants {
        forest.infect(&mut rng);
    }
    forest.live_days(90, &mut rng);
    forest
}

#[test]
fn a_colony_fills_its_nest_and_stays_there() {
    let mut rng = rng(1);
    let mut forest = Forest::new(closed(), Floor::forest(SIZE, &mut rng));
    forest.live_days(2 * 365, &mut rng);
    let size = forest.colony.size();
    assert!(size > 450 && size <= forest.config.capacity, "{size} ants");
    assert!(forest.colony.stores > 0.0);
    assert_eq!(forest.tally, Tally::default());
}

#[test]
fn foragers_lay_a_trail_from_the_food_to_the_nest() {
    let mut rng = rng(2);
    let forest = settled(closed(), &mut rng);
    let (x, y) = forest.busiest();
    assert!(forest.trail[(x, y)] > 0.9, "the best trail is a faint one");
    let marked = forest.trail.iter().filter(|scent| **scent > 0.5).count();
    assert!(marked > 30, "only {marked} cells of trail");
    // A trail is a line, not a stain all over the floor
    assert!(marked < SIZE * SIZE / 20, "{marked} cells of trail");
}

#[test]
fn a_colony_with_nothing_to_eat_starves() {
    let mut rng = rng(3);
    let mut forest = Forest::new(closed(), Floor::plain(SIZE));
    forest.live_days(365, &mut rng);
    assert!(forest.colony.size() < 20, "{} ants", forest.colony.size());
}

#[test]
fn the_same_seed_gives_the_same_forest() {
    let run = |seed| {
        let mut rng = rng(seed);
        let mut forest = settled(Config::default(), &mut rng);
        let (x, y) = forest.busiest();
        forest.hang(x, y);
        forest.live_days(300, &mut rng);
        (forest.census(), forest.tally.clone())
    };
    assert_eq!(run(7), run(7));
    assert_ne!(run(7), run(8));
}

#[test]
fn the_air_is_damper_in_a_thicket_and_drier_in_the_canopy() {
    let mut floor = Floor::plain(8);
    floor.damp[(1, 1)] = 1.0;
    floor.damp[(2, 2)] = 0.0;
    let forest = Forest::new(closed(), floor);
    let ordinary = forest.humidity(4, 4, 0.25);
    assert!(forest.humidity(1, 1, 0.25) > ordinary);
    assert!(forest.humidity(2, 2, 0.25) < ordinary);
    assert!(forest.humidity(4, 4, 15.0) < ordinary - 0.2);
    // The first metre is all much the same
    assert!(ordinary - forest.humidity(4, 4, 1.0) < 0.05);
}

#[test]
fn a_dead_ant_can_only_hang_over_the_floor() {
    let mut forest = Forest::new(closed(), Floor::plain(8));
    assert!(!forest.hang(8, 0));
    assert!(forest.hang(7, 0));
    assert_eq!(forest.cadavers.len(), 1);
    assert_eq!(forest.cadavers[0].stage, Stage::Fruiting);
    assert_eq!(forest.census().fruiting, 1);
}

#[test]
fn only_a_forager_can_catch_the_fungus() {
    let mut rng = rng(4);
    let mut forest = Forest::new(closed(), Floor::plain(8));
    assert!(!forest.infect(&mut rng), "nobody has left the nest yet");
    forest.live_days(1, &mut rng);
    let foragers = forest.colony.ants.len();
    assert!(foragers > 0);
    for _ in 0..foragers {
        assert!(forest.infect(&mut rng));
    }
    assert!(!forest.infect(&mut rng), "every forager has it already");
    assert_eq!(forest.census().infected as usize, foragers);
    assert_eq!(forest.tally.infections as usize, foragers);
}

#[test]
fn a_driven_ant_bites_at_noon_away_from_the_nest() {
    let mut rng = rng(5);
    let mut forest = settled(closed(), &mut rng);
    for _ in 0..40 {
        forest.infect(&mut rng);
    }
    let mut strayed = 0;
    for _ in 0..40 * STEPS_IN_DAY {
        let before = forest.tally.bitten;
        let step = forest.step;
        forest.step(&mut rng);
        if forest.tally.bitten > before {
            assert_eq!(step, NOON, "an ant bit at step {step}");
        }
        let straying = |ant: &&crate::colony::Ant| ant.task == Task::Straying;
        strayed += forest.colony.ants.iter().filter(straying).count();
    }
    // Some of the forty died of old age first
    let bitten = forest.tally.bitten;
    assert!(bitten > 20 && bitten <= 40, "{bitten} bit");
    assert_eq!((forest.tally.on_ground, forest.tally.at_home), (0, 0));
    assert_eq!(strayed as u32, bitten * forest.config.strain.stray);
    let height = forest.config.strain.height;
    for cadaver in &forest.cadavers {
        assert!(!forest.floor.at_nest(cadaver.x, cadaver.y));
        assert!((0.8 * height..1.2 * height).contains(&cadaver.height));
    }
}

#[test]
fn an_ant_that_is_not_driven_dies_at_home_or_on_the_ground() {
    let lazy = Strain {
        drives: 0.0,
        ..Strain::default()
    };
    let forest = after(lazy, 60, 6);
    let tally = &forest.tally;
    assert_eq!(tally.bitten, 0);
    assert!(tally.at_home + tally.on_ground > 30, "{tally:?}");
    assert!(tally.at_home > 0 && tally.on_ground > 0, "{tally:?}");
    assert_eq!(tally.fruited, 0);
    assert_eq!(forest.census().fruiting, 0);
}

#[test]
fn a_stalk_gets_ripe_a_hand_above_the_ground_but_not_on_it_or_in_the_canopy() {
    let at = |height| {
        let strain = Strain {
            height,
            ..Strain::default()
        };
        after(strain, 60, 7).tally
    };
    let (ground, leaf, canopy) = (at(0.0), at(0.25), at(15.0));
    assert!(leaf.fruited > 20, "{leaf:?}");
    assert_eq!(ground.fruited, 0, "{ground:?}");
    assert!(ground.lost * 10 > ground.bitten * 9, "{ground:?}");
    assert_eq!(canopy.fruited, 0, "{canopy:?}");
    assert!(canopy.dried > 15, "{canopy:?}");
}

#[test]
fn spores_fall_under_a_ripe_stalk_and_wider_from_higher_up() {
    let covered = |height| {
        let mut rng = rng(8);
        let config = Config {
            strain: Strain {
                height,
                ..Strain::default()
            },
            climate: wet(),
            hyperparasites: 0.0,
            founders: 0,
            ..closed()
        };
        let mut forest = Forest::new(config, Floor::plain(64));
        forest.hang(32, 32);
        forest.live_days(1, &mut rng);
        assert!(forest.spores[(32, 32)] > 0.0);
        let total: f32 = forest.spores.iter().sum();
        let cells = forest.spores.iter().filter(|spores| **spores > 0.0).count();
        (cells, total)
    };
    let (low, low_total) = covered(0.25);
    let (high, high_total) = covered(1.0);
    assert!(low > 10 && high > 3 * low, "{low} and {high} cells");
    // Much the same spores, only thinner
    assert!((low_total / high_total - 1.0).abs() < 0.3);
}

#[test]
fn spores_on_the_ground_do_not_last() {
    let mut rng = rng(9);
    let config = Config {
        climate: wet(),
        founders: 0,
        ..closed()
    };
    let mut forest = Forest::new(config, Floor::plain(32));
    forest.hang(16, 16);
    forest.live_days(5, &mut rng);
    forest.cadavers.clear();
    let left: f32 = forest.spores.iter().sum();
    assert!(left > 0.0);
    forest.live_days(5, &mut rng);
    assert!(forest.spores.iter().sum::<f32>() < left / 4.0);
    forest.live_days(60, &mut rng);
    assert_eq!(forest.spores.iter().sum::<f32>(), 0.0);
}

#[test]
fn a_hung_ant_gives_the_fungus_to_foragers_that_walk_under_her() {
    let mut rng = rng(10);
    let mut forest = settled(closed(), &mut rng);
    forest.live_days(120, &mut rng);
    assert_eq!(forest.tally.infections, 0);
    let (x, y) = forest.busiest();
    forest.hang(x, y);
    forest.live_days(120, &mut rng);
    assert!(forest.tally.infections > 0, "{:?}", forest.tally);
    assert!(forest.tally.bitten > 0, "{:?}", forest.tally);
}

#[test]
fn the_first_dead_hang_apart_beside_the_trails() {
    let mut rng = rng(13);
    let mut forest = settled(closed(), &mut rng);
    assert_eq!(forest.hang_by_trails(5, 8.0, &mut rng), 5);
    assert_eq!(forest.census().fruiting, 5);
    let dead = &forest.cadavers;
    for (index, one) in dead.iter().enumerate() {
        let near_a_trail = (0..SIZE)
            .flat_map(|x| (0..SIZE).map(move |y| (x, y)))
            .any(|(x, y)| {
                forest.trail[(x, y)] > 0.0 && x.abs_diff(one.x) <= 1 && y.abs_diff(one.y) <= 1
            });
        assert!(near_a_trail, "{one:?}");
        // Each is a step at most from a spot 8 cells from the others' spots
        for other in &dead[index + 1..] {
            let apart = (one.x as f32 - other.x as f32).hypot(one.y as f32 - other.y as f32);
            assert!(apart >= 8.0 - 2.0 * 2f32.sqrt(), "{one:?} {other:?}");
        }
    }

    // No trails, nowhere to hang them
    let mut bare = Forest::new(closed(), Floor::plain(SIZE));
    assert_eq!(bare.hang_by_trails(5, 8.0, &mut rng), 0);
    assert!(bare.cadavers.is_empty());
}

#[test]
fn another_fungus_takes_more_of_the_dead_where_they_hang_close() {
    let taken = |spread: usize| {
        let mut rng = rng(11);
        let config = Config {
            climate: wet(),
            founders: 0,
            ..closed()
        };
        let mut forest = Forest::new(config, Floor::plain(SIZE));
        let strain = forest.config.strain;
        for ant in 0..64 {
            let (x, y) = (ant % 8 * spread, ant / 8 * spread);
            forest.cadavers.push(Cadaver::new(x, y, 0.25, strain, 0));
        }
        forest.live_days(12, &mut rng);
        forest.tally.taken
    };
    let (crowded, apart) = (taken(1), taken(12));
    assert!(
        crowded > 3 * apart.max(1),
        "{crowded} crowded, {apart} apart"
    );
}

#[test]
fn a_census_counts_every_ant_and_every_dead_one() {
    let mut rng = rng(12);
    let mut forest = settled(Config::default(), &mut rng);
    let (x, y) = forest.busiest();
    forest.hang(x, y);
    forest.live_days(2 * 365, &mut rng);
    let census = forest.census();
    assert_eq!(census.workers + census.foragers, forest.colony.size());
    assert_eq!(
        (census.growing + census.fruiting + census.husks) as usize,
        forest.cadavers.len()
    );
    assert_eq!(census.days, 60 + 2 * 365);
    let tally = &forest.tally;
    assert!(tally.infections >= tally.bitten + tally.on_ground + tally.at_home);
    assert!(tally.bitten >= tally.fruited);
}
