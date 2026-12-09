//! The window for a cordyceps garden: the forest floor on the left, a count
//! of the colony and its dead on the right.

use std::time::{Duration, Instant};

use ::rand as external_rand;
use external_rand::rngs::StdRng;
use macroquad::prelude::*;

use crate::visualization::GridTexture;
use mycorust_cordyceps::{Ant, Cadaver, Census, Climate, Config, Floor, Forest, Stage, Task};

/// Side of the forest floor on screen, in pixels.
const FLOOR_PIXELS: f32 = 800.0;
const PANEL_WIDTH: f32 = 380.0;

/// Cells along the side of the forest floor.
const FOREST: usize = 96;
/// Days the colony forages before the fungus comes: long enough for its
/// trails to be there.
const SETTLE: u32 = 40;
/// Dead ants with a ripe stalk that hang beside the trails at the start, and
/// the cells between them at least.
const FIRST_DEAD: usize = 5;
const APART: f32 = 8.0;

/// Steps lived per frame at normal speed: about four days a second.
const STEPS_PER_FRAME: f32 = 4.8;
/// Time one frame may spend living them.
const BUDGET: Duration = Duration::from_millis(12);
const SPEED_RANGE: (f32, f32) = (0.0625, 64.0);
/// Frames between two counts of the garden.
const COUNT_EVERY: u64 = 15;
const DAYS_IN_YEAR: u32 = 365;

const RAIN_STEP: f32 = 1.25;
/// Fewest and most rainy days in a year the keys go to.
const RAIN_RANGE: (f32, f32) = (40.0, 330.0);

/// Places with food there is room for.
const MAX_FOOD: usize = 8;
/// Cells from the middle of the nest within which no food can be put.
const DOORSTEP: f32 = 8.0;
/// Cells within which a click on food is a click on it.
const NEAR: f32 = 4.0;

/// Spores on a cell at which their haze is at its thickest.
const THICK_SPORES: f32 = 0.004;

const PANEL: Color = Color::new(0.07, 0.08, 0.10, 1.0);
const DIM: Color = Color::new(0.62, 0.64, 0.68, 1.0);
const OUTLINE: Color = Color::new(0.08, 0.05, 0.04, 0.85);

const LITTER: Color = Color::new(0.29, 0.24, 0.17, 1.0);
const THICKET: Color = Color::new(0.16, 0.29, 0.17, 1.0);
const PATH: Color = Color::new(0.89, 0.82, 0.64, 1.0);
const SPORES: Color = Color::new(0.74, 0.48, 0.98, 1.0);
const DARK: Color = Color::new(0.07, 0.08, 0.10, 1.0);
const DRY: Color = Color::new(0.24, 0.20, 0.15, 1.0);
const WET: Color = Color::new(0.25, 0.62, 0.95, 1.0);
const NEST: Color = Color::new(0.47, 0.34, 0.23, 1.0);
const FOOD: Color = Color::new(0.63, 0.84, 0.38, 1.0);

/// A forager on her way out, one with food, and one with the fungus in her.
const WALKING: Color = Color::new(0.95, 0.92, 0.84, 1.0);
const LOADED: Color = Color::new(1.0, 0.88, 0.55, 1.0);
const CARRYING: Color = Color::new(0.92, 0.35, 0.31, 1.0);

/// A dead ant with a stalk growing, with a ripe one, one another fungus has
/// taken, and a husk.
const GROWING: Color = Color::new(0.94, 0.63, 0.24, 1.0);
const RIPE: Color = Color::new(1.0, 0.93, 0.59, 1.0);
const TAKEN: Color = Color::new(0.75, 0.86, 0.92, 1.0);
const HUSK: Color = Color::new(0.55, 0.50, 0.44, 1.0);

/// Sizes on screen, in pixels: an ant, and half a dead one.
const ANT: f32 = 3.0;
const DEAD: f32 = 5.0;

/// A colony that has foraged for some weeks under the default sky, and the
/// first dead ants with a ripe stalk beside its trails. No ant has the fungus
/// in her yet.
pub fn forest(rng: &mut StdRng) -> Forest {
    settled(Climate::default(), rng)
}

