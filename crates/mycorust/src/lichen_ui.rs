//! The window for a lichen garden: the rock on the left, a count of what
//! grows on it on the right.

use std::time::{Duration, Instant};

use ::rand as external_rand;
use external_rand::rngs::StdRng;
use macroquad::prelude::*;

use crate::visualization::GridTexture;
use mycorust_lichen::{Census, Community, Config, Map, Surface};

/// Side of the rock on screen, in pixels, whatever the size of its grid.
const ROCK_PIXELS: f32 = 800.0;
const PANEL_WIDTH: f32 = 380.0;

/// Cells along the side of a boulder made for the window.
const BOULDER: usize = 160;
/// How dirty the air is in the middle of a town of a map, and the cells over
/// which that falls to about a third.
const TOWN_AIR: (f32, f32) = (0.6, 5.0);
/// The same for the ammonia of a farm.
const FARM_AIR: (f32, f32) = (0.6, 5.0);
/// Fragments of each lichen that land on a map in a year.
const MAP_ARRIVALS: f32 = 40.0;
/// Chance in a year that a thallus is scraped off, while losses are on.
const LOSSES: f32 = 0.002;

/// Days lived per frame at normal speed: about ten years a second.
const DAYS_PER_FRAME: f32 = 60.0;
/// Time one frame may spend living them.
const BUDGET: Duration = Duration::from_millis(12);
const SPEED_RANGE: (f32, f32) = (0.125, 8.0);
/// Frames between two counts of the garden.
const COUNT_EVERY: u64 = 15;

const RAIN_STEP: f32 = 1.25;
/// Fewest and most showers in a year the keys go to.
const RAIN_RANGE: (f32, f32) = (20.0, 600.0);

/// Soil at which the soil layer is at its darkest, and nitrogen at which it
/// is at its greenest.
const DEEP_SOIL: f32 = 6.0;
const RICH_SOIL: f32 = 1.0;

const WATER: Color = Color::new(0.05, 0.10, 0.22, 1.0);
const GROUND: Color = Color::new(0.09, 0.10, 0.11, 1.0);
const SHADE: Color = Color::new(0.30, 0.31, 0.33, 1.0);
const SUNLIT: Color = Color::new(0.58, 0.57, 0.54, 1.0);
const PANEL: Color = Color::new(0.07, 0.08, 0.10, 1.0);
const DIM: Color = Color::new(0.62, 0.64, 0.68, 1.0);
const FARM: Color = Color::new(0.75, 0.95, 0.40, 1.0);
/// One colour for each lichen of the config, in its order: the defaults are a
/// yellow-green crust, an orange rosette, a pale beard and a dark jelly.
const LICHENS: [Color; 6] = [
    Color::new(0.74, 0.82, 0.22, 1.0),
    Color::new(0.96, 0.58, 0.12, 1.0),
    Color::new(0.66, 0.88, 0.84, 1.0),
    Color::new(0.20, 0.30, 0.16, 1.0),
    Color::new(0.80, 0.45, 0.70, 1.0),
    Color::new(0.45, 0.60, 0.95, 1.0),
];

/// What the window grows lichens on: a boulder made for it, or the land of a
/// map.
pub struct Garden {
    pub community: Community,
    map: Option<Map>,
    /// Whether the towns of the map smoke, and whether its farms leave
    /// ammonia in the air.
    smoke: bool,
    ammonia: bool,
}

impl Garden {
    pub fn boulder(rng: &mut StdRng) -> Self {
        let config = Config {
            losses_per_year: LOSSES,
            ..Config::default()
        };
        Self {
            community: Community::new(config, Surface::boulder(BOULDER, rng)),
            map: None,
            smoke: false,
            ammonia: false,
        }
    }

    /// The land of a map, each town dirtying the air around it and each farm
    /// leaving ammonia in it. A cell is a place there and not a patch of
    /// rock, so cells do not feed each other.
    pub fn on_map(map: Map) -> Self {
        let mut config = Config {
            arrivals_per_year: MAP_ARRIVALS,
            losses_per_year: LOSSES,
            ..Config::default()
        };
        for species in &mut config.species {
            species.sharing = 0.0;
        }
        let surface = Surface::from_map(&map, TOWN_AIR, FARM_AIR);
        Self {
            community: Community::new(config, surface),
            map: Some(map),
            smoke: true,
            ammonia: true,
        }
    }

