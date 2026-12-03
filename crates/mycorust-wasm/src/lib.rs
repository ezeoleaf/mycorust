//! The mycorust engine behind a C ABI, for the web demo in `web/`.
//!
//! Built for `wasm32-unknown-unknown` without wasm-bindgen: the page calls the
//! `myco_*` exports and reads what it draws straight out of linear memory. The
//! module imports nothing, so the seed has to come from the page.
//!
//! One garden lives in the module. `myco_render` copies its state into render
//! buffers of `f32` records, in grid units; `myco_<buffer>_ptr` and
//! `myco_<buffer>_len` (a record count) locate them. A pointer is good until
//! the next call that is not a `_ptr`/`_len` getter: any other call may move a
//! buffer or grow the memory, which detaches every JavaScript view of it.

use std::cell::RefCell;

use mycorust_core::{Season, Simulation, SimulationConfig, Spore, Weather};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// Side of the square soil grid, in cells.
const GRID: usize = 128;

/// Steps per season. The engine's own year lasts four simulated seconds, far
/// too quick to watch, so `myco_step` slows the weather clock down to this.
const SEASON_STEPS: f32 = 1320.0;

/// Spores the page may have adrift at once (fruit bodies are not limited by this).
const MAX_DROPPED_SPORES: usize = 28;

// Weather as the page names it; the numbers are part of the ABI.
const SKY_CLEAR: u32 = 0;
const SKY_RAIN: u32 = 1;
const SKY_SUN: u32 = 2;
const SKY_WARM: u32 = 3;
const SKY_COLD: u32 = 4;
const SKY_SNOW: u32 = 5;

const RAINING_ABOVE: f32 = 0.1; // Same threshold the engine uses for "it is raining"
const COLD_BELOW: f32 = 0.8; // Where the cold starts to slow growth
const WARM_ABOVE: f32 = 1.25;
const DRY_BELOW: f32 = 0.6;

/// The engine as the page runs it: a small garden with one species, a handful
/// of pebbles, and few enough tips and trails to draw every frame.
fn web_config() -> SimulationConfig {
    SimulationConfig {
        grid_size: GRID,
        cell_size: 1.0,
        initial_hyphae_count: 0, // The page plants the first tips where its spore lands
        obstacle_count: 60,
        zones_enabled: false,
        max_hyphae: 160,
        max_hyphae_branching_threshold: 120,
        max_segment_age: 3.0,
        // A colony this small holds less energy than the default asks for before it fruits
        fruiting_threshold_total_energy: 3.0,
        ..SimulationConfig::default()
    }
}

/// What the page draws, refilled by `myco_render`.
#[derive(Default)]
struct Frame {
    soil: Vec<f32>,     // food, one value per cell, row by row (`y * size + x`)
    pebbles: Vec<f32>,  // x, y
    segments: Vec<f32>, // x0, y0, x1, y1, age (0 = new, 1 = about to vanish); oldest first
    links: Vec<f32>,    // x0, y0, x1, y1, strength
    tips: Vec<f32>,     // x, y, energy
    fruits: Vec<f32>,   // x, y, age, lifespan
    spores: Vec<f32>,   // x, y
}

struct Garden {
    sim: Simulation,
    rng: StdRng,
    frame: Frame,
}

thread_local! {
    static GARDEN: RefCell<Option<Garden>> = const { RefCell::new(None) };
}

/// Run `f` on the garden; `None` before the first `myco_new`.
fn with_garden<T>(f: impl FnOnce(&mut Garden) -> T) -> Option<T> {
    GARDEN.with(|garden| garden.borrow_mut().as_mut().map(f))
}

fn sky(weather: &Weather) -> u32 {
    let cold = weather.temperature < COLD_BELOW;
    if weather.rain > RAINING_ABOVE {
        if cold {
            SKY_SNOW
        } else {
            SKY_RAIN
        }
    } else if cold {
        SKY_COLD
    } else if weather.temperature > WARM_ABOVE {
        SKY_WARM
    } else if weather.humidity < DRY_BELOW {
        SKY_SUN
    } else {
        SKY_CLEAR
    }
}

impl Garden {
    fn new(seed: u32) -> Self {
        let mut rng = StdRng::seed_from_u64(seed as u64);
        let sim = Simulation::with_config(&mut rng, web_config());

        // Pebbles never move, so they are listed once
        let size = sim.config.grid_size;
        let mut frame = Frame::default();
        for x in 0..size {
            for y in 0..size {
                if sim.state.obstacles[(x, y)] {
                    frame.pebbles.extend([x as f32 + 0.5, y as f32 + 0.5]);
                }
            }
        }

        let mut garden = Self { sim, rng, frame };
        garden.render();
        garden
    }