fn settled(climate: Climate, rng: &mut StdRng) -> Forest {
    let config = Config {
        climate,
        ..Config::default()
    };
    let arrivals = config.arrivals_per_year;
    let mut forest = Forest::new(config, Floor::forest(FOREST, rng));

    // The fungus comes only once the trails are there
    forest.config.arrivals_per_year = 0.0;
    forest.live_days(SETTLE, rng);
    forest.config.arrivals_per_year = arrivals;
    forest.hang_by_trails(FIRST_DEAD, APART, rng);
    forest
}

pub fn window_conf() -> Conf {
    Conf {
        window_title: "MycoRust: Cordyceps in an ant colony".to_string(),
        window_width: (FLOOR_PIXELS + PANEL_WIDTH) as i32,
        window_height: FLOOR_PIXELS as i32,
        ..Default::default()
    }
}

/// What is drawn under the ants.
#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Floor,
    Damp,
    Spores,
    Trails,
}

impl Layer {
    fn name(self) -> &'static str {
        match self {
            Layer::Floor => "the forest floor",
            Layer::Damp => "how damp the undergrowth is",
            Layer::Spores => "spores on the ground",
            Layer::Trails => "the trails",
        }
    }

    fn color(self, forest: &Forest, at: (usize, usize)) -> Color {
        let damp = forest.floor.damp[at];
        let trail = forest.trail[at].sqrt();
        let spores = (forest.spores[at] / THICK_SPORES).min(1.0).sqrt();
        match self {
            // Leaf litter is not all one shade. The trails are paler, and
            // the spores a haze over both
            Layer::Floor => {
                let mixed =
                    (at.0 as u32).wrapping_mul(73_856_093) ^ (at.1 as u32).wrapping_mul(19_349_663);
                let shade = (mixed.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0;
                let leaves = blend(BLACK, blend(LITTER, THICKET, damp), 0.82 + 0.18 * shade);
                blend(blend(leaves, PATH, 0.6 * trail), SPORES, 0.6 * spores)
            }
            Layer::Damp => blend(DRY, WET, damp),
            Layer::Spores => blend(DARK, SPORES, spores),
            Layer::Trails => blend(DARK, PATH, trail),
        }
    }
}

/// What is shown, and how fast the days go.
struct View {
    paused: bool,
    speed: f32,
    layer: Layer,
}

/// How a forager outside the nest is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Walking,
    /// On her way home with food.
    Loaded,
    /// With the fungus in her, and still at work.
    Carrying,
    /// Driven off the trail by it, to bite into a leaf.
    Straying,
}

impl Look {
    /// `None` for an ant in the nest.
    fn of(ant: &Ant) -> Option<Self> {
        match (ant.task, ant.infection) {
            (Task::Resting, _) => None,
            (Task::Straying, _) => Some(Look::Straying),
            (_, Some(_)) => Some(Look::Carrying),
            _ if ant.loaded => Some(Look::Loaded),
            _ => Some(Look::Walking),
        }
    }

    fn draw(self, x: f32, y: f32) {
        match self {
            Look::Walking => draw_circle(x, y, ANT, WALKING),
            Look::Loaded => draw_circle(x, y, ANT, LOADED),
            Look::Carrying => draw_circle(x, y, 1.25 * ANT, CARRYING),
            Look::Straying => {
                draw_circle(x, y, 1.6 * ANT, CARRYING);
                draw_circle_lines(x, y, 1.6 * ANT + 2.5, 1.5, WHITE);
            }
        }
    }
}

/// What the panel says of the forest.
struct Count {
    census: Census,
    /// Foragers outside the nest, by how they are drawn.
    out: [u32; 4],
    /// Dead ants another fungus has grown over.
    taken: u32,
}

impl Count {
    fn of(forest: &Forest) -> Self {
        let mut out = [0; 4];
        for look in forest.colony.ants.iter().filter_map(Look::of) {
            out[look as usize] += 1;
        }
        let taken = |cadaver: &&Cadaver| cadaver.stage == Stage::Taken;
        Self {
            census: forest.census(),
            out,
            taken: forest.cadavers.iter().filter(taken).count() as u32,
        }
    }
}

