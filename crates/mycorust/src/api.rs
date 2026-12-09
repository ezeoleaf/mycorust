// API module for headless mode - HTTP endpoints to interact with the simulation

use axum::{
    extract::{Query, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tower_http::cors::{AllowOrigin, CorsLayer};

use ::rand::rngs::StdRng;
use mycorust_mycelium::config::SimulationConfig;
use mycorust_mycelium::simulation::Simulation;

/// Most steps a single `POST /step` may run.
const MAX_STEPS_PER_REQUEST: usize = 10_000;

/// The parts of the state that are only sent when asked for with `?include=`.
const INCLUDE_NAMES: &str = "segments, nutrients, memory, obstacles, all";

// Serializable versions of simulation data for API responses
#[derive(Serialize, Clone)]
pub struct HyphaData {
    pub x: f32,
    pub y: f32,
    pub prev_x: f32,
    pub prev_y: f32,
    pub angle: f32,
    pub alive: bool,
    pub energy: f32,
    pub parent: Option<usize>,
    pub age: f32,
    pub strength: f32,
    pub senescence_factor: f32,
    pub carbon: f32,
    pub nitrogen: f32,
    pub species: u8,
}

#[derive(Serialize, Clone)]
pub struct SporeData {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub alive: bool,
    pub age: f32,
    pub species: u8,
}

#[derive(Serialize, Clone)]
pub struct ConnectionData {
    pub hypha1: usize,
    pub hypha2: usize,
    pub strength: f32,
    pub signal: f32,
}

#[derive(Serialize, Clone)]
pub struct SegmentData {
    pub from_x: f32,
    pub from_y: f32,
    pub to_x: f32,
    pub to_y: f32,
    pub age: f32,
    pub species: u8,
}

#[derive(Serialize, Clone)]
pub struct FruitBodyData {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub energy: f32,
    pub lifespan: f32,
    pub released_spores: bool,
    pub species: u8,
}

#[derive(Serialize, Clone)]
pub struct WeatherData {
    pub temperature: f32,
    pub humidity: f32,
    pub rain: f32,
    pub temperature_celsius: f32,
    pub growth_multiplier: f32,
}

#[derive(Serialize, Clone)]
pub struct StatsData {
    pub hyphae_count: usize,
    pub spores_count: usize,
    pub connections_count: usize,
    pub fruit_count: usize,
    pub avg_energy: f32,
    pub total_energy: f32,
    pub frame_index: u64,
    /// Living hyphae per species, indexed by species id
    pub species_counts: Vec<usize>,
}

#[derive(Serialize, Clone)]
pub struct SimulationStateResponse {
    pub hyphae: Vec<HyphaData>,
    pub spores: Vec<SporeData>,
    pub connections: Vec<ConnectionData>,
    pub fruit_bodies: Vec<FruitBodyData>,
    pub weather: WeatherData,
    pub stats: StatsData,
    // The large parts, only present when asked for with `?include=`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub segments: Option<Vec<SegmentData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nutrients: Option<NutrientGridData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nutrient_memory: Option<Vec<Vec<f32>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obstacles: Option<Vec<Vec<bool>>>,
}

#[derive(Serialize, Clone)]
pub struct NutrientGridData {
    pub sugar: Vec<Vec<f32>>,
    pub nitrogen: Vec<Vec<f32>>,
}

#[derive(Deserialize)]
pub struct StateQuery {
    pub include: Option<String>,
}

#[derive(Deserialize)]
pub struct StepQuery {
    pub steps: Option<usize>,
    pub include: Option<String>,
}

/// Which large parts of the state a response should carry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Include {
    segments: bool,
    nutrients: bool,
    memory: bool,
    obstacles: bool,
}

impl Include {
    /// Parse a comma-separated `include` parameter.
    fn parse(list: Option<&str>) -> Result<Self, ApiError> {
        let mut include = Self::default();
        let names = list.unwrap_or_default().split(',').map(str::trim);
        for name in names.filter(|name| !name.is_empty()) {
            match name {
                "segments" => include.segments = true,
                "nutrients" => include.nutrients = true,
                "memory" => include.memory = true,
                "obstacles" => include.obstacles = true,
                "all" => {
                    include = Self {
                        segments: true,
                        nutrients: true,
                        memory: true,
                        obstacles: true,
                    }
                }
                other => {
                    return Err((
                        StatusCode::BAD_REQUEST,
                        format!("unknown include '{}' (expected: {})", other, INCLUDE_NAMES),
                    ))
                }
            }
        }
        Ok(include)
    }
}

type ApiError = (StatusCode, String);

/// The simulation and the generator that drives it.
pub struct World {
    sim: Simulation,
    rng: StdRng,
}

// Shared state for the API server
#[derive(Clone)]
pub struct ApiState {
    world: Arc<Mutex<World>>,
}

impl ApiState {
    pub fn new(sim: Simulation, rng: StdRng) -> Self {
        Self {
            world: Arc::new(Mutex::new(World { sim, rng })),
        }
    }
}

pub struct ServerOptions {
    pub host: String,
    pub port: u16,
    /// Browser origins allowed to call the API, besides pages served from this machine
    pub allowed_origins: Vec<String>,
}

/// Run `f` on the simulation, off the async runtime: stepping can take a while.
async fn with_world<T, F>(api_state: &ApiState, f: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce(&mut World) -> T + Send + 'static,
{
    let world = Arc::clone(&api_state.world);
    let task =
        tokio::task::spawn_blocking(move || world.lock().map(|mut world| f(&mut world)).ok());
    match task.await {
        Ok(Some(result)) => Ok(result),
        _ => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            "the simulation is unavailable".to_owned(),
        )),
    }
}