    /// The air of the map made again, from the towns and farms that are
    /// switched on. The lichens stay as they are.
    fn air(&mut self) {
        let Some(map) = &self.map else { return };
        let surface = &mut self.community.surface;
        surface.clear_air();
        for town in map.towns.iter().filter(|_| self.smoke) {
            surface.pollute(town.x, town.y, TOWN_AIR.0, TOWN_AIR.1);
        }
        for farm in map.farms.iter().filter(|_| self.ammonia) {
            surface.manure(farm.x, farm.y, FARM_AIR.0, FARM_AIR.1);
        }
    }

    fn title(&self) -> String {
        match &self.map {
            Some(map) => format!("Lichens: {}", map.title),
            None => "Lichens on a boulder".to_string(),
        }
    }

    /// Bare rock again, under the sky as it has been set: another boulder, or
    /// the same map.
    fn restart(&mut self, rng: &mut StdRng) {
        let config = self.community.config.clone();
        let surface = match &self.map {
            Some(_) => self.community.surface.clone(),
            None => Surface::boulder(BOULDER, rng),
        };
        self.community = Community::new(config, surface);
    }
}

pub fn window_conf(garden: &Garden) -> Conf {
    Conf {
        window_title: format!("MycoRust: {}", garden.title()),
        window_width: (ROCK_PIXELS + PANEL_WIDTH) as i32,
        window_height: ROCK_PIXELS as i32,
        ..Default::default()
    }
}

/// What is drawn under the lichens.
#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Rock,
    Light,
    Water,
    Air,
    Soil,
}

impl Layer {
    fn name(self) -> &'static str {
        match self {
            Layer::Rock => "the rock",
            Layer::Light => "light and wind",
            Layer::Water => "water the rock holds",
            Layer::Air => "smoke red, ammonia green",
            Layer::Soil => "soil, greener with nitrogen",
        }
    }

    fn color(self, community: &Community, at: (usize, usize)) -> Color {
        let surface = &community.surface;
        match self {
            // Sunlit rock is paler, and the cracks that hold water darker
            Layer::Rock => {
                let pale = surface.exposure[at] - 0.35 * (surface.holding[at] - 0.5);
                blend(SHADE, SUNLIT, pale)
            }
            Layer::Light => blend(
                Color::new(0.08, 0.08, 0.14, 1.0),
                Color::new(1.0, 0.86, 0.35, 1.0),
                surface.exposure[at],
            ),
            Layer::Water => blend(
                Color::new(0.20, 0.17, 0.14, 1.0),
                Color::new(0.25, 0.62, 0.95, 1.0),
                surface.holding[at],
            ),
            Layer::Air => {
                let smoky = blend(
                    Color::new(0.16, 0.22, 0.20, 1.0),
                    Color::new(0.92, 0.30, 0.18, 1.0),
                    surface.pollution[at].sqrt(),
                );
                blend(
                    smoky,
                    Color::new(0.55, 0.85, 0.25, 1.0),
                    surface.ammonia[at].sqrt(),
                )
            }
            Layer::Soil => {
                let soil = (community.soil[at] / DEEP_SOIL).min(1.0).sqrt();
                let nitrogen = (community.nitrogen[at] / RICH_SOIL).min(1.0).sqrt();
                let earth = blend(SHADE, Color::new(0.45, 0.28, 0.12, 1.0), soil);
                blend(earth, Color::new(0.30, 0.75, 0.35, 1.0), 0.7 * nitrogen)
            }
        }
    }
}

/// What is shown, and how fast the years go.
struct View {
    paused: bool,
    speed: f32,
    layer: Layer,
    lichens: bool,
    names: bool,
}

