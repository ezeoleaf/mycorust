//! The window for a transit scenario: the map on the left, the run's progress
//! and the comparison with the railways on the right.

use std::time::{Duration, Instant};

use ::rand as external_rand;
use external_rand::rngs::StdRng;
use macroquad::prelude::*;

use crate::visualization::GridTexture;
use mycorust_mycelium::transit::{Measures, Phase, Scenario, TransitNetwork, TransitRun};

/// Side of the map on screen, in pixels, whatever the size of its grid.
const MAP_PIXELS: f32 = 800.0;
const PANEL_WIDTH: f32 = 380.0;

/// Simulation steps per frame while exploring, at normal speed.
const EXPLORE_STEPS_PER_FRAME: f32 = 4.0;
/// Rounds of thinning per frame at normal speed, if they fit in the frame.
const THINNING_ROUNDS_PER_FRAME: f32 = 8.0;
/// Time one frame may spend thinning. The first rounds, on everything the
/// mycelium explored, take longer than this each.
const THINNING_BUDGET: Duration = Duration::from_millis(12);
/// Rounds of thinning between two readings of the network's measures.
const MEASURE_EVERY: usize = 25;

/// Maps with more towns than this start with the names hidden.
const MOST_NAMES: usize = 60;

const FLOW_STEP: f32 = 1.5;
const FLOW_RANGE: (f32, f32) = (0.25, 16.0);
const SPEED_RANGE: (f32, f32) = (0.25, 8.0);

const WATER: Color = Color::new(0.05, 0.10, 0.22, 1.0);
const PLAIN: Color = Color::new(0.15, 0.21, 0.15, 1.0);
const PEAK: Color = Color::new(0.47, 0.40, 0.30, 1.0);
const TRAIL: Color = Color::new(0.85, 0.87, 0.75, 0.55);
const TIP: Color = Color::new(1.0, 1.0, 1.0, 0.9);
const TUBE: Color = Color::new(1.0, 0.82, 0.22, 1.0);
const RAIL: Color = Color::new(0.45, 0.80, 1.0, 0.9);
const TREE: Color = Color::new(1.0, 0.50, 0.75, 0.9);
const PANEL: Color = Color::new(0.07, 0.08, 0.10, 1.0);
const DIM: Color = Color::new(0.62, 0.64, 0.68, 1.0);

pub fn window_conf(scenario: &Scenario) -> Conf {
    Conf {
        window_title: format!("MycoRust: {}", scenario.title),
        window_width: (MAP_PIXELS + PANEL_WIDTH) as i32,
        window_height: MAP_PIXELS as i32,
        ..Default::default()
    }
}

/// What is shown, and how fast the run goes.
struct View {
    paused: bool,
    speed: f32,
    mycelium: bool,
    rail: bool,
    tree: bool,
    names: bool,
}

/// The measures the panel compares, read again as the network thins.
struct Scores {
    tree: Measures,
    rail: Measures,
    grown: Option<Measures>,
    /// Round of thinning `grown` was read at.
    read_at: usize,
}

impl Scores {
    fn new(tree: &TransitNetwork, rail: &TransitNetwork) -> Self {
        Self {
            tree: tree.measures(),
            rail: rail.measures(),
            grown: None,
            read_at: 0,
        }
    }

    fn update(&mut self, run: &TransitRun) {
        let Some(network) = &run.network else {
            self.grown = None;
            return;
        };
        let stale = network.iterations < self.read_at
            || network.iterations >= self.read_at + MEASURE_EVERY
            || (run.phase() == Phase::Settled && network.iterations != self.read_at);
        if self.grown.is_none() || stale {
            self.grown = Some(network.measures());
            self.read_at = network.iterations;
        }
    }
}

/// The mycelium's trails, drawn once each into a texture the size of the map.
struct TrailLayer {
    target: RenderTarget,
    camera: Camera2D,
    /// Edges of the mycelium graph drawn so far.
    drawn: usize,
    /// Width of a trail, in grid cells: one pixel of the texture.
    thickness: f32,
}