fn stats_data(sim: &Simulation) -> StatsData {
    let (hyphae_count, spores_count, connections_count, fruit_count, avg_energy, total_energy) =
        sim.stats();
    StatsData {
        hyphae_count,
        spores_count,
        connections_count,
        fruit_count,
        avg_energy,
        total_energy,
        frame_index: sim.state.frame_index,
        species_counts: sim.species_counts(),
    }
}

// Helper function to convert simulation state to API response
fn simulation_to_response(sim: &Simulation, include: Include) -> SimulationStateResponse {
    SimulationStateResponse {
        hyphae: sim
            .state
            .hyphae
            .iter()
            .map(|h| HyphaData {
                x: h.x,
                y: h.y,
                prev_x: h.prev_x,
                prev_y: h.prev_y,
                angle: h.angle,
                alive: h.alive,
                energy: h.energy,
                parent: h.parent,
                age: h.age,
                strength: h.strength,
                senescence_factor: h.senescence_factor,
                carbon: h.carbon,
                nitrogen: h.nitrogen,
                species: h.species,
            })
            .collect(),
        spores: sim
            .state
            .spores
            .iter()
            .map(|s| SporeData {
                x: s.x,
                y: s.y,
                vx: s.vx,
                vy: s.vy,
                alive: s.alive,
                age: s.age,
                species: s.species,
            })
            .collect(),
        connections: sim
            .state
            .connections
            .iter()
            .map(|c| ConnectionData {
                hypha1: c.hypha1,
                hypha2: c.hypha2,
                strength: c.strength,
                signal: c.signal,
            })
            .collect(),
        fruit_bodies: sim
            .state
            .fruit_bodies
            .iter()
            .map(|f| FruitBodyData {
                x: f.x,
                y: f.y,
                age: f.age,
                energy: f.energy,
                lifespan: f.lifespan,
                released_spores: f.released_spores,
                species: f.species,
            })
            .collect(),
        weather: WeatherData {
            temperature: sim.state.weather.temperature,
            humidity: sim.state.weather.humidity,
            rain: sim.state.weather.rain,
            temperature_celsius: sim.state.weather.temperature_celsius_approx(),
            growth_multiplier: sim.state.weather.growth_multiplier(),
        },
        stats: stats_data(sim),
        segments: include.segments.then(|| {
            sim.state
                .segments
                .iter()
                .map(|s| SegmentData {
                    from_x: s.from.x,
                    from_y: s.from.y,
                    to_x: s.to.x,
                    to_y: s.to.y,
                    age: sim.segment_age(s),
                    species: s.species,
                })
                .collect()
        }),
        nutrients: include.nutrients.then(|| NutrientGridData {
            sugar: sim.state.nutrients.sugar.to_nested(),
            nitrogen: sim.state.nutrients.nitrogen.to_nested(),
        }),
        nutrient_memory: include
            .memory
            .then(|| sim.state.nutrient_memory.to_nested()),
        obstacles: include.obstacles.then(|| sim.state.obstacles.to_nested()),
    }
}

/// Send an already serialized JSON document.
fn json_body(body: String) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

// GET /state - Get current simulation state
async fn get_state(
    Query(params): Query<StateQuery>,
    State(api_state): State<ApiState>,
) -> Result<Json<SimulationStateResponse>, ApiError> {
    let include = Include::parse(params.include.as_deref())?;
    let response = with_world(&api_state, move |world| {
        simulation_to_response(&world.sim, include)
    })
    .await?;
    Ok(Json(response))
}

