//! The cordyceps garden of the page: the `cordyceps_*` exports over
//! `mycorust-cordyceps`.
//!
//! `cordyceps_render` copies the garden into its render buffers. Those with
//! one record per cell go row by row (`y * size + x`).

use std::cell::RefCell;

use mycorust_cordyceps::{Config, Floor, Forest, Stage, Task, STEPS_IN_DAY};
use rand::rngs::StdRng;
use rand::SeedableRng;

/// Side of the square of forest floor, in cells.
const GRID: usize = 96;

/// Days the colony forages for before the page sees it, so that its trails
/// are there, and the dead ants with a ripe stalk that then hang beside them.
const SETTLE: u32 = 40;
const FIRST_DEAD: usize = 5;
/// Cells between two of those dead ants, at least.
const APART: f32 = 8.0;

/// Fewest and most rainy days in a year the page may ask for.
const RAINY_DAYS: (f32, f32) = (40.0, 330.0);

/// Places with food there may be at once.
const MAX_FOOD: usize = 8;
/// Cells from the middle of the nest within which no food can be put down.
const DOORSTEP: f32 = 8.0;
/// Cells from a place with food within which a tap is on it.
const NEAR: f32 = 4.0;

// What a forager is doing, in the `ants` buffer, and how far a dead ant has
// got, in the `dead` buffer. The numbers are part of the ABI.
const WALKING: f32 = 0.0;
const LOADED: f32 = 1.0;
const CARRYING: f32 = 2.0;
const STRAYING: f32 = 3.0;

const GROWING: f32 = 0.0;
const RIPE: f32 = 1.0;
const SPENT: f32 = 2.0;
const TAKEN: f32 = 3.0;
const DRIED: f32 = 4.0;

/// Counts in the one record of the `census` buffer.
const COUNTS: usize = 12;

/// What the page draws. `cordyceps_render` refills what changes by the step;
/// the floor and the nest are listed once and the food whenever some is put
/// down or taken away.
#[derive(Default)]
struct Frame {
    ground: Vec<f32>, // trail (0 to 1), spores; one per cell
    ants: Vec<f32>,   // x, y, what she is doing; the foragers outside the nest
    dead: Vec<f32>,   // x, y, how far she has got; every dead ant still hanging
    // The colony, its foragers, those with the fungus, dead ants with a
    // growing stalk, with a ripe one, husks; then since the garden began:
    // ants that caught the fungus, that bit, stalks that got ripe, dead ants
    // taken by another fungus, dried out, lost
    census: Vec<f32>,
    floor: Vec<f32>, // how damp the undergrowth keeps the air, 0 to 1; one per cell
    nest: Vec<f32>,  // x, y of the middle of the nest
    food: Vec<f32>,  // x, y of each place with food
}

struct Garden {
    forest: Forest,
    rng: StdRng,
    frame: Frame,
}

thread_local! {
    static GARDEN: RefCell<Option<Garden>> = const { RefCell::new(None) };
}

/// Run `f` on the garden; `None` before the first `cordyceps_new`.
fn with_garden<T>(f: impl FnOnce(&mut Garden) -> T) -> Option<T> {
    GARDEN.with(|garden| garden.borrow_mut().as_mut().map(f))
}

impl Garden {
    fn new(seed: u32) -> Self {
        let mut rng = StdRng::seed_from_u64(seed as u64);
        let floor = Floor::forest(GRID, &mut rng);
        let config = Config::default();
        let arrivals = config.arrivals_per_year;
        let mut forest = Forest::new(config, floor);

        // The fungus comes only once the trails are there
        forest.config.arrivals_per_year = 0.0;
        forest.live_days(SETTLE, &mut rng);
        forest.config.arrivals_per_year = arrivals;

        // The undergrowth and the nest never change, so they are listed once
        let mut frame = Frame::default();
        for y in 0..GRID {
            for x in 0..GRID {
                frame.floor.push(forest.floor.damp[(x, y)]);
            }
        }
        frame
            .nest
            .extend([forest.floor.nest.0, forest.floor.nest.1]);

        forest.hang_by_trails(FIRST_DEAD, APART, &mut rng);
        let mut garden = Self { forest, rng, frame };
        garden.list_food();
        garden.render();
        garden
    }

