//! The lichen garden of the page: the `lichen_*` exports over
//! `mycorust-lichen`.
//!
//! `lichen_render` copies the garden into its render buffers. Those with one
//! record per cell go row by row (`y * size + x`).

use std::cell::RefCell;

use mycorust_lichen::{Community, Config, Surface, Thallus};
use rand::rngs::StdRng;
use rand::SeedableRng;

/// Side of the square the boulder lies in, in cells.
const GRID: usize = 128;

/// Chance in a year that a thallus is scraped off the rock. It is what keeps
/// a boulder that has filled up changing.
const LOSSES: f32 = 0.002;

/// Fewest and most showers in a year the page may ask for.
const SHOWERS: (f32, f32) = (20.0, 600.0);

/// How dirty the air is where smoke rises, and the cells over which that
/// falls to about a third.
const SMOKE: (f32, f32) = (0.6, 12.0);
/// Places smoke may rise from at once.
const MAX_SMOKE: usize = 6;
/// The same for a farm and the ammonia it leaves in the air.
const FARM: (f32, f32) = (0.6, 12.0);
const MAX_FARMS: usize = 6;
/// Cells from a smoke or a farm within which a tap is on it.
const NEAR: f32 = 6.0;

/// Thalli on record, the dead among them, above which the dead are forgotten.
const FORGET_ABOVE: usize = 4096;

// What a cell is, in the `cells` buffer. A lichen is its species plus one;
// the numbers are part of the ABI.
const OFF_THE_ROCK: f32 = -1.0;
const BARE: f32 = 0.0;

/// What the page draws. `lichen_render` refills what changes by the day; the
/// rock is listed once and the air whenever a smoke or a farm comes or goes.
#[derive(Default)]
struct Frame {
    cells: Vec<f32>,  // what the cell is, the shade of its thallus (0 to 1)
    soil: Vec<f32>,   // soil, nitrogen
    census: Vec<f32>, // cover (0 to 1), thalli, width of the largest in cells; one per species
    rock: Vec<f32>,   // light and wind, water the rock holds; both 0 to 1
    air: Vec<f32>,    // smoke and ammonia in the air, both 0 to 1
    smoke: Vec<f32>,  // x, y of each place smoke rises from
    farms: Vec<f32>,  // x, y of each farm
}

struct Garden {
    community: Community,
    rng: StdRng,
    frame: Frame,
}

thread_local! {
    static GARDEN: RefCell<Option<Garden>> = const { RefCell::new(None) };
}

/// Run `f` on the garden; `None` before the first `lichen_new`.
fn with_garden<T>(f: impl FnOnce(&mut Garden) -> T) -> Option<T> {
    GARDEN.with(|garden| garden.borrow_mut().as_mut().map(f))
}