// GET /stats - Get simulation statistics
async fn get_stats(State(api_state): State<ApiState>) -> Result<Json<StatsData>, ApiError> {
    let stats = with_world(&api_state, |world| stats_data(&world.sim)).await?;
    Ok(Json(stats))
}

// POST /step - Step the simulation forward
async fn step_simulation(
    Query(params): Query<StepQuery>,
    State(api_state): State<ApiState>,
) -> Result<Json<SimulationStateResponse>, ApiError> {
    let include = Include::parse(params.include.as_deref())?;
    let steps = params.steps.unwrap_or(1);
    if steps > MAX_STEPS_PER_REQUEST {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("steps must be at most {}", MAX_STEPS_PER_REQUEST),
        ));
    }

    let response = with_world(&api_state, move |world| {
        world.sim.step_n(&mut world.rng, steps);
        simulation_to_response(&world.sim, include)
    })
    .await?;
    Ok(Json(response))
}

// POST /reset - Reset the simulation
async fn reset_simulation(
    Query(params): Query<StateQuery>,
    State(api_state): State<ApiState>,
) -> Result<Json<SimulationStateResponse>, ApiError> {
    let include = Include::parse(params.include.as_deref())?;
    let response = with_world(&api_state, move |world| {
        world.sim.reset(&mut world.rng);
        simulation_to_response(&world.sim, include)
    })
    .await?;
    Ok(Json(response))
}

// POST /pause - Toggle pause
async fn pause_simulation(
    State(api_state): State<ApiState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let paused = with_world(&api_state, |world| {
        world.sim.toggle_pause();
        world.sim.paused
    })
    .await?;
    Ok(Json(serde_json::json!({ "paused": paused })))
}

// GET /config - Get simulation configuration
async fn get_config(State(api_state): State<ApiState>) -> Result<Json<SimulationConfig>, ApiError> {
    let config = with_world(&api_state, |world| world.sim.config.clone()).await?;
    Ok(Json(config))
}