    /// The cell a position is in, or `None` for one outside the square or not a number.
    fn cell(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let size = self.forest.size() as f32;
        let inside = (0.0..size).contains(&x) && (0.0..size).contains(&y);
        inside.then_some((x as usize, y as usize))
    }

    fn list_food(&mut self) {
        self.frame.food.clear();
        for food in &self.forest.floor.food {
            self.frame.food.extend([food.0, food.1]);
        }
    }

    fn step(&mut self, steps: u32) {
        for _ in 0..steps {
            self.forest.step(&mut self.rng);
        }
    }

    fn render(&mut self) {
        let Self { forest, frame, .. } = self;
        let size = forest.size();

        frame.ground.resize(size * size * 2, 0.0);
        for x in 0..size {
            for y in 0..size {
                let record = 2 * (y * size + x);
                frame.ground[record] = forest.trail[(x, y)];
                frame.ground[record + 1] = forest.spores[(x, y)];
            }
        }

        frame.ants.clear();
        for ant in &forest.colony.ants {
            let doing = match (ant.task, ant.infection) {
                (Task::Resting, _) => continue,
                (Task::Straying, _) => STRAYING,
                (_, Some(_)) => CARRYING,
                _ if ant.loaded => LOADED,
                _ => WALKING,
            };
            frame
                .ants
                .extend([ant.x as f32 + 0.5, ant.y as f32 + 0.5, doing]);
        }

        frame.dead.clear();
        for cadaver in &forest.cadavers {
            let stage = match cadaver.stage {
                Stage::Growing => GROWING,
                Stage::Fruiting => RIPE,
                Stage::Spent => SPENT,
                Stage::Taken => TAKEN,
                Stage::Dried => DRIED,
                // She hangs no longer
                Stage::Lost => continue,
            };
            let (x, y) = cadaver.spot();
            frame.dead.extend([x, y, stage]);
        }

        let census = forest.census();
        let tally = &forest.tally;
        let counts: [u32; COUNTS] = [
            forest.colony.size(),
            census.foragers,
            census.infected,
            census.growing,
            census.fruiting,
            census.husks,
            tally.infections,
            tally.bitten,
            tally.fruited,
            tally.taken,
            tally.dried,
            tally.lost,
        ];
        frame.census.clear();
        frame.census.extend(counts.map(|count| count as f32));
    }
}

/// Start a new garden from `seed`, replacing the current one: a colony that
/// has foraged for some weeks, and the first dead ants with a ripe stalk
/// beside its trails. No ant has the fungus in her yet.
#[no_mangle]
pub extern "C" fn cordyceps_new(seed: u32) {
    GARDEN.with(|garden| *garden.borrow_mut() = Some(Garden::new(seed)));
}

/// Side of the square of forest floor, in cells; 0 before `cordyceps_new`.
#[no_mangle]
pub extern "C" fn cordyceps_grid_size() -> u32 {
    with_garden(|g| g.forest.size() as u32).unwrap_or(0)
}

/// Steps in a day: an ant walks one cell in a step, and the fungus bites at
/// the middle one.
#[no_mangle]
pub extern "C" fn cordyceps_steps_in_day() -> u32 {
    STEPS_IN_DAY
}

/// Live through `steps` steps.
#[no_mangle]
pub extern "C" fn cordyceps_step(steps: u32) {
    with_garden(|g| g.step(steps));
}

/// Days since the page first saw the garden, with the part of today that is
/// over.
#[no_mangle]
pub extern "C" fn cordyceps_days() -> f32 {
    with_garden(|g| {
        let today = g.forest.step as f32 / STEPS_IN_DAY as f32;
        g.forest.day.saturating_sub(SETTLE) as f32 + today
    })
    .unwrap_or(0.0)
}