pub async fn lichen_main(mut garden: Garden, mut rng: StdRng, screenshot_after: Option<u64>) {
    let mut rock = GridTexture::new(garden.community.size());
    let mut view = View {
        paused: false,
        speed: 1.0,
        layer: Layer::Rock,
        lichens: true,
        names: true,
    };
    let mut census = garden.community.census();
    let mut carry = 0.0;
    let mut frames_drawn = 0u64;

    loop {
        let mut take_screenshot = false;
        handle_keys(&mut garden, &mut view, &mut take_screenshot, &mut rng);
        if !view.paused {
            carry += DAYS_PER_FRAME * view.speed;
            let days = carry.floor();
            carry -= days;
            let started = Instant::now();
            for _ in 0..days as usize {
                garden.community.step(&mut rng);
                if started.elapsed() > BUDGET {
                    break;
                }
            }
        }
        if frames_drawn.is_multiple_of(COUNT_EVERY) || garden.community.day == 0 {
            census = garden.community.census();
        }

        clear_background(PANEL);
        paint(&mut rock, &garden, &view);
        rock.draw(0.0, 0.0, ROCK_PIXELS);
        if let Some(map) = &garden.map {
            draw_places(map, ROCK_PIXELS / map.grid_size as f32, view.names);
        }
        draw_panel(&garden, &view, &census, ROCK_PIXELS);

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

fn handle_keys(garden: &mut Garden, view: &mut View, take_screenshot: &mut bool, rng: &mut StdRng) {
    if is_key_pressed(KeyCode::Space) {
        view.paused = !view.paused;
    }
    if is_key_pressed(KeyCode::R) {
        garden.restart(rng);
    }

    let climate = &mut garden.community.config.climate;
    if is_key_pressed(KeyCode::Up) {
        climate.showers_per_year = (climate.showers_per_year * RAIN_STEP).min(RAIN_RANGE.1);
    }
    if is_key_pressed(KeyCode::Down) {
        climate.showers_per_year = (climate.showers_per_year / RAIN_STEP).max(RAIN_RANGE.0);
    }
    if is_key_pressed(KeyCode::S) {
        let losses = &mut garden.community.config.losses_per_year;
        *losses = if *losses > 0.0 { 0.0 } else { LOSSES };
    }
    // The towns and the farms of a map, switched off and on again
    if garden.map.is_some() {
        if is_key_pressed(KeyCode::A) {
            garden.smoke = !garden.smoke;
            garden.air();
        }
        if is_key_pressed(KeyCode::F) {
            garden.ammonia = !garden.ammonia;
            garden.air();
        }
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
        (KeyCode::Key1, Layer::Rock),
        (KeyCode::Key2, Layer::Light),
        (KeyCode::Key3, Layer::Water),
        (KeyCode::Key4, Layer::Air),
        (KeyCode::Key5, Layer::Soil),
    ] {
        if is_key_pressed(key) {
            view.layer = layer;
        }
    }
    if is_key_pressed(KeyCode::H) {
        view.lichens = !view.lichens;
    }
    if is_key_pressed(KeyCode::L) {
        view.names = !view.names;
    }
    if is_key_pressed(KeyCode::P) {
        *take_screenshot = true;
    }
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

fn lichen_color(species: usize) -> Color {
    LICHENS[species % LICHENS.len()]
}

/// The rock, the chosen layer on it, and the lichens over that: every thallus
/// a shade of its own, to tell it from its neighbours.
fn paint(rock: &mut GridTexture, garden: &Garden, view: &View) {
    let community = &garden.community;
    let off_rock = if garden.map.is_some() { WATER } else { GROUND };
    rock.paint(|x, y| {
        let at = (x, y);
        if !community.surface.rock[at] {
            return off_rock;
        }
        match community.species_at(x, y) {
            Some(species) if view.lichens => {
                let shade = (community.owner[at].wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0;
                blend(BLACK, lichen_color(species), 0.82 + 0.18 * shade)
            }
            _ => view.layer.color(community, at),
        }
    });
}

/// The towns of a map as dots and its farms as squares.
fn draw_places(map: &Map, scale: f32, names: bool) {
    let label = |name: &str, x: f32, y: f32| {
        if names {
            draw_text(name, x + 8.0, y + 5.0, 16.0, BLACK);
            draw_text(name, x + 7.0, y + 4.0, 16.0, WHITE);
        }
    };
    for town in &map.towns {
        let (x, y) = (town.x * scale, town.y * scale);
        draw_circle(x, y, 4.0, BLACK);
        draw_circle(x, y, 2.5, WHITE);
        label(&town.name, x, y);
    }
    for farm in &map.farms {
        let (x, y) = (farm.x * scale, farm.y * scale);
        draw_rectangle(x - 4.0, y - 4.0, 8.0, 8.0, BLACK);
        draw_rectangle(x - 2.5, y - 2.5, 5.0, 5.0, FARM);
        label(&farm.name, x, y);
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
}

fn draw_panel(garden: &Garden, view: &View, census: &Census, left: f32) {
    let community = &garden.community;
    let mut panel = Lines {
        x: left + 16.0,
        y: 32.0,
    };
    // A long map title is set smaller, to stay inside the panel
    let title = garden.title();
    let room = PANEL_WIDTH - 32.0;
    let wide = measure_text(&title, None, 24, 1.0).width;
    draw_text(
        &title,
        panel.x,
        panel.y,
        24.0 * (room / wide).min(1.0),
        WHITE,
    );
    panel.gap(35.0);

    panel.line(&format!("year {:.0}", community.years()), 22.0, WHITE);
    let config = &community.config;
    let losses = if config.losses_per_year > 0.0 {
        "on"
    } else {
        "off"
    };
    panel.line(
        &format!(
            "{:.0} showers a year   losses {}",
            config.climate.showers_per_year, losses
        ),
        18.0,
        WHITE,
    );
    let state = if view.paused { "paused" } else { "running" };
    panel.line(&format!("speed {:.2}x   {}", view.speed, state), 18.0, DIM);
    panel.gap(14.0);

    // What each lichen holds
    const COLUMNS: [f32; 3] = [150.0, 214.0, 284.0];
    let x = panel.x;
    for (heading, column) in ["cover", "thalli", "widest"].iter().zip(COLUMNS) {
        draw_text(heading, x + column, panel.y, 16.0, DIM);
    }
    panel.gap(22.0);
    for (index, (species, standing)) in config.species.iter().zip(&census.species).enumerate() {
        draw_rectangle(x, panel.y - 11.0, 12.0, 12.0, lichen_color(index));
        draw_text(&species.name, x + 20.0, panel.y, 18.0, WHITE);
        let cells = [
            format!("{:.1}%", standing.cover * 100.0),
            format!("{}", standing.thalli),
            format!("{:.0}", standing.largest),
        ];
        for (cell, column) in cells.iter().zip(COLUMNS) {
            draw_text(cell, x + column, panel.y, 18.0, WHITE);
        }
        panel.gap(22.0);
    }
    draw_text("Bare rock", x + 20.0, panel.y, 18.0, DIM);
    let bare = format!("{:.1}%", census.bare * 100.0);
    draw_text(&bare, x + COLUMNS[0], panel.y, 18.0, DIM);
    panel.gap(30.0);

    panel.line(
        &format!("soil {:.2}   nitrogen {:.3}", census.soil, census.nitrogen),
        18.0,
        WHITE,
    );
    panel.line(
        &format!("under the lichens: {}", view.layer.name()),
        18.0,
        DIM,
    );
    panel.gap(14.0);

    for note in [
        "cover   share of the rock",
        "widest  its largest thallus, in cells",
        "soil    made of the rock and of dead",
        "        lichen, on an average cell",
    ] {
        panel.line(note, 16.0, DIM);
    }
    panel.gap(16.0);

    let on = |on: bool| if on { "on" } else { "off" };
    let air = format!(
        "A / F         smoke {} / ammonia {}",
        on(garden.smoke),
        on(garden.ammonia)
    );
    let show = if garden.map.is_some() {
        "H / L         lichens / names"
    } else {
        "H             lichens"
    };
    for key in [
        "Space         pause",
        "Up / Down     more / fewer showers",
        "Shift+arrows  faster / slower",
        "S             losses: rockfall, snails",
        air.as_str(),
        "1             the rock",
        "2             light and wind",
        "3             water the rock holds",
        "4             smoke and ammonia",
        "5             soil",
        show,
        "R             bare rock again",
        "P             screenshot",
    ] {
        // A boulder has neither towns nor farms
        if garden.map.is_some() || !key.starts_with("A / F") {
            panel.line(key, 16.0, WHITE);
        }
    }
    panel.gap(16.0);

    let ground = if garden.map.is_some() {
        "On a map a cell is a place: read where"
    } else {
        "Four invented lichens on an invented"
    };
    let more = if garden.map.is_some() {
        "each lichen lives, not how fast it grew."
    } else {
        "boulder. A toy model: nothing is fitted."
    };
    for note in [ground, more] {
        panel.line(note, 16.0, DIM);
    }
}
