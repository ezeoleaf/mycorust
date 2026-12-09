use ::rand as external_rand;
use clap::Parser;
use external_rand::rngs::StdRng;
use external_rand::SeedableRng;
use mycorust_mycelium::config::SimulationConfig;
use mycorust_mycelium::simulation::Simulation;

mod api;

#[cfg(feature = "ui")]
mod camera;
#[cfg(feature = "ui")]
mod controls;
#[cfg(feature = "ui")]
mod cordyceps_ui;
#[cfg(feature = "ui")]
mod lichen_ui;
#[cfg(feature = "ui")]
mod map_image;
#[cfg(feature = "ui")]
mod trails;
#[cfg(feature = "ui")]
mod transit_ui;
#[cfg(feature = "ui")]
mod visualization;

#[cfg(feature = "ui")]
use macroquad::prelude::*;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Run in headless mode (HTTP API server)
    #[arg(long)]
    headless: bool,

    /// Address the headless API server listens on. Use 0.0.0.0 to expose it to the network.
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Port for headless API server
    #[arg(long, default_value_t = 8080)]
    port: u16,

    /// Extra browser origin allowed to call the headless API (repeatable). Pages served from localhost are always allowed.
    #[arg(long = "allow-origin", value_name = "ORIGIN")]
    allow_origins: Vec<String>,

    /// Configuration file path (YAML or JSON). If not specified, searches for config.yaml, config.yml, or config.json in current directory.
    #[arg(short, long)]
    config: Option<String>,

    /// Seed for the random number generator. The same seed and configuration replay the same run.
    #[arg(long)]
    seed: Option<u64>,

    /// Continue from a snapshot (saved with F5 or GET /snapshot). The snapshot's own configuration is used.
    #[arg(long, value_name = "FILE", conflicts_with = "config")]
    load: Option<String>,

    /// Simulation steps to run before starting. With --lichen and --cordyceps a step is a day
    #[arg(long, value_name = "STEPS", default_value_t = 0)]
    warmup: usize,

    /// Grow a transport network between the towns of a map instead of the usual simulation. MAP is a built-in map (tokyo), a map file (see maps/README.md) or a picture of a map
    #[cfg(feature = "ui")]
    #[arg(long, value_name = "MAP", group = "map", conflicts_with_all = ["headless", "config", "load"])]
    scenario: Option<String>,

    /// Grow lichens instead of a mycelium: on a boulder made for it, or with MAP on the land of a map (as for --scenario), where every town dirties the air
    #[cfg(feature = "ui")]
    #[arg(
        long,
        value_name = "MAP",
        num_args = 0..=1,
        default_missing_value = "",
        group = "map",
        conflicts_with_all = ["headless", "config", "load"]
    )]
    lichen: Option<String>,

    /// Watch an ant colony with cordyceps in it instead of a mycelium
    #[cfg(feature = "ui")]
    #[arg(long, conflicts_with_all = ["headless", "config", "load", "scenario", "lichen"])]
    cordyceps: bool,

    /// Cells along the longer side of a map read from a picture
    #[cfg(feature = "ui")]
    #[arg(long, value_name = "CELLS", default_value_t = 200, requires = "map")]
    map_size: usize,

    /// Write the map of --scenario to a map file, then exit. A picture becomes a file to name the towns in
    #[cfg(feature = "ui")]
    #[arg(long, value_name = "FILE", requires = "scenario")]
    save_map: Option<String>,

    /// Save a screenshot after this many frames, then exit
    #[cfg(feature = "ui")]
    #[arg(long, value_name = "FRAMES")]
    screenshot_after: Option<u64>,
}