/// Days with rain in a year.
#[no_mangle]
pub extern "C" fn cordyceps_rainy_days() -> f32 {
    with_garden(|g| g.forest.config.climate.rainy_days).unwrap_or(0.0)
}

/// Make it rain this often from now on, within what the garden allows.
#[no_mangle]
pub extern "C" fn cordyceps_set_rainy_days(per_year: f32) {
    with_garden(|g| {
        if per_year.is_finite() {
            g.forest.config.climate.rainy_days = per_year.clamp(RAINY_DAYS.0, RAINY_DAYS.1);
        }
    });
}

/// Hang a dead ant with a ripe stalk over a spot. Returns 1 if she hangs:
/// only over the floor, and not over the nest.
#[no_mangle]
pub extern "C" fn cordyceps_hang(x: f32, y: f32) -> u32 {
    with_garden(|g| {
        let Some((x, y)) = g.cell(x, y) else {
            return 0;
        };
        (!g.forest.floor.at_nest(x, y) && g.forest.hang(x, y)) as u32
    })
    .unwrap_or(0)
}

/// Put food that does not run out on a spot, until it is taken away. Returns
/// 1 if it is there: only so many places have room, and none on the doorstep
/// of the nest.
#[no_mangle]
pub extern "C" fn cordyceps_feed(x: f32, y: f32) -> u32 {
    with_garden(|g| {
        let floor = &g.forest.floor;
        let from_nest = (x - floor.nest.0).hypot(y - floor.nest.1);
        if g.cell(x, y).is_none() || from_nest < DOORSTEP || floor.food.len() >= MAX_FOOD {
            return 0;
        }
        g.forest.floor.food.push((x, y));
        g.list_food();
        1
    })
    .unwrap_or(0)
}

/// Take away the food nearest to a spot, if some is near it. Returns 1 if
/// some was. The trail to it fades by itself.
#[no_mangle]
pub extern "C" fn cordyceps_clear(x: f32, y: f32) -> u32 {
    with_garden(|g| {
        let food = &mut g.forest.floor.food;
        let away = |at: &(f32, f32)| (at.0 - x).hypot(at.1 - y);
        let nearest = food.iter().map(away).enumerate();
        let Some((index, _)) = nearest
            .filter(|(_, away)| *away <= NEAR)
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            return 0;
        };
        food.remove(index);
        g.list_food();
        1
    })
    .unwrap_or(0)
}

/// Copy the garden into the render buffers.
#[no_mangle]
pub extern "C" fn cordyceps_render() {
    with_garden(Garden::render);
}