pub async fn cordyceps_main(mut forest: Forest, mut rng: StdRng, screenshot_after: Option<u64>) {
    let mut floor = GridTexture::new(forest.size());
    let mut view = View {
        paused: false,
        speed: 1.0,
        layer: Layer::Floor,
    };
    let mut count = Count::of(&forest);
    let mut carry = 0.0;
    let mut frames_drawn = 0u64;

    loop {
        let mut take_screenshot = false;
        let mut touched = handle_keys(&mut forest, &mut view, &mut take_screenshot, &mut rng);
        touched |= handle_mouse(&mut forest);
        if !view.paused {
            carry += STEPS_PER_FRAME * view.speed;
            let steps = carry.floor();
            carry -= steps;
            let started = Instant::now();
            for _ in 0..steps as usize {
                forest.step(&mut rng);
                if started.elapsed() > BUDGET {
                    break;
                }
            }
        }
        if frames_drawn.is_multiple_of(COUNT_EVERY) || touched {
            count = Count::of(&forest);
        }

        clear_background(PANEL);
        floor.paint(|x, y| view.layer.color(&forest, (x, y)));
        floor.draw(0.0, 0.0, FLOOR_PIXELS);
        let scale = FLOOR_PIXELS / forest.size() as f32;
        draw_food(&forest, scale);
        draw_nest(&forest, scale);
        draw_dead(&forest, scale);
        draw_ants(&forest, scale);
        draw_panel(&forest, &view, &count, FLOOR_PIXELS);

        frames_drawn += 1;
        let last_frame = screenshot_after.is_some_and(|frames| frames_drawn >= frames);
        if take_screenshot || last_frame {
            let filename = format!("mycorust_screenshot_{}.png", crate::unix_timestamp());
            match crate::capture_screenshot(&filename) {
                Ok(_) => println!("Screenshot saved: {}", filename),
                Err(e) => eprintln!("Failed to save screenshot {}: {}", filename, e),
            }
        }
        if last_frame {
            return;
        }

        next_frame().await;
    }
}

/// Returns whether a key changed the forest itself.
fn handle_keys(
    forest: &mut Forest,
    view: &mut View,
    take_screenshot: &mut bool,
    rng: &mut StdRng,
) -> bool {
    if is_key_pressed(KeyCode::Space) {
        view.paused = !view.paused;
    }
    // Another forest, under the sky as it has been set
    let restart = is_key_pressed(KeyCode::R);
    if restart {
        *forest = settled(forest.config.climate.clone(), rng);
    }

    let climate = &mut forest.config.climate;
    if is_key_pressed(KeyCode::Up) {
        climate.rainy_days = (climate.rainy_days * RAIN_STEP).min(RAIN_RANGE.1);
    }
    if is_key_pressed(KeyCode::Down) {
        climate.rainy_days = (climate.rainy_days / RAIN_STEP).max(RAIN_RANGE.0);
    }

    // Speed, with Shift as in the main window
    if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
        if is_key_pressed(KeyCode::Right) {
            view.speed = (view.speed * 2.0).min(SPEED_RANGE.1);
        }
        if is_key_pressed(KeyCode::Left) {
            view.speed = (view.speed / 2.0).max(SPEED_RANGE.0);
        }
    }

    for (key, layer) in [
        (KeyCode::Key1, Layer::Floor),
        (KeyCode::Key2, Layer::Damp),
        (KeyCode::Key3, Layer::Spores),
        (KeyCode::Key4, Layer::Trails),
    ] {
        if is_key_pressed(key) {
            view.layer = layer;
        }
    }
    if is_key_pressed(KeyCode::P) {
        *take_screenshot = true;
    }
    restart
}

/// A click hangs a dead ant with a ripe stalk, though not over the nest. A
/// right click takes away the food it is on, or puts food down: only so many
/// places have room, and none on the doorstep of the nest. Returns whether
/// the forest changed.
fn handle_mouse(forest: &mut Forest) -> bool {
    let size = forest.size() as f32;
    let (x, y) = mouse_position();
    let (x, y) = (x * size / FLOOR_PIXELS, y * size / FLOOR_PIXELS);
    if !(0.0..size).contains(&x) || !(0.0..size).contains(&y) {
        return false;
    }

    if is_mouse_button_pressed(MouseButton::Left) {
        let (x, y) = (x as usize, y as usize);
        return !forest.floor.at_nest(x, y) && forest.hang(x, y);
    }
    if is_mouse_button_pressed(MouseButton::Right) {
        let floor = &mut forest.floor;
        let away = |at: &(f32, f32)| (at.0 - x).hypot(at.1 - y);
        let nearest = floor.food.iter().map(away).enumerate();
        let under = nearest
            .filter(|(_, away)| *away <= NEAR)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, _)) = under {
            // The trail to it fades by itself
            floor.food.remove(index);
            return true;
        }
        let from_nest = (x - floor.nest.0).hypot(y - floor.nest.1);
        if from_nest >= DOORSTEP && floor.food.len() < MAX_FOOD {
            floor.food.push((x, y));
            return true;
        }
    }
    false
}