/// A shade for a thallus to be told from its neighbours by. It comes from
/// where and when the thallus started, which stay when the dead are forgotten.
fn shade(thallus: &Thallus) -> f32 {
    let mixed = (thallus.x as u32).wrapping_mul(73_856_093)
        ^ (thallus.y as u32).wrapping_mul(19_349_663)
        ^ thallus.born.wrapping_mul(83_492_791);
    (mixed.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0
}

impl Garden {
    fn new(seed: u32) -> Self {
        let mut rng = StdRng::seed_from_u64(seed as u64);
        let config = Config {
            losses_per_year: LOSSES,
            ..Config::default()
        };
        let community = Community::new(config, Surface::boulder(GRID, &mut rng));

        // The rock never changes, so it is listed once
        let surface = &community.surface;
        let mut frame = Frame::default();
        for y in 0..GRID {
            for x in 0..GRID {
                frame
                    .rock
                    .extend([surface.exposure[(x, y)], surface.holding[(x, y)]]);
            }
        }

        let mut garden = Self {
            community,
            rng,
            frame,
        };
        garden.list_air();
        garden.render();
        garden
    }

    /// The cell a position is in, or `None` for one outside the square or not a number.
    fn cell(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let size = self.community.size() as f32;
        let inside = (0.0..size).contains(&x) && (0.0..size).contains(&y);
        inside.then_some((x as usize, y as usize))
    }

    fn list_air(&mut self) {
        let Self {
            community, frame, ..
        } = self;
        let size = community.size();
        let surface = &community.surface;
        frame.air.clear();
        for y in 0..size {
            for x in 0..size {
                frame
                    .air
                    .extend([surface.pollution[(x, y)], surface.ammonia[(x, y)]]);
            }
        }
    }

    /// The air made again from the smokes and farms that are left.
    fn clear_air(&mut self) {
        let surface = &mut self.community.surface;
        surface.clear_air();
        for at in self.frame.smoke.as_chunks::<2>().0 {
            surface.pollute(at[0], at[1], SMOKE.0, SMOKE.1);
        }
        for at in self.frame.farms.as_chunks::<2>().0 {
            surface.manure(at[0], at[1], FARM.0, FARM.1);
        }
        self.list_air();
    }

    fn step(&mut self, days: u32) {
        for _ in 0..days {
            self.community.step(&mut self.rng);
        }
        // A page may be left open for ages
        if self.community.thalli.len() > FORGET_ABOVE {
            self.community.forget_dead();
        }
    }

    fn render(&mut self) {
        let Self {
            community, frame, ..
        } = self;
        let size = community.size();

        frame.cells.resize(size * size * 2, 0.0);
        frame.soil.resize(size * size * 2, 0.0);
        for x in 0..size {
            for y in 0..size {
                let at = (x, y);
                let (kind, shade) = match community.owner[at] {
                    0 if community.surface.rock[at] => (BARE, 0.0),
                    0 => (OFF_THE_ROCK, 0.0),
                    own => {
                        let thallus = &community.thalli[own as usize - 1];
                        (thallus.species as f32 + 1.0, shade(thallus))
                    }
                };
                let record = 2 * (y * size + x);
                frame.cells[record] = kind;
                frame.cells[record + 1] = shade;
                frame.soil[record] = community.soil[at];
                frame.soil[record + 1] = community.nitrogen[at];
            }
        }

        frame.census.clear();
        for standing in &community.census().species {
            frame
                .census
                .extend([standing.cover, standing.thalli as f32, standing.largest]);
        }
    }
}

/// Start a new garden from `seed`, replacing the current one: a bare boulder
/// in clean air, with the first lichens still to arrive on the wind.
#[no_mangle]
pub extern "C" fn lichen_new(seed: u32) {
    GARDEN.with(|garden| *garden.borrow_mut() = Some(Garden::new(seed)));
}

/// Side of the square the boulder lies in, in cells; 0 before `lichen_new`.
#[no_mangle]
pub extern "C" fn lichen_grid_size() -> u32 {
    with_garden(|g| g.community.size() as u32).unwrap_or(0)
}

/// How many kinds of lichen there are. The page names them, in the engine's order.
#[no_mangle]
pub extern "C" fn lichen_species() -> u32 {
    with_garden(|g| g.community.config.species.len() as u32).unwrap_or(0)
}

/// Live through `days` days.
#[no_mangle]
pub extern "C" fn lichen_step(days: u32) {
    with_garden(|g| g.step(days));
}

/// Years since the rock was bare.
#[no_mangle]
pub extern "C" fn lichen_years() -> f32 {
    with_garden(|g| g.community.years()).unwrap_or(0.0)
}

/// Showers in a year.
#[no_mangle]
pub extern "C" fn lichen_showers() -> f32 {
    with_garden(|g| g.community.config.climate.showers_per_year).unwrap_or(0.0)
}

/// Make it rain this often from now on, within what the garden allows.
#[no_mangle]
pub extern "C" fn lichen_set_showers(per_year: f32) {
    with_garden(|g| {
        if per_year.is_finite() {
            g.community.config.climate.showers_per_year = per_year.clamp(SHOWERS.0, SHOWERS.1);
        }
    });
}

/// Leave a fragment of a species on the rock. Returns 1 if it took: only a
/// bare cell will do.
#[no_mangle]
pub extern "C" fn lichen_sow(species: u32, x: f32, y: f32) -> u32 {
    with_garden(|g| {
        let Some((x, y)) = g.cell(x, y) else {
            return 0;
        };
        g.community.plant(species as usize, x, y).is_some() as u32
    })
    .unwrap_or(0)
}

/// Let smoke rise from a spot, until it is put out. Returns 1 if it does:
/// only so many places may smoke.
#[no_mangle]
pub extern "C" fn lichen_smoke(x: f32, y: f32) -> u32 {
    with_garden(|g| {
        if g.cell(x, y).is_none() || g.frame.smoke.len() / 2 >= MAX_SMOKE {
            return 0;
        }
        g.community.surface.pollute(x, y, SMOKE.0, SMOKE.1);
        g.frame.smoke.extend([x, y]);
        g.list_air();
        1
    })
    .unwrap_or(0)
}

/// Put a farm on a spot, which leaves ammonia in the air around it until it
/// is taken away. Returns 1 if it is there: only so many farms have room.
#[no_mangle]
pub extern "C" fn lichen_farm(x: f32, y: f32) -> u32 {
    with_garden(|g| {
        if g.cell(x, y).is_none() || g.frame.farms.len() / 2 >= MAX_FARMS {
            return 0;
        }
        g.community.surface.manure(x, y, FARM.0, FARM.1);
        g.frame.farms.extend([x, y]);
        g.list_air();
        1
    })
    .unwrap_or(0)
}

/// Put out the smoke or take away the farm nearest to a spot, if one is near
/// it, and clean the air of what it gave off. Returns 1 for a smoke, 2 for a
/// farm and 0 if nothing was near. What the air did to the lichens stays
/// done.
#[no_mangle]
pub extern "C" fn lichen_put_out(x: f32, y: f32) -> u32 {
    with_garden(|g| {
        let nearest = |places: &[f32]| {
            let away = |at: &[f32; 2]| (at[0] - x).hypot(at[1] - y);
            let nearest = places.as_chunks::<2>().0.iter().map(away).enumerate();
            nearest
                .filter(|(_, away)| *away <= NEAR)
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let smoke = nearest(&g.frame.smoke);
        let farm = nearest(&g.frame.farms);
        let (places, index, kind) = match (smoke, farm) {
            (Some(smoke), Some(farm)) if farm.1 < smoke.1 => (&mut g.frame.farms, farm.0, 2),
            (Some(smoke), _) => (&mut g.frame.smoke, smoke.0, 1),
            (None, Some(farm)) => (&mut g.frame.farms, farm.0, 2),
            (None, None) => return 0,
        };
        places.drain(2 * index..2 * index + 2);
        g.clear_air();
        kind
    })
    .unwrap_or(0)
}

/// Copy the garden into the render buffers.
#[no_mangle]
pub extern "C" fn lichen_render() {
    with_garden(Garden::render);
}

buffers! {
    with_garden:
    cells[2] => lichen_cells_ptr, lichen_cells_len;
    soil[2] => lichen_soil_ptr, lichen_soil_len;
    census[3] => lichen_census_ptr, lichen_census_len;
    rock[2] => lichen_rock_ptr, lichen_rock_len;
    air[2] => lichen_air_ptr, lichen_air_len;
    smoke[2] => lichen_smoke_ptr, lichen_smoke_len;
    farms[2] => lichen_farms_ptr, lichen_farms_len;
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELLS: usize = GRID * GRID;
    const BEARD: u32 = 2;

    fn frame<T>(read: impl FnOnce(&Frame) -> T) -> T {
        lichen_render();
        with_garden(|g| read(&g.frame)).expect("a garden")
    }

    /// What the cell is, read the way the page reads it.
    fn kind(x: usize, y: usize) -> f32 {
        frame(|f| f.cells[2 * (y * GRID + x)])
    }

    /// A garden with one of each lichen sown on it, a few decades in.
    fn grown(seed: u32) {
        lichen_new(seed);
        for (species, (x, y)) in [(50.5, 50.5), (78.5, 50.5), (78.5, 78.5), (50.5, 78.5)]
            .into_iter()
            .enumerate()
        {
            lichen_sow(species as u32, x, y);
        }
        lichen_step(30 * 365);
    }

    #[test]
    fn nothing_happens_before_a_garden_exists() {
        lichen_step(10);
        lichen_set_showers(300.0);
        lichen_render();
        assert_eq!(lichen_sow(0, 5.0, 5.0), 0);
        assert_eq!(lichen_smoke(5.0, 5.0), 0);
        assert_eq!(lichen_farm(5.0, 5.0), 0);
        assert_eq!(lichen_put_out(5.0, 5.0), 0);
        assert_eq!(lichen_grid_size(), 0);
        assert_eq!(lichen_species(), 0);
        assert_eq!(lichen_years(), 0.0);
        assert_eq!(lichen_showers(), 0.0);
        assert_eq!(lichen_cells_len(), 0);
        assert!(lichen_cells_ptr().is_null());
    }

    #[test]
    fn a_new_garden_is_a_bare_boulder_in_clean_air() {
        lichen_new(7);
        assert_eq!(lichen_grid_size() as usize, GRID);
        assert_eq!(lichen_years(), 0.0);
        assert_eq!(lichen_showers(), 150.0);
        for len in [lichen_cells_len(), lichen_soil_len(), lichen_rock_len()] {
            assert_eq!(len as usize, CELLS);
        }
        assert_eq!(lichen_air_len() as usize, CELLS);
        assert_eq!(lichen_smoke_len(), 0);
        assert_eq!(lichen_farms_len(), 0);
        assert!(!lichen_cells_ptr().is_null());

        frame(|f| {
            let kinds: Vec<f32> = f.cells.as_chunks::<2>().0.iter().map(|c| c[0]).collect();
            assert!(kinds
                .iter()
                .all(|&kind| kind == BARE || kind == OFF_THE_ROCK));
            // A boulder with ground around it
            assert_eq!(kinds[(GRID / 2) * GRID + GRID / 2], BARE);
            assert_eq!(kinds[0], OFF_THE_ROCK);
            assert!(f.rock.iter().all(|value| (0.0..=1.0).contains(value)));
            assert_eq!(f.air.len(), 2 * CELLS);
            assert!(f.air.iter().all(|&dirt| dirt == 0.0));
            assert!(f.soil.iter().all(|&soil| soil == 0.0));
            assert!(f.census.iter().all(|&count| count == 0.0));
        });
    }

    #[test]
    fn the_page_names_the_lichens_in_this_order() {
        lichen_new(1);
        assert_eq!(lichen_species(), 4);
        assert_eq!(lichen_census_len(), 4);
        let names = with_garden(|g| {
            let species = &g.community.config.species;
            species.iter().map(|s| s.name.clone()).collect::<Vec<_>>()
        });
        let page = ["Map crust", "Sun rosette", "Old beard", "Rain jelly"];
        assert_eq!(names.expect("a garden"), page);
    }

    #[test]
    fn lichens_settle_the_rock() {
        grown(7);
        assert_eq!(lichen_years(), 30.0);
        frame(|f| {
            let cover: f32 = f.census.as_chunks::<3>().0.iter().map(|s| s[0]).sum();
            assert!(cover > 0.01, "only {cover} of the rock is covered");
            assert!(cover <= 1.0);

            let cells = f.cells.as_chunks::<2>().0;
            let lichen = cells.iter().filter(|c| c[0] > BARE).count();
            let rock = cells.iter().filter(|c| c[0] != OFF_THE_ROCK).count();
            assert!((cover - lichen as f32 / rock as f32).abs() < 1e-3);
            for c in cells {
                assert!([-1.0, 0.0, 1.0, 2.0, 3.0, 4.0].contains(&c[0]), "{c:?}");
                assert!((0.0..=1.0).contains(&c[1]), "{c:?}");
            }
            // Soil is made where a lichen sits or has sat
            assert!(f.soil.iter().any(|&soil| soil > 0.0));
            assert!(f.soil.iter().all(|&soil| soil >= 0.0));
        });
    }

    #[test]
    fn the_same_seed_grows_the_same_garden() {
        grown(11);
        let first = frame(|f| (f.rock.clone(), f.cells.clone(), f.soil.clone()));
        grown(11);
        let second = frame(|f| (f.rock.clone(), f.cells.clone(), f.soil.clone()));
        assert!(first == second);

        // However the page deals out the days
        lichen_new(11);
        for (species, (x, y)) in [(50.5, 50.5), (78.5, 50.5), (78.5, 78.5), (50.5, 78.5)]
            .into_iter()
            .enumerate()
        {
            lichen_sow(species as u32, x, y);
        }
        for _ in 0..30 * 73 {
            lichen_step(5);
        }
        assert!(first.1 == frame(|f| f.cells.clone()));

        grown(12);
        assert!(first.0 != frame(|f| f.rock.clone()));
    }

    #[test]
    fn a_fragment_lands_where_it_is_sown() {
        lichen_new(3);
        // Off-centre on purpose: the buffers are row by row, the engine's grids are not
        assert_eq!(kind(100, 40), BARE);
        assert_eq!(lichen_sow(BEARD, 100.5, 40.5), 1);
        assert_eq!(kind(100, 40), BEARD as f32 + 1.0);
        assert_eq!(kind(40, 100), BARE);
        assert_eq!(frame(|f| f.census[BEARD as usize * 3 + 1]), 1.0);

        // Only bare rock will do, and only a lichen there is
        assert_eq!(lichen_sow(0, 100.5, 40.5), 0);
        assert_eq!(lichen_sow(0, 0.5, 0.5), 0);
        assert_eq!(lichen_sow(4, 60.5, 60.5), 0);
        for (x, y) in [(f32::NAN, 60.0), (-1.0, 60.0), (60.0, GRID as f32)] {
            assert_eq!(lichen_sow(0, x, y), 0);
        }
        assert_eq!(kind(100, 40), BEARD as f32 + 1.0);
        assert_eq!(kind(60, 60), BARE);
    }

    #[test]
    fn smoke_dirties_the_air_around_it() {
        lichen_new(3);
        assert_eq!(lichen_smoke(100.5, 40.5), 1);
        assert_eq!(lichen_smoke_len(), 1);
        let air = |x: usize, y: usize| frame(|f| f.air[2 * (y * GRID + x)]);
        assert!(air(100, 40) > 0.5);
        assert!(air(100, 40) > air(100, 55));
        assert!(air(100, 55) > air(40, 100));
        assert!(frame(|f| f
            .air
            .iter()
            .all(|dirt| (0.0..=1.0).contains(dirt))));
        // Smoke is not ammonia
        assert_eq!(frame(|f| f.air[2 * (40 * GRID + 100) + 1]), 0.0);

        // Only so many places may smoke
        assert_eq!(lichen_smoke(f32::NAN, 40.0), 0);
        assert_eq!(lichen_smoke(GRID as f32 + 3.0, 40.0), 0);
        for _ in 0..20 {
            lichen_smoke(30.5, 90.5);
        }
        assert_eq!(lichen_smoke_len() as usize, MAX_SMOKE);
        assert_eq!(frame(|f| f.smoke[..2].to_vec()), [100.5, 40.5]);

        // A new garden has clean air again
        lichen_new(3);
        assert_eq!(lichen_smoke_len(), 0);
        assert_eq!(air(100, 40), 0.0);
    }

    #[test]
    fn a_beard_dies_in_smoke_that_a_crust_lives_through() {
        lichen_new(9);
        let alive = |species: u32| frame(|f| f.census[species as usize * 3 + 1]) > 0.0;
        // Nothing but what is sown here
        with_garden(|g| g.community.config.arrivals_per_year = 0.0);
        assert_eq!(lichen_smoke(64.5, 64.5), 1);
        assert_eq!(lichen_sow(BEARD, 62.5, 64.5), 1);
        assert_eq!(lichen_sow(0, 66.5, 64.5), 1);
        assert!(alive(BEARD) && alive(0));
        lichen_step(10 * 365);
        assert!(!alive(BEARD));
        assert!(alive(0));
    }

    #[test]
    fn a_farm_leaves_ammonia_in_the_air_around_it() {
        lichen_new(3);
        assert_eq!(lichen_farm(100.5, 40.5), 1);
        assert_eq!(lichen_farms_len(), 1);
        assert_eq!(lichen_smoke_len(), 0);
        let air = |x: usize, y: usize| frame(|f| f.air[2 * (y * GRID + x)..][..2].to_vec());
        assert!(air(100, 40)[1] > 0.5);
        assert!(air(100, 40)[1] > air(100, 55)[1]);
        assert!(air(100, 55)[1] > air(40, 100)[1]);
        // Ammonia is not smoke
        assert_eq!(air(100, 40)[0], 0.0);

        // Only so many farms have room
        assert_eq!(lichen_farm(f32::NAN, 40.0), 0);
        assert_eq!(lichen_farm(-3.0, 40.0), 0);
        for _ in 0..20 {
            lichen_farm(30.5, 90.5);
        }
        assert_eq!(lichen_farms_len() as usize, MAX_FARMS);
        assert_eq!(frame(|f| f.farms[..2].to_vec()), [100.5, 40.5]);

        lichen_new(3);
        assert_eq!(lichen_farms_len(), 0);
        assert_eq!(air(100, 40), [0.0, 0.0]);
    }

    #[test]
    fn a_farm_feeds_a_rosette_and_kills_a_beard() {
        const ROSETTE: u32 = 1;
        // The same rosette beside a farm and with none
        let rosette = |farm: bool| {
            lichen_new(9);
            with_garden(|g| g.community.config.arrivals_per_year = 0.0);
            if farm {
                assert_eq!(lichen_farm(64.5, 64.5), 1);
            }
            assert_eq!(lichen_sow(ROSETTE, 66.5, 64.5), 1);
            // Beards all around, since not every spot of a boulder suits one
            for (x, y) in [(58.5, 64.5), (64.5, 58.5), (70.5, 64.5), (64.5, 70.5)] {
                assert_eq!(lichen_sow(BEARD, x, y), 1);
            }
            lichen_step(10 * 365);
            frame(|f| (f.census[ROSETTE as usize * 3], f.census[BEARD as usize * 3]))
        };
        let (fed, harmed) = rosette(true);
        let (unfed, unharmed) = rosette(false);
        assert!(
            fed > unfed,
            "{fed} of the rock with a farm, {unfed} with none"
        );
        assert_eq!(harmed, 0.0);
        assert!(unharmed > 0.0);
    }

    #[test]
    fn smoke_put_out_leaves_clean_air() {
        lichen_new(3);
        assert_eq!(lichen_smoke(100.5, 40.5), 1);
        assert_eq!(lichen_smoke(40.5, 100.5), 1);
        assert_eq!(lichen_farm(60.5, 60.5), 1);
        let air = |x: usize, y: usize| frame(|f| f.air[2 * (y * GRID + x)..][..2].to_vec());
        let before = air(40, 100);

        // Nothing is near enough here
        assert_eq!(lichen_put_out(80.5, 80.5), 0);
        assert_eq!(lichen_put_out(f32::NAN, 40.0), 0);
        assert_eq!(lichen_smoke_len(), 2);

        // A tap beside the first smoke puts that one out and leaves the rest
        assert_eq!(lichen_put_out(102.5, 41.5), 1);
        assert_eq!(lichen_smoke_len(), 1);
        assert_eq!(frame(|f| f.smoke.clone()), [40.5, 100.5]);
        assert_eq!(lichen_farms_len(), 1);
        assert!(air(100, 40)[0] < 0.01);
        assert!(air(40, 100)[0] > 0.5);
        assert!(air(40, 100)[0] < before[0]);
        assert!(air(60, 60)[1] > 0.5);

        // The farm goes the same way, and then the other smoke
        assert_eq!(lichen_put_out(60.5, 60.5), 2);
        assert_eq!(lichen_farms_len(), 0);
        assert_eq!(lichen_put_out(40.5, 100.5), 1);
        assert!(frame(|f| f.air.iter().all(|&dirt| dirt == 0.0)));

        // And there is room for a smoke again
        for _ in 0..20 {
            lichen_smoke(30.5, 90.5);
        }
        assert_eq!(lichen_smoke_len() as usize, MAX_SMOKE);
        assert_eq!(lichen_put_out(30.5, 90.5), 1);
        assert_eq!(lichen_smoke(30.5, 90.5), 1);
    }

    #[test]
    fn a_beard_comes_back_when_the_smoke_is_put_out() {
        lichen_new(9);
        let beards = || frame(|f| f.census[BEARD as usize * 3 + 1]);
        let sow = || {
            for (x, y) in [(58.5, 64.5), (64.5, 58.5), (70.5, 64.5), (64.5, 70.5)] {
                assert_eq!(lichen_sow(BEARD, x, y), 1);
            }
        };
        // Nothing but what is sown here
        with_garden(|g| g.community.config.arrivals_per_year = 0.0);
        assert_eq!(lichen_smoke(64.5, 64.5), 1);
        sow();
        lichen_step(10 * 365);
        assert_eq!(beards(), 0.0);

        // The air is clean at once, but a beard has to land again first
        assert_eq!(lichen_put_out(64.5, 64.5), 1);
        lichen_step(365);
        assert_eq!(beards(), 0.0);
        sow();
        lichen_step(10 * 365);
        assert!(beards() > 0.0);
    }

    #[test]
    fn showers_stay_within_what_the_garden_allows() {
        lichen_new(1);
        lichen_set_showers(240.0);
        assert_eq!(lichen_showers(), 240.0);
        lichen_set_showers(1e9);
        assert_eq!(lichen_showers(), SHOWERS.1);
        lichen_set_showers(-5.0);
        assert_eq!(lichen_showers(), SHOWERS.0);
        lichen_set_showers(f32::NAN);
        assert_eq!(lichen_showers(), SHOWERS.0);
    }

    #[test]
    fn the_dead_are_forgotten_in_a_garden_left_running() {
        lichen_new(4);
        // Far more coming and going than the page ever sees
        with_garden(|g| {
            g.community.config.arrivals_per_year = 400.0;
            g.community.config.losses_per_year = 0.9;
        });
        let thalli = || {
            with_garden(|g| {
                let thalli = &g.community.thalli;
                (thalli.len(), thalli.iter().filter(|t| t.cells > 0).count())
            })
            .expect("a garden")
        };
        let mut forgotten = false;
        let mut before = 0;
        for _ in 0..40 {
            lichen_step(365);
            let (on_record, living) = thalli();
            assert!(living > 0);
            assert!(on_record <= FORGET_ABOVE.max(living), "{on_record} thalli");
            forgotten |= on_record < before;
            before = on_record;
        }
        assert!(forgotten);
        let living = thalli().1;
        // What is left is drawn as before
        frame(|f| {
            let lichen = f.cells.as_chunks::<2>().0.iter().filter(|c| c[0] > BARE);
            assert!(lichen.count() >= living);
        });
    }
}