buffers! {
    with_garden:
    ground[2] => cordyceps_ground_ptr, cordyceps_ground_len;
    ants[3] => cordyceps_ants_ptr, cordyceps_ants_len;
    dead[3] => cordyceps_dead_ptr, cordyceps_dead_len;
    census[12] => cordyceps_census_ptr, cordyceps_census_len;
    floor[1] => cordyceps_floor_ptr, cordyceps_floor_len;
    nest[2] => cordyceps_nest_ptr, cordyceps_nest_len;
    food[2] => cordyceps_food_ptr, cordyceps_food_len;
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELLS: usize = GRID * GRID;
    const DAY: u32 = STEPS_IN_DAY;
    // Where the counts are in the census
    const COLONY: usize = 0;
    const FORAGERS: usize = 1;
    const INFECTED: usize = 2;
    const RIPE_STALKS: usize = 4;
    const INFECTIONS: usize = 6;
    const BITTEN: usize = 7;

    fn frame<T>(read: impl FnOnce(&Frame) -> T) -> T {
        cordyceps_render();
        with_garden(|g| read(&g.frame)).expect("a garden")
    }

    fn census(count: usize) -> f32 {
        frame(|f| f.census[count])
    }

    /// The trail and the spores on a cell, read the way the page reads them.
    fn ground(x: usize, y: usize) -> [f32; 2] {
        frame(|f| [0, 1].map(|part| f.ground[2 * (y * GRID + x) + part]))
    }

    /// A garden with no dead ant in it and no spore on its way.
    fn clean(seed: u32) {
        cordyceps_new(seed);
        with_garden(|g| {
            g.forest.cadavers.clear();
            g.forest.config.arrivals_per_year = 0.0;
        });
        cordyceps_render();
    }

    #[test]
    fn nothing_happens_before_a_garden_exists() {
        cordyceps_step(10);
        cordyceps_set_rainy_days(300.0);
        cordyceps_render();
        assert_eq!(cordyceps_hang(60.0, 20.0), 0);
        assert_eq!(cordyceps_feed(60.0, 20.0), 0);
        assert_eq!(cordyceps_clear(60.0, 20.0), 0);
        assert_eq!(cordyceps_grid_size(), 0);
        assert_eq!(cordyceps_days(), 0.0);
        assert_eq!(cordyceps_rainy_days(), 0.0);
        assert_eq!(cordyceps_ground_len(), 0);
        assert!(cordyceps_ground_ptr().is_null());
        // The length of a day is the engine's, garden or none
        assert_eq!(cordyceps_steps_in_day(), DAY);
    }

    #[test]
    fn a_new_garden_has_trails_and_the_first_dead_ants_beside_them() {
        cordyceps_new(7);
        assert_eq!(cordyceps_grid_size() as usize, GRID);
        assert_eq!(cordyceps_days(), 0.0);
        assert_eq!(cordyceps_rainy_days(), 200.0);
        for len in [cordyceps_ground_len(), cordyceps_floor_len()] {
            assert_eq!(len as usize, CELLS);
        }
        assert_eq!(cordyceps_census_len(), 1);
        assert_eq!(cordyceps_nest_len(), 1);
        assert_eq!(cordyceps_food_len(), 4);
        assert_eq!(cordyceps_dead_len() as usize, FIRST_DEAD);
        assert!(!cordyceps_ground_ptr().is_null());

        frame(|f| {
            assert_eq!(f.census.len(), COUNTS);
            assert!(f.floor.iter().all(|damp| (0.0..=1.0).contains(damp)));
            assert_eq!(f.nest, [GRID as f32 / 2.0, GRID as f32 / 2.0]);
            // A colony that has grown, and no fungus in any ant
            assert!(f.census[COLONY] > 400.0, "{} ants", f.census[COLONY]);
            assert_eq!(f.census[INFECTED], 0.0);
            assert_eq!(f.census[RIPE_STALKS], FIRST_DEAD as f32);
            assert!(f.census[INFECTIONS..].iter().all(|&count| count == 0.0));

            let cells = f.ground.as_chunks::<2>().0;
            assert!(cells.iter().all(|c| (0.0..=1.0).contains(&c[0])));
            assert!(cells.iter().all(|c| c[1] == 0.0));
            // Every dead ant hangs ripe within a step of a trail
            for dead in f.dead.as_chunks::<3>().0 {
                assert_eq!(dead[2], RIPE);
                let (x, y) = (dead[0] as usize, dead[1] as usize);
                let beside = (x.saturating_sub(1)..=x + 1)
                    .flat_map(|x| (y.saturating_sub(1)..=y + 1).map(move |y| (x, y)))
                    .any(|(x, y)| cells[y * GRID + x][0] > 0.0);
                assert!(beside, "no trail by {dead:?}");
            }
        });
    }

    #[test]
    fn every_seed_starts_with_trails_to_hang_the_dead_by() {
        for seed in 1..=12 {
            cordyceps_new(seed);
            assert_eq!(cordyceps_dead_len() as usize, FIRST_DEAD, "seed {seed}");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_garden() {
        let grown = |seed: u32| {
            cordyceps_new(seed);
            cordyceps_step(60 * DAY);
            frame(|f| (f.floor.clone(), f.ground.clone(), f.ants.clone()))
        };
        let first = grown(11);
        assert!(first == grown(11));

        // However the page deals out the steps
        cordyceps_new(11);
        for _ in 0..60 * DAY / 8 {
            cordyceps_step(8);
        }
        assert!(first.1 == frame(|f| f.ground.clone()));
        assert!(first.2 == frame(|f| f.ants.clone()));

        assert!(first.0 != grown(12).0);
    }

    #[test]
    fn the_foragers_outside_the_nest_are_listed_where_they_walk() {
        cordyceps_new(5);
        cordyceps_step(DAY / 2);
        let ants = frame(|f| f.ants.clone());
        let ants = ants.as_chunks::<3>().0;
        assert!(!ants.is_empty());
        assert!(ants.len() as f32 <= census(FORAGERS));
        for ant in ants {
            let inside = |at: f32| (0.0..GRID as f32).contains(&at);
            assert!(inside(ant[0]) && inside(ant[1]), "{ant:?}");
            assert!([WALKING, LOADED, CARRYING, STRAYING].contains(&ant[2]));
        }
        // Some of them are on their way home with food
        assert!(ants.iter().any(|ant| ant[2] == LOADED));
        assert!(ants.iter().any(|ant| ant[2] == WALKING));
    }

    #[test]
    fn the_fungus_gets_from_the_dead_to_the_foragers() {
        cordyceps_new(7);
        let mut carrying = false;
        let mut straying = false;
        for _ in 0..60 * DAY / 4 {
            cordyceps_step(4);
            let doing: Vec<f32> =
                frame(|f| f.ants.as_chunks::<3>().0.iter().map(|a| a[2]).collect());
            carrying |= doing.contains(&CARRYING);
            straying |= doing.contains(&STRAYING);
        }
        assert!(carrying && straying);
        assert!(census(INFECTIONS) > 0.0);
        assert!(census(BITTEN) > 0.0);
        // The ants that bit hang with a stalk of their own
        assert!(cordyceps_dead_len() as usize > FIRST_DEAD);
        frame(|f| {
            let stages = f.dead.as_chunks::<3>().0.iter().map(|dead| dead[2]);
            assert!(stages
                .clone()
                .any(|stage| stage == GROWING || stage == RIPE));
            assert!(stages
                .clone()
                .all(|stage| [GROWING, RIPE, SPENT, TAKEN, DRIED].contains(&stage)));
        });
    }

    #[test]
    fn the_census_is_the_engines() {
        cordyceps_new(3);
        cordyceps_step(90 * DAY);
        let (theirs, tally, colony) = with_garden(|g| {
            (
                g.forest.census(),
                g.forest.tally.clone(),
                g.forest.colony.size(),
            )
        })
        .expect("a garden");
        let ours = frame(|f| f.census.clone());
        let engine = [
            colony,
            theirs.foragers,
            theirs.infected,
            theirs.growing,
            theirs.fruiting,
            theirs.husks,
            tally.infections,
            tally.bitten,
            tally.fruited,
            tally.taken,
            tally.dried,
            tally.lost,
        ];
        assert_eq!(ours, engine.map(|count| count as f32));
        assert_eq!(
            cordyceps_dead_len(),
            theirs.growing + theirs.fruiting + theirs.husks
        );
        assert_eq!(cordyceps_days(), 90.0);
        cordyceps_step(DAY / 2);
        assert_eq!(cordyceps_days(), 90.5);
    }

    #[test]
    fn a_dead_ant_hangs_where_it_is_tapped() {
        clean(3);
        // Rain every day, so that a stalk sheds every night
        with_garden(|g| {
            g.forest.config.climate.rainy_days = 365.0;
            g.forest.config.climate.wet_season = 0.0;
        });
        assert_eq!(cordyceps_dead_len(), 0);
        // Off-centre on purpose: the buffers are row by row, the engine's grids are not
        assert_eq!(cordyceps_hang(70.5, 20.5), 1);
        let dead = frame(|f| f.dead.clone());
        assert_eq!(dead.len(), 3);
        assert_eq!((dead[0] as usize, dead[1] as usize), (70, 20));
        assert_eq!(dead[2], RIPE);
        assert_eq!(census(RIPE_STALKS), 1.0);

        // Her spores fall under her, and nowhere else
        assert_eq!(ground(70, 20)[1], 0.0);
        cordyceps_step(2 * DAY);
        assert!(ground(70, 20)[1] > 0.0);
        assert!(ground(71, 21)[1] > 0.0);
        assert_eq!(ground(20, 70)[1], 0.0);
        assert_eq!(ground(70, 40)[1], 0.0);

        // Only over the floor, and not over the nest
        for (x, y) in [(f32::NAN, 20.0), (-1.0, 20.0), (20.0, GRID as f32)] {
            assert_eq!(cordyceps_hang(x, y), 0);
        }
        assert_eq!(cordyceps_hang(GRID as f32 / 2.0, GRID as f32 / 2.0), 0);
        assert_eq!(frame(|f| f.dead.len()), 3);
    }

    #[test]
    fn food_can_be_put_down_and_taken_away() {
        clean(3);
        // Nothing to eat but what is put down here
        while cordyceps_food_len() > 0 {
            let at = frame(|f| f.food[..2].to_vec());
            assert_eq!(cordyceps_clear(at[0] + 1.0, at[1] - 1.0), 1);
        }
        assert_eq!(cordyceps_clear(70.5, 30.5), 0);
        assert_eq!(cordyceps_feed(70.5, 30.5), 1);
        assert_eq!(frame(|f| f.food.clone()), [70.5, 30.5]);

        // Not off the floor and not on the doorstep of the nest
        for (x, y) in [(f32::NAN, 20.0), (-1.0, 20.0), (20.0, GRID as f32)] {
            assert_eq!(cordyceps_feed(x, y), 0);
        }
        assert_eq!(
            cordyceps_feed(GRID as f32 / 2.0 + 3.0, GRID as f32 / 2.0),
            0
        );
        assert_eq!(cordyceps_food_len(), 1);

        // The old trails fade and a new one is laid to the food
        cordyceps_step(40 * DAY);
        let trodden = |x: usize, y: usize| {
            (x - 2..=x + 2).any(|x| (y - 2..=y + 2).any(|y| ground(x, y)[0] > 0.01))
        };
        assert!(trodden(64, 36));
        assert!(!trodden(36, 64));

        // A tap that is not near it leaves it, one beside it takes it away
        assert_eq!(cordyceps_clear(60.5, 30.5), 0);
        assert_eq!(cordyceps_clear(72.5, 31.5), 1);
        assert_eq!(cordyceps_food_len(), 0);

        // Only so many places have room
        for place in 0..20 {
            cordyceps_feed(10.5 + 4.0 * place as f32, 10.5);
        }
        assert_eq!(cordyceps_food_len() as usize, MAX_FOOD);
        assert_eq!(frame(|f| f.food[..2].to_vec()), [10.5, 10.5]);

        // A new garden has its own food again
        cordyceps_new(3);
        assert_eq!(cordyceps_food_len(), 4);
    }

    #[test]
    fn a_colony_with_its_food_taken_away_starves() {
        clean(4);
        while cordyceps_food_len() > 0 {
            let at = frame(|f| f.food[..2].to_vec());
            assert_eq!(cordyceps_clear(at[0], at[1]), 1);
        }
        cordyceps_step(365 * DAY);
        assert!(census(COLONY) < 10.0, "{} ants", census(COLONY));
        // And nothing breaks in a forest with next to no ants
        cordyceps_step(30 * DAY);
        assert_eq!(cordyceps_hang(70.5, 20.5), 1);
    }

    #[test]
    fn rainy_days_stay_within_what_the_garden_allows() {
        cordyceps_new(1);
        cordyceps_set_rainy_days(240.0);
        assert_eq!(cordyceps_rainy_days(), 240.0);
        cordyceps_set_rainy_days(1e9);
        assert_eq!(cordyceps_rainy_days(), RAINY_DAYS.1);
        cordyceps_set_rainy_days(-5.0);
        assert_eq!(cordyceps_rainy_days(), RAINY_DAYS.0);
        cordyceps_set_rainy_days(f32::NAN);
        assert_eq!(cordyceps_rainy_days(), RAINY_DAYS.0);
    }
}