fn main() {
    let args = Args::parse();
    if let Err(e) = run(args) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run(args: Args) -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = match args.seed {
        Some(seed) => StdRng::seed_from_u64(seed),
        None => StdRng::from_entropy(),
    };

    #[cfg(feature = "ui")]
    if let Some(map) = args.scenario.as_deref() {
        use mycorust_mycelium::transit::{Phase, TransitRun};

        let scenario = map_image::open_map(map, args.map_size)?;
        if let Some(path) = args.save_map.as_deref() {
            std::fs::write(path, scenario.to_yaml())
                .map_err(|e| format!("Failed to write the map to {}: {}", path, e))?;
            println!(
                "Map saved: {} ({} towns, {} cells a side)",
                path,
                scenario.towns.len(),
                scenario.grid_size
            );
            return Ok(());
        }
        let mut transit = TransitRun::new(scenario, &mut rng);
        for _ in 0..args.warmup {
            if transit.phase() == Phase::Settled {
                break;
            }
            transit.step(&mut rng);
        }
        let conf = transit_ui::window_conf(&transit.scenario);
        let window = transit_ui::transit_main(transit, rng, args.screenshot_after);
        macroquad::Window::from_config(conf, window);
        return Ok(());
    }

    #[cfg(feature = "ui")]
    if let Some(map) = args.lichen.as_deref() {
        let mut garden = if map.is_empty() {
            lichen_ui::Garden::boulder(&mut rng)
        } else {
            lichen_ui::Garden::on_map(map_image::open_map(map, args.map_size)?)
        };
        for _ in 0..args.warmup {
            garden.community.step(&mut rng);
        }
        let conf = lichen_ui::window_conf(&garden);
        let window = lichen_ui::lichen_main(garden, rng, args.screenshot_after);
        macroquad::Window::from_config(conf, window);
        return Ok(());
    }

    #[cfg(feature = "ui")]
    if args.cordyceps {
        let mut forest = cordyceps_ui::forest(&mut rng);
        forest.live_days(args.warmup as u32, &mut rng);
        let window = cordyceps_ui::cordyceps_main(forest, rng, args.screenshot_after);
        macroquad::Window::from_config(cordyceps_ui::window_conf(), window);
        return Ok(());
    }

    let mut sim = if let Some(path) = args.load.as_deref() {
        Simulation::load_snapshot(path)
            .map_err(|e| format!("Failed to load snapshot from {}: {}", path, e))?
    } else {
        let config = load_config(args.config.as_deref())?;
        Simulation::with_config(&mut rng, config)
    };
    sim.step_n(&mut rng, args.warmup);

    #[cfg(feature = "ui")]
    if !args.headless {
        // Run UI mode
        let conf = window_conf(&sim.config);
        macroquad::Window::from_config(conf, ui_main(sim, rng, args.screenshot_after));
        return Ok(());
    }

    // Headless mode - runs HTTP API server
    let options = api::ServerOptions {
        host: args.host,
        port: args.port,
        allowed_origins: args.allow_origins,
    };
    let api_state = api::ApiState::new(sim, rng);
    tokio::runtime::Runtime::new()?.block_on(api::run_server(api_state, options))
}

/// Load configuration from file or use default
fn load_config(config_path: Option<&str>) -> Result<SimulationConfig, Box<dyn std::error::Error>> {
    if let Some(path) = config_path {
        // User specified a config file
        SimulationConfig::from_file(path)
            .map_err(|e| format!("Failed to load config from {}: {}", path, e).into())
    } else {
        // Try default paths
        Ok(SimulationConfig::from_default_paths())
    }
}