    /// The nearest spot tips can stand on, or `None` for a position that is not a number.
    fn on_soil(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let max = (self.sim.config.grid_size as f32 - 2.0).max(1.0);
        (x.is_finite() && y.is_finite()).then(|| (x.clamp(1.0, max), y.clamp(1.0, max)))
    }

    fn step(&mut self) {
        let clock = self.sim.state.weather.time;
        self.sim.step(&mut self.rng);
        // One season is one unit of weather time
        self.sim.state.weather.time = clock + 1.0 / SEASON_STEPS;
    }

    fn render(&mut self) {
        let Self { sim, frame, .. } = self;
        let state = &sim.state;
        let size = sim.config.grid_size;

        frame.soil.resize(size * size, 0.0);
        for x in 0..size {
            for y in 0..size {
                frame.soil[y * size + x] = state.nutrients.total_at(x, y).min(1.0);
            }
        }

        // Segments are kept in world units
        let scale = 1.0 / sim.config.cell_size;
        let lifetime = sim.config.max_segment_age;
        frame.segments.clear();
        for s in &state.segments {
            frame.segments.extend([
                s.from.x * scale,
                s.from.y * scale,
                s.to.x * scale,
                s.to.y * scale,
                (sim.segment_age(s) / lifetime).min(1.0),
            ]);
        }

        frame.links.clear();
        for c in &state.connections {
            if let (Some(a), Some(b)) = (state.hyphae.get(c.hypha1), state.hyphae.get(c.hypha2)) {
                frame.links.extend([a.x, a.y, b.x, b.y, c.strength]);
            }
        }

        frame.tips.clear();
        for h in state.hyphae.iter().filter(|h| h.alive) {
            frame.tips.extend([h.x, h.y, h.energy]);
        }

        frame.fruits.clear();
        for f in &state.fruit_bodies {
            frame.fruits.extend([f.x, f.y, f.age, f.lifespan]);
        }

        frame.spores.clear();
        for s in state.spores.iter().filter(|s| s.alive) {
            frame.spores.extend([s.x, s.y]);
        }
    }
}

/// Start a new garden from `seed`, replacing the current one. Nothing grows
/// in it until `myco_plant` or a dropped spore germinates.
#[no_mangle]
pub extern "C" fn myco_new(seed: u32) {
    GARDEN.with(|garden| *garden.borrow_mut() = Some(Garden::new(seed)));
}

/// Side of the soil grid in cells; 0 before `myco_new`.
#[no_mangle]
pub extern "C" fn myco_grid_size() -> u32 {
    with_garden(|g| g.sim.config.grid_size as u32).unwrap_or(0)
}

/// Advance the simulation by `steps` steps.
#[no_mangle]
pub extern "C" fn myco_step(steps: u32) {
    with_garden(|g| {
        for _ in 0..steps {
            g.step();
        }
    });
}

/// Plant `count` fresh tips at one spot.
#[no_mangle]
pub extern "C" fn myco_plant(x: f32, y: f32, count: u32) {
    with_garden(|g| {
        let Some((x, y)) = g.on_soil(x, y) else {
            return;
        };
        let room = g
            .sim
            .config
            .max_hyphae
            .saturating_sub(g.sim.state.hyphae.len());
        for _ in 0..(count as usize).min(room) {
            g.sim.spawn_hypha_at(&mut g.rng, x, y);
        }
    });
}

/// Leave a round patch of food: `amount` sugar at the centre and a quarter as
/// much nitrogen, both fading to nothing at `radius`.
#[no_mangle]
pub extern "C" fn myco_feed(x: f32, y: f32, radius: f32, amount: f32) {
    with_garden(|g| {
        let Some((x, y)) = g.on_soil(x, y) else {
            return;
        };
        if !(radius > 0.0 && amount > 0.0) {
            return;
        }
        let radius = radius.min(g.sim.config.grid_size as f32);
        let amount = amount.min(1.0);
        let nutrients = &mut g.sim.state.nutrients;
        nutrients.add_patch(x as usize, y as usize, radius, amount, amount * 0.25);
    });
}

/// Set a spore adrift. It germinates like any other, on soil rich enough for it.
#[no_mangle]
pub extern "C" fn myco_drop_spore(x: f32, y: f32) {
    with_garden(|g| {
        let Some((x, y)) = g.on_soil(x, y) else {
            return;
        };
        if g.sim.state.spores.len() >= MAX_DROPPED_SPORES {
            return;
        }
        let vx = g.rng.gen_range(-0.04..0.04);
        let vy = g.rng.gen_range(-0.04..0.04);
        g.sim.state.spores.push(Spore {
            x,
            y,
            vx,
            vy,
            alive: true,
            age: 0.0,
            species: 0,
        });
    });
}