// GET /graph - Get the recorded mycelium graph (empty unless `record_graph` is on)
async fn get_graph(State(api_state): State<ApiState>) -> Result<Response, ApiError> {
    let graph = with_world(&api_state, |world| {
        serde_json::to_string(&world.sim.state.graph)
    })
    .await?;
    graph
        .map(json_body)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

// GET /snapshot - Get a snapshot the simulation can later continue from (--load)
async fn get_snapshot(State(api_state): State<ApiState>) -> Result<Response, ApiError> {
    let snapshot = with_world(&api_state, |world| world.sim.to_json()).await?;
    snapshot
        .map(json_body)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

/// Pages served from this machine may call the API; other sites have to be allowed explicitly.
fn is_local_origin(origin: &str) -> bool {
    let Some((_, authority)) = origin.split_once("://") else {
        return false;
    };
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => authority,
    };
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

fn origin_allowed(origin: &HeaderValue, allowed_origins: &[String]) -> bool {
    origin.to_str().is_ok_and(|origin| {
        is_local_origin(origin) || allowed_origins.iter().any(|allowed| allowed == origin)
    })
}

// A browser sends simple cross-site requests whatever CORS says, and only hides the
// answer. Turn them away here, so that no web page can step or reset a local simulation.
async fn reject_foreign_origins(
    State(allowed_origins): State<Arc<[String]>>,
    request: Request,
    next: Next,
) -> Response {
    let foreign = request
        .headers()
        .get(header::ORIGIN)
        .is_some_and(|origin| !origin_allowed(origin, &allowed_origins));
    if foreign {
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    next.run(request).await
}

// Create the API router
pub fn create_router(api_state: ApiState, allowed_origins: Vec<String>) -> Router {
    let allowed_origins: Arc<[String]> = allowed_origins.into();
    let cors_origins = Arc::clone(&allowed_origins);
    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_origin(AllowOrigin::predicate(move |origin, _| {
            origin_allowed(origin, &cors_origins)
        }));

    Router::new()
        .route("/state", get(get_state))
        .route("/stats", get(get_stats))
        .route("/step", post(step_simulation))
        .route("/reset", post(reset_simulation))
        .route("/pause", post(pause_simulation))
        .route("/config", get(get_config))
        .route("/graph", get(get_graph))
        .route("/snapshot", get(get_snapshot))
        .layer(middleware::from_fn_with_state(
            allowed_origins,
            reject_foreign_origins,
        ))
        .layer(cors)
        .with_state(api_state)
}

// Run the API server with automatic simulation stepping
pub async fn run_server(
    api_state: ApiState,
    options: ServerOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    let app = create_router(api_state.clone(), options.allowed_origins);
    let listener = tokio::net::TcpListener::bind((options.host.as_str(), options.port)).await?;

    println!(
        "MycoRust headless API server running on http://{}",
        listener.local_addr()?
    );
    println!("Endpoints:");
    println!("  GET  /state  - Get simulation state");
    println!("       ?include=segments,nutrients,memory,obstacles (or all) adds the large parts");
    println!("  GET  /stats  - Get simulation statistics");
    println!(
        "  POST /step?steps=N - Step simulation N times (default: 1, max: {})",
        MAX_STEPS_PER_REQUEST
    );
    println!("  POST /reset - Reset simulation");
    println!("  POST /pause - Toggle pause");
    println!("  GET  /config - Get simulation configuration");
    println!("  GET  /graph - Get the mycelium graph (needs record_graph)");
    println!("  GET  /snapshot - Get a snapshot to continue from with --load");
    println!();
    println!("Simulation is running automatically at ~60 FPS (respects pause state)");

    // Step the simulation continuously on its own thread
    std::thread::spawn(move || simulation_loop(api_state));

    // Run the server
    axum::serve(listener, app).await?;

    Ok(())
}

// Background thread that continuously steps the simulation
fn simulation_loop(api_state: ApiState) {
    // Target FPS for headless mode (similar to UI mode)
    const TARGET_FPS: f32 = 60.0;
    let frame_duration = std::time::Duration::from_secs_f32(1.0 / TARGET_FPS);

    loop {
        let start = std::time::Instant::now();

        // Step simulation if not paused
        {
            let mut world = match api_state.world.lock() {
                Ok(world) => world,
                Err(_) => break,
            };
            let World { sim, rng } = &mut *world;

            if !sim.paused {
                // Handle speed multiplier with accumulator (same as UI mode)
                sim.speed_accumulator += sim.speed_multiplier;
                let steps = sim.speed_accumulator.floor() as usize;
                sim.speed_accumulator -= steps as f32;

                sim.step_n(rng, steps);
            }
        }

        // Sleep to maintain target FPS
        if let Some(remaining) = frame_duration.checked_sub(start.elapsed()) {
            std::thread::sleep(remaining);
        }
    }
    eprintln!("Simulation loop ended unexpectedly");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_include_defaults_to_nothing() {
        assert_eq!(Include::parse(None).unwrap(), Include::default());
        assert_eq!(Include::parse(Some("")).unwrap(), Include::default());
    }

    #[test]
    fn test_include_parses_a_list() {
        let include = Include::parse(Some("segments, memory")).unwrap();
        assert!(include.segments && include.memory);
        assert!(!include.nutrients && !include.obstacles);

        let all = Include::parse(Some("all")).unwrap();
        assert!(all.segments && all.nutrients && all.memory && all.obstacles);
    }

    #[test]
    fn test_include_rejects_unknown_names() {
        let (status, _) = Include::parse(Some("segments,everything")).unwrap_err();
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn test_only_local_origins_are_allowed_by_default() {
        for origin in [
            "http://localhost",
            "http://localhost:3000",
            "https://127.0.0.1:8443",
            "http://[::1]:8080",
        ] {
            assert!(is_local_origin(origin), "{origin}");
        }
        for origin in [
            "https://example.com",
            "http://localhost.example.com",
            "http://example.com:8080",
            "null",
        ] {
            assert!(!is_local_origin(origin), "{origin}");
        }
    }

    #[test]
    fn test_extra_origins_can_be_allowed() {
        let allowed = ["https://example.com".to_owned()];
        let origin = HeaderValue::from_static("https://example.com");
        assert!(origin_allowed(&origin, &allowed));
        assert!(!origin_allowed(&origin, &[]));
    }

    #[test]
    fn test_state_is_slim_unless_asked() {
        use ::rand::SeedableRng;

        let mut rng = StdRng::seed_from_u64(7);
        let mut sim = Simulation::new(&mut rng);
        sim.step_n(&mut rng, 20);

        let slim = serde_json::to_value(simulation_to_response(&sim, Include::default())).unwrap();
        assert!(slim.get("hyphae").is_some());
        assert!(slim.get("segments").is_none());
        assert!(slim.get("nutrients").is_none());

        let include = Include::parse(Some("all")).unwrap();
        let full = serde_json::to_value(simulation_to_response(&sim, include)).unwrap();
        let grid_size = sim.config.grid_size;
        assert_eq!(
            full["nutrients"]["sugar"].as_array().unwrap().len(),
            grid_size
        );
        assert_eq!(full["obstacles"].as_array().unwrap().len(), grid_size);
        assert_eq!(
            full["segments"].as_array().unwrap().len(),
            sim.state.segments.len()
        );
    }
}