#[cfg(feature = "ui")]
pub fn unix_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(feature = "ui")]
async fn ui_main(mut sim: Simulation, mut rng: StdRng, screenshot_after: Option<u64>) {
    use controls::handle_controls;
    use trails::{TrailLayers, MAX_LAYER_ZOOM};
    use visualization::{
        draw_connections, draw_fruit_bodies, draw_heatmap_age, draw_heatmap_flow,
        draw_heatmap_growth, draw_heatmap_moisture, draw_help_popup, draw_hyphae_enhanced,
        draw_memory_overlay, draw_minimap, draw_nutrients, draw_obstacles, draw_segments,
        draw_stats_and_help, draw_zones, update_nutrient_layer, GridLayers,
    };

    let mut camera = camera::Camera::new(sim.config.camera_enabled, &sim.config);
    let mut layers = GridLayers::new(sim.config.grid_size);
    let mut trails = TrailLayers::new(&sim);
    let mut take_screenshot = false;
    let mut frames_drawn = 0u64;

    loop {
        // Update camera (pan/zoom)
        if sim.config.camera_enabled {
            camera.update(&sim.config);
        }

        // Handle player controls
        handle_controls(&mut sim, &mut camera, &mut take_screenshot, &mut rng);

        // Blue background every frame so it stays visible
        clear_background(Color::new(0.05, 0.10, 0.35, 1.0));

        // Draw the trail segments laid down since the last frame into their layers
        trails.sync(&sim);

        // Set camera transform for world rendering
        if camera.enabled {
            set_camera(&camera.get_camera());
        } else {
            set_default_camera();
        }

        // Draw heatmap layers (order matters - draw base layers first)
        if sim.heatmap_nutrients || sim.minimap_visible {
            update_nutrient_layer(&mut layers.nutrients, &sim.state.nutrients);
        }
        if sim.heatmap_nutrients {
            draw_nutrients(&layers.nutrients, &sim.config);
        }
        if sim.heatmap_moisture && sim.config.soil_moisture_enabled {
            draw_heatmap_moisture(&mut layers.moisture, &sim.state.soil_moisture, &sim.config);
        }
        if sim.heatmap_age {
            draw_heatmap_age(&mut layers.age, &sim.state.hyphae, &sim.config);
        }
        if sim.heatmap_flow {
            draw_heatmap_flow(
                &mut layers.flow,
                &sim.state.hyphae,
                &sim.hypha_flow_cache,
                &sim.config,
            );
        }
        if sim.heatmap_growth {
            draw_heatmap_growth(
                &mut layers.growth,
                &sim.state.nutrients,
                &sim.state.soil_moisture,
                &sim.state.light_exposure,
                &sim.config,
            );
        }

        // Draw obstacles
        draw_obstacles(&mut layers.obstacles, &sim.state.obstacles, &sim.config);

        // Draw zones (contaminants/competitors)
        if sim.config.zones_enabled {
            draw_zones(&mut layers.zones, &sim.state.zones, &sim.config);
        }

        // Draw the trails (with fading)
        // Enhanced: Age-based coloring (young=white, old=dark)
        if camera.enabled && camera.zoom > MAX_LAYER_ZOOM {
            draw_segments(&sim, camera.view_rect());
        } else {
            trails.draw(&sim);
        }

        // Draw anastomosis connections
        draw_connections(
            &sim.state.connections,
            &sim.state.hyphae,
            sim.connections_visible,
            &sim.config,
        );

        // Network Intelligence: Draw memory overlay
        draw_memory_overlay(
            &mut layers.memory,
            &sim.state.nutrient_memory,
            sim.memory_visible,
            &sim.config,
        );

        // Enhanced Visualization: Draw hyphae with flow/stress coloring
        // Note: This is optional and can impact performance - toggle with 'V'
        if sim.enhanced_visualization {
            draw_hyphae_enhanced(
                &sim.state.hyphae,
                sim.show_flow,
                sim.show_stress,
                &sim.hypha_flow_cache,
                &sim.config,
            );
        }

        // Draw fruiting bodies with energy transfer visualization
        draw_fruit_bodies(&sim.state.fruit_bodies, &sim.state.hyphae, &sim.config);

        // Reset camera for UI elements (minimap, stats) - these should not be affected by pan/zoom
        set_default_camera();

        // Minimap overlay
        draw_minimap(
            &layers.nutrients,
            &sim.state.hyphae,
            sim.minimap_visible,
            &sim.config,
        );

        // Update simulation only if not paused
        // Handle speed multiplier with accumulator for fractional speeds
        if !sim.paused {
            sim.speed_accumulator += sim.speed_multiplier;
            let steps = sim.speed_accumulator.floor() as usize;
            sim.speed_accumulator -= steps as f32;

            for _ in 0..steps {
                sim.step(&mut rng);
            }
        }

        // Draw statistics overlay (always visible)
        draw_stats_and_help(&sim);

        // Draw help popup if visible
        if sim.help_popup_visible {
            draw_help_popup(sim.config.camera_enabled);
        } else {
            // Show hint to press F1 for help when popup is not visible
            let hint_text = "Press F1 for controls";
            let hint_font_size = 16.0;
            let hint_width = measure_text(hint_text, None, hint_font_size as u16, 1.0).width;
            draw_text(
                hint_text,
                screen_width() - hint_width - 10.0,
                screen_height() - 25.0,
                hint_font_size,
                Color::new(0.7, 0.7, 0.7, 0.6),
            );
        }

        frames_drawn += 1;
        let last_frame = screenshot_after.is_some_and(|frames| frames_drawn >= frames);

        // Take screenshot if requested
        if take_screenshot || last_frame {
            take_screenshot = false;
            let filename = format!("mycorust_screenshot_{}.png", unix_timestamp());

            // Capture screenshot using macroquad's screen texture
            match capture_screenshot(&filename) {
                Ok(_) => {
                    println!("Screenshot saved: {}", filename);
                }
                Err(e) => {
                    eprintln!("Failed to save screenshot {}: {}", filename, e);
                }
            }
        }
        if last_frame {
            return;
        }

        next_frame().await;
    }
}

#[cfg(feature = "ui")]
fn window_conf(config: &SimulationConfig) -> Conf {
    // The window shows the whole grid
    let width = (config.grid_size as f32 * config.cell_size) as i32;
    let height = (config.grid_size as f32 * config.cell_size) as i32;

    Conf {
        window_title: "Mycelium Growth Simulation".to_owned(),
        window_width: width,
        window_height: height,
        ..Default::default()
    }
}

#[cfg(feature = "ui")]
/// Capture a screenshot of the current screen
fn capture_screenshot(filename: &str) -> Result<(), Box<dyn std::error::Error>> {
    // Get the screen data from macroquad
    // This returns an Image struct with pixel data in RGBA format
    let screen_image = get_screen_data();

    let width = screen_image.width as u32;
    let height = screen_image.height as u32;
    let bytes = &screen_image.bytes;

    // Convert macroquad Image to image crate format
    // macroquad's Image has bytes in RGBA format, stored row by row
    let mut img = image::RgbaImage::new(width, height);

    // Copy pixels from macroquad Image to image crate format
    // Note: OpenGL typically has origin at bottom-left, but images have origin at top-left
    // So we need to flip vertically
    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize * 4;
            if idx + 3 < bytes.len() {
                let r = bytes[idx];
                let g = bytes[idx + 1];
                let b = bytes[idx + 2];
                let a = bytes[idx + 3];

                // Flip vertically: OpenGL has origin at bottom-left, images at top-left
                let img_y = height - 1 - y;
                img.put_pixel(x, img_y, image::Rgba([r, g, b, a]));
            }
        }
    }

    // Save the image as PNG
    img.save(filename)?;

    Ok(())
}