impl TrailLayer {
    fn new(scenario: &Scenario) -> Self {
        let grid = scenario.grid_size as f32;
        let pixels = MAP_PIXELS as u32;
        let target = render_target(pixels, pixels);
        target.texture.set_filter(FilterMode::Linear);
        let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, grid, grid));
        camera.render_target = Some(target.clone());
        Self {
            target,
            camera,
            drawn: 0,
            thickness: grid / MAP_PIXELS,
        }
    }

    /// Draw the trails grown since the last call. Leaves the default camera set.
    fn sync(&mut self, run: &TransitRun) {
        let graph = &run.sim.state.graph;
        if graph.edges.len() == self.drawn {
            return;
        }
        set_camera(&self.camera);
        if graph.edges.len() < self.drawn {
            // A new run
            clear_background(BLANK);
            self.drawn = 0;
        }
        for edge in &graph.edges[self.drawn..] {
            let (a, b) = (&graph.nodes[edge.a as usize], &graph.nodes[edge.b as usize]);
            draw_line(a.x, a.y, b.x, b.y, self.thickness, TRAIL);
        }
        self.drawn = graph.edges.len();
        set_default_camera();
    }

    fn draw(&self, size: f32, alpha: f32) {
        draw_texture_ex(
            &self.target.texture,
            0.0,
            0.0,
            Color::new(1.0, 1.0, 1.0, alpha),
            DrawTextureParams {
                dest_size: Some(vec2(size, size)),
                // Render targets come out upside down
                flip_y: true,
                ..Default::default()
            },
        );
    }
}