/// Season: 0 spring, 1 summer, 2 autumn, 3 winter.
#[no_mangle]
pub extern "C" fn myco_season() -> u32 {
    with_garden(|g| match g.sim.state.weather.season {
        Season::Spring => 0,
        Season::Summer => 1,
        Season::Autumn => 2,
        Season::Winter => 3,
    })
    .unwrap_or(0)
}

/// Skip ahead to the start of the next season.
#[no_mangle]
pub extern "C" fn myco_next_season() {
    with_garden(|g| {
        let weather = &mut g.sim.state.weather;
        let shown = weather.season;
        weather.time = weather.time.floor() + 1.0;
        // The last step may already have looked past the end of the season
        if weather.get_season() == shown {
            weather.time += 1.0;
        }
        weather.season = weather.get_season();
        weather.season_time = 0.0;
    });
}

/// Weather: 0 clear, 1 rain, 2 sun, 3 warm, 4 cold, 5 snow.
#[no_mangle]
pub extern "C" fn myco_weather() -> u32 {
    with_garden(|g| sky(&g.sim.state.weather)).unwrap_or(SKY_CLEAR)
}

/// Push the weather to one of the `myco_weather` kinds. The engine takes it
/// from there, so it drifts back towards what the season calls for.
#[no_mangle]
pub extern "C" fn myco_nudge_weather(kind: u32) {
    with_garden(|g| {
        let weather = &mut g.sim.state.weather;
        let (temperature, humidity, rain) = match kind {
            SKY_CLEAR => (0.95, 0.7, 0.0),
            SKY_RAIN => (weather.temperature.max(0.85), weather.humidity, 0.9),
            SKY_SUN => (1.05, 0.45, 0.0),
            SKY_WARM => (1.4, weather.humidity.max(DRY_BELOW), 0.0),
            SKY_COLD => (0.5, weather.humidity, 0.0),
            SKY_SNOW => (0.5, weather.humidity, 0.9),
            _ => return,
        };
        weather.temperature = temperature;
        weather.humidity = humidity;
        weather.rain = rain;
    });
}

/// Temperature, about 0.3 (freezing) to 1.6 (scorching); the colony likes 0.8 to 1.2.
#[no_mangle]
pub extern "C" fn myco_temperature() -> f32 {
    with_garden(|g| g.sim.state.weather.temperature).unwrap_or(0.0)
}

/// Humidity, 0 to 1.
#[no_mangle]
pub extern "C" fn myco_humidity() -> f32 {
    with_garden(|g| g.sim.state.weather.humidity).unwrap_or(0.0)
}

/// How hard it is raining (or snowing), 0 to 1.
#[no_mangle]
pub extern "C" fn myco_rain() -> f32 {
    with_garden(|g| g.sim.state.weather.rain).unwrap_or(0.0)
}

/// Copy the garden into the render buffers.
#[no_mangle]
pub extern "C" fn myco_render() {
    with_garden(Garden::render);
}

/// A `_ptr`/`_len` pair of exports per render buffer; the length counts records.
macro_rules! buffers {
    ($($field:ident[$stride:literal] => $ptr:ident, $len:ident;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $ptr() -> *const f32 {
            with_garden(|g| g.frame.$field.as_ptr()).unwrap_or(std::ptr::null())
        }

        #[no_mangle]
        pub extern "C" fn $len() -> u32 {
            with_garden(|g| (g.frame.$field.len() / $stride) as u32).unwrap_or(0)
        }
    )*};
}