fn blend(from: Color, to: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        from.r + (to.r - from.r) * t,
        from.g + (to.g - from.g) * t,
        from.b + (to.b - from.b) * t,
        1.0,
    )
}

/// Food is a patch of green with a few leaves on it, as wide as an ant can
/// load up from.
fn draw_food(forest: &Forest, scale: f32) {
    for (place, food) in forest.floor.food.iter().enumerate() {
        let (x, y) = (food.0 * scale, food.1 * scale);
        draw_circle(x, y, 3.0 * scale, Color { a: 0.22, ..FOOD });
        draw_circle(x, y, 0.6 * scale, FOOD);
        for leaf in 1..5 {
            let turn = leaf as f32 / 5.0 * std::f32::consts::TAU + place as f32;
            let (across, down) = (turn.cos() * 1.5 * scale, turn.sin() * 1.5 * scale);
            draw_circle(x + across, y + down, 0.6 * scale, FOOD);
        }
    }
}

/// The nest is a mound of earth with a way in.
fn draw_nest(forest: &Forest, scale: f32) {
    let (x, y) = (forest.floor.nest.0 * scale, forest.floor.nest.1 * scale);
    let mound = 2.6 * scale;
    draw_circle(x, y, mound, blend(NEST, BLACK, 0.35));
    draw_circle(x - 0.1 * mound, y - 0.1 * mound, 0.75 * mound, NEST);
    draw_circle(
        x - 0.2 * mound,
        y - 0.2 * mound,
        0.4 * mound,
        blend(NEST, WHITE, 0.15),
    );
    draw_circle(x, y, 0.3 * mound, OUTLINE);
}

/// A dead ant with a stalk growing or a ripe one.
fn draw_stalk(x: f32, y: f32, reach: f32, color: Color) {
    draw_poly(x, y, 4, reach, 0.0, color);
    draw_poly_lines(x, y, 4, reach, 0.0, 1.0, OUTLINE);
}

/// A dead ant with nothing alive in her.
fn draw_husk(x: f32, y: f32, color: Color) {
    draw_rectangle(x - DEAD / 2.0, y - DEAD / 2.0, DEAD, DEAD, color);
    draw_rectangle_lines(x - DEAD / 2.0, y - DEAD / 2.0, DEAD, DEAD, 1.0, OUTLINE);
}

/// The dead ants on their leaves, those with the fungus alive in them over
/// the husks.
fn draw_dead(forest: &Forest, scale: f32) {
    for alive in [false, true] {
        let dead = forest.cadavers.iter();
        for cadaver in dead.filter(|cadaver| cadaver.stage.alive() == alive) {
            let (x, y) = cadaver.spot();
            let (x, y) = (x * scale, y * scale);
            match cadaver.stage {
                Stage::Growing => draw_stalk(x, y, 0.9 * DEAD, GROWING),
                Stage::Fruiting => draw_stalk(x, y, 1.25 * DEAD, RIPE),
                Stage::Taken => draw_husk(x, y, TAKEN),
                Stage::Spent | Stage::Dried => draw_husk(x, y, HUSK),
                // She hangs no longer
                Stage::Lost => {}
            }
        }
    }
}

/// The foragers outside the nest.
fn draw_ants(forest: &Forest, scale: f32) {
    for ant in &forest.colony.ants {
        if let Some(look) = Look::of(ant) {
            look.draw((ant.x as f32 + 0.5) * scale, (ant.y as f32 + 0.5) * scale);
        }
    }
}

/// Lines of text down the panel.
struct Lines {
    x: f32,
    y: f32,
}