pub async fn transit_main(mut run: TransitRun, mut rng: StdRng, screenshot_after: Option<u64>) {
    let map_size = MAP_PIXELS;
    // Screen pixels per grid cell
    let scale = MAP_PIXELS / run.scenario.grid_size as f32;
    let mut land = GridTexture::new(run.scenario.grid_size);
    let (water, relief) = (&run.scenario.water, &run.scenario.relief);
    land.paint(|x, y| {
        if water[(x, y)] {
            WATER
        } else {
            blend(PLAIN, PEAK, relief[(x, y)])
        }
    });

    let rail = TransitNetwork::railways(&run.scenario);
    let tree = TransitNetwork::spanning_tree(&run.scenario);
    let mut scores = Scores::new(&tree, &rail);
    let mut trails = TrailLayer::new(&run.scenario);
    let mut view = View {
        paused: false,
        speed: 1.0,
        mycelium: true,
        rail: false,
        tree: false,
        // Too many names hide a small map
        names: run.scenario.towns.len() <= MOST_NAMES,
    };
    let mut explore_carry = 0.0;
    let mut frames_drawn = 0u64;

    loop {
        let mut take_screenshot = false;
        handle_keys(&mut run, &mut view, &mut take_screenshot, &mut rng);
        if !view.paused {
            advance(&mut run, &mut rng, view.speed, &mut explore_carry);
        }
        scores.update(&run);

        clear_background(PANEL);
        trails.sync(&run);
        land.draw(0.0, 0.0, map_size);
        if view.mycelium {
            // The trails step back once the network is being thinned
            let alpha = if run.network.is_some() { 0.3 } else { 1.0 };
            trails.draw(map_size, alpha);
        }
        if view.tree {
            draw_links(&tree, scale, 2.0, TREE);
        }
        if view.rail {
            draw_links(&rail, scale, 2.0, RAIL);
        }
        match &run.network {
            Some(network) => draw_tubes(network, scale),
            None => draw_tips(&run, scale),
        }
        draw_towns(&run, scale, view.names);
        draw_panel(&run, &view, &scores, map_size);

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

fn handle_keys(
    run: &mut TransitRun,
    view: &mut View,
    take_screenshot: &mut bool,
    rng: &mut StdRng,
) {
    if is_key_pressed(KeyCode::Space) {
        view.paused = !view.paused;
    }
    if is_key_pressed(KeyCode::R) {
        // A new run of the same map, with the flow as it was set
        let adaptation = run.adaptation;
        *run = TransitRun::new(run.scenario.clone(), rng);
        run.adaptation = adaptation;
    }
    if is_key_pressed(KeyCode::Enter) {
        run.begin_refining();
    }

    let flow = run.adaptation.flow;
    if is_key_pressed(KeyCode::Up) {
        run.adaptation.flow = (flow * FLOW_STEP).min(FLOW_RANGE.1);
    }
    if is_key_pressed(KeyCode::Down) {
        run.adaptation.flow = (flow / FLOW_STEP).max(FLOW_RANGE.0);
    }
    // A different flow thins what was explored into a different network
    if run.adaptation.flow != flow && run.network.is_some() {
        run.begin_refining();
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

    if is_key_pressed(KeyCode::H) {
        view.mycelium = !view.mycelium;
    }
    if is_key_pressed(KeyCode::Key1) {
        view.rail = !view.rail;
    }
    if is_key_pressed(KeyCode::Key2) {
        view.tree = !view.tree;
    }
    if is_key_pressed(KeyCode::L) {
        view.names = !view.names;
    }
    if is_key_pressed(KeyCode::P) {
        *take_screenshot = true;
    }
}

/// Advance the run for one frame: a few simulation steps while exploring, as
/// many rounds of thinning as fit in the frame while refining.
fn advance(run: &mut TransitRun, rng: &mut StdRng, speed: f32, explore_carry: &mut f32) {
    match run.phase() {
        Phase::Exploring => {
            *explore_carry += EXPLORE_STEPS_PER_FRAME * speed;
            let steps = explore_carry.floor();
            *explore_carry -= steps;
            for _ in 0..steps as usize {
                if run.phase() != Phase::Exploring {
                    break;
                }
                run.step(rng);
            }
        }
        Phase::Refining => {
            let started = Instant::now();
            let rounds = (THINNING_ROUNDS_PER_FRAME * speed).ceil() as usize;
            for _ in 0..rounds {
                run.step(rng);
                if run.phase() == Phase::Settled || started.elapsed() > THINNING_BUDGET {
                    break;
                }
            }
        }
        Phase::Settled => {}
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

fn draw_tips(run: &TransitRun, scale: f32) {
    for h in run.sim.state.hyphae.iter().filter(|h| h.alive) {
        draw_rectangle(h.x * scale - 1.0, h.y * scale - 1.0, 2.0, 2.0, TIP);
    }
}

/// The tubes, as thick as they have grown next to the thickest.
fn draw_tubes(network: &TransitNetwork, scale: f32) {
    let strongest = network.strongest().max(f32::MIN_POSITIVE);
    for tube in &network.tubes {
        let share = (tube.conductance / strongest).sqrt();
        let (ax, ay) = network.nodes[tube.a as usize];
        let (bx, by) = network.nodes[tube.b as usize];
        draw_line(
            ax * scale,
            ay * scale,
            bx * scale,
            by * scale,
            1.2 + 3.3 * share,
            Color::new(TUBE.r, TUBE.g, TUBE.b, 0.45 + 0.55 * share),
        );
    }
}

/// A reference network: straight lines between the towns.
fn draw_links(network: &TransitNetwork, scale: f32, thickness: f32, color: Color) {
    for tube in &network.tubes {
        let (ax, ay) = network.nodes[tube.a as usize];
        let (bx, by) = network.nodes[tube.b as usize];
        draw_line(
            ax * scale,
            ay * scale,
            bx * scale,
            by * scale,
            thickness,
            color,
        );
    }
}

fn draw_towns(run: &TransitRun, scale: f32, names: bool) {
    for (i, town) in run.scenario.towns.iter().enumerate() {
        let (x, y) = (town.x * scale, town.y * scale);
        // Hollow until the mycelium has found the town; hollow again if it was left out of the network
        let reached = match &run.network {
            Some(network) => network.terminals[i].is_some(),
            None => run.found[i],
        };
        draw_circle(x, y, 5.0, BLACK);
        if reached {
            draw_circle(x, y, 3.5, WHITE);
        } else {
            draw_circle_lines(x, y, 3.5, 1.5, DIM);
        }
        if names {
            draw_text(&town.name, x + 8.0, y + 5.0, 16.0, BLACK);
            draw_text(&town.name, x + 7.0, y + 4.0, 16.0, WHITE);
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
}

fn draw_panel(run: &TransitRun, view: &View, scores: &Scores, left: f32) {
    let mut panel = Lines {
        x: left + 16.0,
        y: 32.0,
    };
    panel.line(&run.scenario.title, 24.0, WHITE);
    panel.gap(6.0);

    let towns = run.scenario.towns.len();
    match &run.network {
        None => {
            let (tips, ..) = run.sim.stats();
            let step = run.sim.state.frame_index;
            panel.line("Exploring", 22.0, TRAIL);
            panel.line(&format!("step {}, {} tips", step, tips), 18.0, WHITE);
            let found = run.towns_found();
            panel.line(&format!("towns found: {} of {}", found, towns), 18.0, WHITE);
        }
        Some(network) => {
            let settled = run.phase() == Phase::Settled;
            panel.line(if settled { "Settled" } else { "Thinning" }, 22.0, TUBE);
            let (round, tubes) = (network.iterations, network.tubes.len());
            panel.line(&format!("round {}, {} tubes", round, tubes), 18.0, WHITE);
            let joined = network.towns_connected();
            panel.line(
                &format!("towns joined: {} of {}", joined, towns),
                18.0,
                WHITE,
            );
        }
    }
    let state = if view.paused { "paused" } else { "running" };
    let flow = run.adaptation.flow;
    panel.line(
        &format!("flow {:.2}   speed {:.2}x   {}", flow, view.speed, state),
        18.0,
        DIM,
    );
    panel.gap(14.0);

    // The comparison of Tero et al.: cost and trip length against the shortest tree
    const COLUMNS: [f32; 5] = [122.0, 176.0, 228.0, 272.0, 320.0];
    let km = run.scenario.km_per_cell;
    let x = panel.x;
    for (heading, column) in ["km", "cost", "trip", "x", "safe"].iter().zip(COLUMNS) {
        draw_text(heading, x + column, panel.y, 16.0, DIM);
    }
    panel.gap(22.0);
    // A map need not come with railways to compare with
    let railways = !run.scenario.rail.is_empty();
    let rows = [
        ("Mycelium", TUBE, scores.grown),
        ("Railways", RAIL, Some(scores.rail)),
        ("Shortest tree", TREE, Some(scores.tree)),
    ];
    for (label, color, measures) in rows {
        if label == "Railways" && !railways {
            continue;
        }
        draw_text(label, x, panel.y, 18.0, color);
        if let Some(m) = measures {
            let cells = [
                format!("{:.0}", m.length * km),
                format!("{:.2}", m.length / scores.tree.length),
                format!("{:.0}", m.mean_distance * km),
                format!("{:.2}", m.mean_distance / scores.tree.mean_distance),
                format!("{:.2}", m.fault_tolerance),
            ];
            for (cell, column) in cells.iter().zip(COLUMNS) {
                draw_text(cell, x + column, panel.y, 18.0, WHITE);
            }
        } else {
            draw_text("-", x + COLUMNS[0], panel.y, 18.0, DIM);
        }
        panel.gap(22.0);
    }
    panel.gap(8.0);

    for note in [
        "km    total length of the network",
        "cost  the same, in shortest trees",
        "trip  mean km between two towns",
        "x     the same, against the tree",
        "safe  chance that one broken link",
        "      leaves every town connected",
    ] {
        panel.line(note, 16.0, DIM);
    }
    panel.gap(16.0);

    for key in [
        "Space         pause",
        "Enter         thin now / thin again",
        "Up / Down     more / less flow",
        "Shift+arrows  faster / slower",
        "1             railways",
        "2             shortest tree",
        "H             mycelium trails",
        "L             town names",
        "R             new run",
        "P             screenshot",
    ] {
        if railways || !key.ends_with("railways") {
            panel.line(key, 16.0, WHITE);
        }
    }
    panel.gap(16.0);

    let sketch = if railways {
        "Map and railways are rough sketches."
    } else {
        "The map is a rough sketch."
    };
    for note in [
        "After Tero et al., Science 2010,",
        "where a slime mould did this.",
        sketch,
    ] {
        panel.line(note, 16.0, DIM);
    }
}