buffers! {
    soil[1] => myco_soil_ptr, myco_soil_len;
    pebbles[2] => myco_pebbles_ptr, myco_pebbles_len;
    segments[5] => myco_segments_ptr, myco_segments_len;
    links[5] => myco_links_ptr, myco_links_len;
    tips[3] => myco_tips_ptr, myco_tips_len;
    fruits[4] => myco_fruits_ptr, myco_fruits_len;
    spores[2] => myco_spores_ptr, myco_spores_len;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame<T>(read: impl FnOnce(&Frame) -> T) -> T {
        myco_render();
        with_garden(|g| read(&g.frame)).expect("a garden")
    }

    /// A planted and fed garden, a while in.
    fn grown(seed: u32) {
        myco_new(seed);
        let centre = GRID as f32 / 2.0;
        myco_plant(centre, centre, 4);
        myco_feed(centre, centre, 14.0, 0.95);
        myco_step(1500);
    }

    #[test]
    fn nothing_happens_before_a_garden_exists() {
        myco_step(10);
        myco_plant(5.0, 5.0, 3);
        myco_feed(5.0, 5.0, 3.0, 1.0);
        myco_drop_spore(5.0, 5.0);
        myco_next_season();
        myco_nudge_weather(SKY_RAIN);
        myco_render();
        assert_eq!(myco_grid_size(), 0);
        assert_eq!(myco_soil_len(), 0);
        assert!(myco_soil_ptr().is_null());
        assert_eq!(myco_tips_len(), 0);
    }

    #[test]
    fn a_new_garden_is_empty_soil() {
        myco_new(7);
        assert_eq!(myco_grid_size() as usize, GRID);
        assert_eq!(myco_soil_len() as usize, GRID * GRID);
        assert!(!myco_soil_ptr().is_null());
        assert_eq!(myco_pebbles_len(), 60);
        assert_eq!(myco_tips_len(), 0);

        // Stepping bare soil is fine, and nothing appears on its own
        myco_step(200);
        myco_render();
        assert_eq!(myco_tips_len(), 0);
        assert_eq!(myco_segments_len(), 0);
        assert!(frame(|f| f
            .soil
            .iter()
            .all(|food| (0.0..=1.0).contains(food))));
    }

    #[test]
    fn a_planted_garden_grows() {
        grown(7);
        myco_render();
        assert!(myco_tips_len() > 4, "only {} tips", myco_tips_len());
        assert!(myco_tips_len() <= 160);
        assert!(myco_segments_len() > 0);

        let size = GRID as f32;
        frame(|f| {
            assert_eq!(f.tips.len() % 3, 0);
            assert_eq!(f.segments.len() % 5, 0);
            assert_eq!(f.links.len() % 5, 0);
            for s in f.segments.as_chunks::<5>().0 {
                assert!(s[..4].iter().all(|c| (0.0..size).contains(c)), "{s:?}");
                assert!((0.0..=1.0).contains(&s[4]), "{s:?}");
            }
            // Oldest first
            let ages: Vec<f32> = f.segments.as_chunks::<5>().0.iter().map(|s| s[4]).collect();
            assert!(ages.windows(2).all(|pair| pair[0] >= pair[1]));
        });
    }

    #[test]
    fn the_same_seed_grows_the_same_garden() {
        grown(11);
        let first = frame(|f| (f.soil.clone(), f.tips.clone(), f.segments.clone()));
        grown(11);
        let second = frame(|f| (f.soil.clone(), f.tips.clone(), f.segments.clone()));
        assert!(first == second);

        grown(12);
        assert!(first.1 != frame(|f| f.tips.clone()));
    }

    #[test]
    fn food_lands_where_it_is_dropped() {
        myco_new(3);
        let at = |x: usize, y: usize| frame(|f| f.soil[y * GRID + x]);
        // Off-centre on purpose: the soil buffer is row by row, the engine's grids are not
        let before = at(100, 20);
        myco_feed(100.5, 20.5, 5.5, 0.85);
        let after = at(100, 20);
        assert!(after > before || before >= 1.0, "{before} -> {after}");
        assert!(after > 0.8);

        // Nonsense is ignored
        myco_feed(f32::NAN, 20.0, 5.5, 0.85);
        myco_feed(50.0, 50.0, f32::INFINITY, f32::NAN);
        myco_plant(f32::NAN, f32::NAN, 5);
        assert_eq!(frame(|f| f.tips.len()), 0);
    }

    #[test]
    fn a_dropped_spore_germinates_on_a_crumb() {
        myco_new(5);
        myco_feed(40.0, 40.0, 5.5, 1.0);
        myco_drop_spore(40.0, 40.0);
        assert_eq!(frame(|f| f.spores.len() / 2), 1);
        myco_step(1);
        myco_render();
        assert_eq!(myco_spores_len(), 0);
        assert_eq!(myco_tips_len(), 1);

        // Only so many may be adrift
        for _ in 0..100 {
            myco_drop_spore(20.0, 100.0);
        }
        assert!(frame(|f| f.spores.len() / 2) <= MAX_DROPPED_SPORES);
    }

    #[test]
    fn seasons_turn_slowly_and_on_request() {
        myco_new(1);
        assert_eq!(myco_season(), 0);
        myco_step(SEASON_STEPS as u32 / 2);
        assert_eq!(myco_season(), 0);
        myco_step(SEASON_STEPS as u32 / 2 + 5);
        assert_eq!(myco_season(), 1);

        for expected in [2, 3, 0, 1] {
            myco_next_season();
            assert_eq!(myco_season(), expected);
            myco_step(1);
            assert_eq!(myco_season(), expected);
        }
    }

    #[test]
    fn a_nudge_shows_up_as_that_weather() {
        myco_new(1);
        assert_eq!(myco_weather(), SKY_CLEAR);
        for kind in [SKY_RAIN, SKY_SUN, SKY_WARM, SKY_COLD, SKY_SNOW, SKY_CLEAR] {
            myco_nudge_weather(kind);
            assert_eq!(myco_weather(), kind);
            myco_step(1);
            assert_eq!(myco_weather(), kind);
        }
        myco_nudge_weather(99);
        assert_eq!(myco_weather(), SKY_CLEAR);
    }
}