impl Lines {
    fn line(&mut self, text: &str, size: f32, color: Color) {
        draw_text(text, self.x, self.y, size, color);
        self.y += size + 5.0;
    }

    fn gap(&mut self, height: f32) {
        self.y += height;
    }

    /// A count with what it counts, and how that is drawn on the floor.
    fn row(&mut self, mark: impl FnOnce(f32, f32), name: &str, count: u32) {
        mark(self.x + 6.0, self.y - 5.0);
        draw_text(name, self.x + 20.0, self.y, 18.0, WHITE);
        draw_text(&count.to_string(), self.x + 284.0, self.y, 18.0, WHITE);
        self.y += 22.0;
    }
}

fn draw_panel(forest: &Forest, view: &View, count: &Count, left: f32) {
    let mut panel = Lines {
        x: left + 16.0,
        y: 32.0,
    };
    panel.line("Cordyceps in an ant colony", 24.0, WHITE);
    panel.gap(6.0);

    let (year, day) = (forest.day / DAYS_IN_YEAR, forest.day % DAYS_IN_YEAR);
    panel.line(&format!("year {}   day {}", year, day + 1), 22.0, WHITE);
    let today = if forest.today.rain { "rain" } else { "dry" };
    panel.line(
        &format!(
            "{:.0} rainy days a year   today {}",
            forest.config.climate.rainy_days, today
        ),
        18.0,
        WHITE,
    );
    let state = if view.paused { "paused" } else { "running" };
    panel.line(&format!("speed {:.2}x   {}", view.speed, state), 18.0, DIM);
    panel.gap(14.0);

    // The colony, and its foragers outside the nest as they are drawn
    let census = &count.census;
    panel.row(|_, _| {}, "Ants in the colony", forest.colony.size());
    for (look, name) in [
        (Look::Walking, "out looking for food"),
        (Look::Loaded, "on their way home with it"),
        (Look::Carrying, "at work with the fungus"),
        (Look::Straying, "off the trail, to bite a leaf"),
    ] {
        panel.row(|x, y| look.draw(x, y), name, count.out[look as usize]);
    }
    panel.row(|_, _| {}, "with the fungus, nest and all", census.infected);
    panel.gap(10.0);

    // The dead on their leaves
    let stalk = |reach: f32, color: Color| move |x: f32, y: f32| draw_stalk(x, y, reach, color);
    let husk = |color: Color| move |x: f32, y: f32| draw_husk(x, y, color);
    let hanging = census.growing + census.fruiting + census.husks;
    panel.row(|_, _| {}, "Dead ants on leaves", hanging);
    panel.row(
        stalk(0.9 * DEAD, GROWING),
        "a stalk growing",
        census.growing,
    );
    panel.row(
        stalk(1.25 * DEAD, RIPE),
        "a ripe stalk, shedding",
        census.fruiting,
    );
    panel.row(husk(TAKEN), "taken by another fungus", count.taken);
    panel.row(
        husk(HUSK),
        "husks: spent or dried",
        census.husks - count.taken,
    );
    panel.gap(10.0);

    let tally = &forest.tally;
    for line in [
        "since this forest began".to_string(),
        format!(
            "caught the fungus {}   bit a leaf {}",
            tally.infections, tally.bitten
        ),
        format!(
            "stalks ripe {}   taken {}   dried {}   lost {}",
            tally.fruited, tally.taken, tally.dried, tally.lost
        ),
    ] {
        panel.line(&line, 16.0, DIM);
    }
    panel.gap(14.0);

    panel.line(&format!("under the ants: {}", view.layer.name()), 18.0, DIM);
    panel.gap(14.0);

    for key in [
        "Space         pause",
        "Up / Down     more / fewer rainy days",
        "Shift+arrows  faster / slower",
        "1 2 3 4       floor, damp, spores, trails",
        "Click         hang a dead ant",
        "Right click   food: put down, take away",
        "R             another forest",
        "P             screenshot",
    ] {
        panel.line(key, 16.0, WHITE);
    }
    panel.gap(16.0);

    for note in [
        "An invented colony in an invented forest.",
        "A toy model: nothing is fitted.",
    ] {
        panel.line(note, 16.0, DIM);
    }
}
