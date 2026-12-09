use super::*;
use crate::config::SpeciesConfig;
use rand::rngs::StdRng;
use rand::SeedableRng;

/// Helper function to create a simulation for testing
fn create_test_simulation() -> (Simulation, StdRng) {
    let mut rng = StdRng::seed_from_u64(42);
    let config = SimulationConfig::default();
    let sim = Simulation::with_config(&mut rng, config);
    (sim, rng)
}

/// A world with nothing in it that could kill or deflect a tip by chance.
fn quiet_config() -> SimulationConfig {
    SimulationConfig {
        obstacle_count: 0,
        zones_enabled: false,
        weather_enabled: false,
        senescence_enabled: false,
        ..SimulationConfig::default()
    }
}

/// Everything `step()` promises about the state it leaves behind.
fn assert_invariants(sim: &Simulation) {
    let state = &sim.state;
    let grid_size = sim.config.grid_size;
    let n = state.hyphae.len();
    if sim.config.max_hyphae > 0 {
        assert!(n <= sim.config.max_hyphae, "{n} hyphae exceed max_hyphae");
    }
    for (i, h) in state.hyphae.iter().enumerate() {
        assert!(h.alive, "hypha {i} is dead after compaction");
        assert!(
            in_bounds(h.x, h.y, grid_size),
            "hypha {i} at ({}, {}) is off the grid",
            h.x,
            h.y
        );
        assert!((0.0..=1.0).contains(&h.energy), "energy {}", h.energy);
        assert!((0.0..=1.0).contains(&h.strength), "strength {}", h.strength);
        if let Some(p) = h.parent {
            assert!(p < i, "hypha {i} has parent {p}");
        }
    }
    for c in &state.connections {
        assert!(c.hypha1 < c.hypha2, "connection is not ordered");
        assert!(c.hypha2 < n, "connection references invalid hypha");
        assert!((0.0..=1.0).contains(&c.strength));
        assert_eq!(
            state.hyphae[c.hypha1].species, state.hyphae[c.hypha2].species,
            "connection joins two species"
        );
        assert!(state.connection_set.contains(&(c.hypha1, c.hypha2)));
    }
    assert_eq!(state.connection_set.len(), state.connections.len());
}

/// Test that simulation can be created and initialized
#[test]
fn test_simulation_creation() {
    let (sim, _) = create_test_simulation();

    // Check that simulation state is initialized
    assert_eq!(sim.state.hyphae.len(), sim.config.initial_hyphae_count);
    assert!(sim.state.frame_index == 0);
    assert!(sim.state.nutrient_memory.size() == sim.config.grid_size);
}

/// Test that simulation can run for multiple steps without panicking
#[test]
fn test_simulation_runs() {
    let (mut sim, mut rng) = create_test_simulation();

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    // Check that simulation state is valid
    assert_eq!(sim.state.frame_index, 100);
}

/// Test that hyphae have valid energy levels after running
#[test]
fn test_hyphae_energy_valid() {
    let (mut sim, mut rng) = create_test_simulation();

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    // Check that all hyphae have valid energy levels
    for hypha in &sim.state.hyphae {
        if hypha.alive {
            assert!(
                hypha.energy >= 0.0 && hypha.energy <= 1.0,
                "Hypha energy {} is out of range [0.0, 1.0]",
                hypha.energy
            );
            assert!(hypha.age >= 0.0, "Hypha age {} is negative", hypha.age);
        }
    }
}

/// Test that hyphae positions are within bounds
#[test]
fn test_hyphae_in_bounds() {
    let (mut sim, mut rng) = create_test_simulation();

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    // Check that all hyphae are within bounds
    for hypha in &sim.state.hyphae {
        if hypha.alive {
            assert!(
                hypha.x >= 0.0 && hypha.x < sim.config.grid_size as f32,
                "Hypha x position {} is out of bounds",
                hypha.x
            );
            assert!(
                hypha.y >= 0.0 && hypha.y < sim.config.grid_size as f32,
                "Hypha y position {} is out of bounds",
                hypha.y
            );
        }
    }
}

/// Test that connections are valid
#[test]
fn test_connections_valid() {
    let (mut sim, mut rng) = create_test_simulation();

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    // Check that all connections reference valid hyphae
    for conn in &sim.state.connections {
        assert!(
            conn.hypha1 < sim.state.hyphae.len(),
            "Connection references invalid hypha1 index {}",
            conn.hypha1
        );
        assert!(
            conn.hypha2 < sim.state.hyphae.len(),
            "Connection references invalid hypha2 index {}",
            conn.hypha2
        );
        assert!(
            conn.hypha1 != conn.hypha2,
            "Connection references same hypha twice"
        );
        assert!(
            conn.strength >= 0.0 && conn.strength <= 1.0,
            "Connection strength {} is out of range [0.0, 1.0]",
            conn.strength
        );
    }
}

/// Test that nutrients are being consumed
#[test]
fn test_nutrients_consumed() {
    let (mut sim, mut rng) = create_test_simulation();
    // Without regeneration the hyphae can only take nutrients away
    sim.config.nutrient_regen_rate = 0.0;
    let initial_total = sim.state.nutrients.total_mass();

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    let final_total = sim.state.nutrients.total_mass();
    assert!(
        final_total >= 0.0,
        "Total nutrients {} is negative",
        final_total
    );
    assert!(
        final_total < initial_total,
        "Nutrients went from {} to {}",
        initial_total,
        final_total
    );
    for (sugar, nitrogen) in sim
        .state
        .nutrients
        .sugar
        .iter()
        .zip(sim.state.nutrients.nitrogen.iter())
    {
        assert!(*sugar >= 0.0 && *nitrogen >= 0.0);
    }
}

/// Test that memory is being updated when memory is enabled
#[test]
fn test_memory_updated() {
    let (mut sim, mut rng) = create_test_simulation();
    sim.config.memory_enabled = true;

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    // Check that memory values are valid
    for x in 0..sim.config.grid_size {
        for y in 0..sim.config.grid_size {
            assert!(
                sim.state.nutrient_memory[(x, y)] >= 0.0
                    && sim.state.nutrient_memory[(x, y)] <= 1.0,
                "Memory value at ({}, {}) is out of range [0.0, 1.0]: {}",
                x,
                y,
                sim.state.nutrient_memory[(x, y)]
            );
        }
    }
    assert!(
        sim.state.nutrient_memory.iter().any(|m| *m > 0.0),
        "Feeding hyphae should leave a memory trace"
    );
}

/// Test that growth limits are respected
#[test]
fn test_growth_limits() {
    let (mut sim, mut rng) = create_test_simulation();
    sim.config.max_hyphae = 100;
    sim.config.max_hyphae_branching_threshold = 80;

    // Run simulation for 500 steps to allow growth
    for _ in 0..500 {
        sim.step(&mut rng);

        // Check that hyphae count doesn't exceed max_hyphae
        assert!(
            sim.state.hyphae.len() <= sim.config.max_hyphae,
            "Hyphae count {} exceeds max_hyphae {}",
            sim.state.hyphae.len(),
            sim.config.max_hyphae
        );
    }
}

/// Test that weather affects the simulation
#[test]
fn test_weather_effects() {
    let (mut sim, mut rng) = create_test_simulation();
    sim.config.weather_enabled = true;

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    // Weather should have updated
    assert!(sim.state.weather.time > 0.0, "Weather time should increase");
    assert!(
        sim.state.weather.temperature >= 0.0 && sim.state.weather.temperature <= 2.0,
        "Temperature {} is out of valid range",
        sim.state.weather.temperature
    );
    assert!(
        sim.state.weather.humidity >= 0.0 && sim.state.weather.humidity <= 1.0,
        "Humidity {} is out of valid range",
        sim.state.weather.humidity
    );
    assert!(
        sim.state.weather.rain >= 0.0 && sim.state.weather.rain <= 1.0,
        "Rain {} is out of valid range",
        sim.state.weather.rain
    );
}

/// Test that simulation statistics are valid
#[test]
fn test_statistics_valid() {
    let (mut sim, mut rng) = create_test_simulation();

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    let (hyphae_count, spores_count, connections_count, fruit_count, avg_energy, total_energy) =
        sim.stats();

    // Check that statistics are valid
    assert_eq!(
        hyphae_count,
        sim.state.hyphae.iter().filter(|h| h.alive).count()
    );
    assert_eq!(
        spores_count,
        sim.state.spores.iter().filter(|s| s.alive).count()
    );
    assert_eq!(connections_count, sim.state.connections.len());
    assert_eq!(fruit_count, sim.state.fruit_bodies.len());
    assert!(
        (0.0..=1.0).contains(&avg_energy),
        "Average energy {} is out of range [0.0, 1.0]",
        avg_energy
    );
    assert!(
        total_energy >= 0.0,
        "Total energy {} is negative",
        total_energy
    );
}

/// Test that simulation can handle many iterations without crashing
#[test]
fn test_long_simulation() {
    let (mut sim, mut rng) = create_test_simulation();

    // Run simulation for 1000 steps
    for _ in 0..1000 {
        sim.step(&mut rng);
    }

    // Check that simulation state is still valid
    assert!(sim.state.frame_index > 0);

    // Check that statistics are valid
    let (hyphae_count, _, _, _, _, _) = sim.stats();
    assert!(
        hyphae_count > 0,
        "Should have at least one hypha after long simulation"
    );
}

/// Test that segments age correctly and expire oldest-first
#[test]
fn test_segments_age() {
    let (mut sim, mut rng) = create_test_simulation();

    // Run long enough for the first trails to reach max_segment_age
    for _ in 0..1200 {
        sim.step(&mut rng);
    }

    assert!(!sim.state.segments.is_empty());
    let mut previous_born = 0;
    for segment in &sim.state.segments {
        let age = sim.segment_age(segment);
        assert!(age >= 0.0, "Segment age {} is negative", age);
        assert!(
            age <= sim.config.max_segment_age,
            "Segment age {} exceeds max_segment_age {}",
            age,
            sim.config.max_segment_age
        );
        assert!(segment.born >= previous_born, "Segments are out of order");
        previous_born = segment.born;
    }
}

/// Test that hyphae can branch, and that each branch knows its parent
#[test]
fn test_hyphae_branching() {
    let mut rng = StdRng::seed_from_u64(42);
    // Fusion moves tips, which would hide where a branch started
    let config = SimulationConfig {
        fusion_enabled: false,
        ..SimulationConfig::default()
    };
    let mut sim = Simulation::with_config(&mut rng, config);

    let mut branches = 0;
    for _ in 0..300 {
        sim.step(&mut rng);
        for child in &sim.state.hyphae {
            // A tip branched this step has not aged yet
            let (Some(p), true) = (child.parent, child.age == 0.0) else {
                continue;
            };
            let parent = &sim.state.hyphae[p];
            assert_eq!(
                (child.prev_x, child.prev_y),
                (parent.x, parent.y),
                "A branch should start where its parent stands"
            );
            assert_eq!(child.species, parent.species);
            branches += 1;
        }
    }
    assert!(branches > 0, "Hyphae should branch within 300 steps");
}

/// Test that fusion works when enabled
#[test]
fn test_fusion_enabled() {
    let (mut sim, mut rng) = create_test_simulation();
    sim.config.fusion_enabled = true;

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    // Fusion should work (may reduce hyphae count when they merge)
    // Just check that simulation doesn't crash and has valid state
    assert!(
        !sim.state.hyphae.is_empty(),
        "Should have at least one hypha"
    );
}

/// Test validation after 100 iterations
#[test]
fn test_validation_after_100_iterations() {
    let (mut sim, mut rng) = create_test_simulation();

    // Run simulation for 100 steps
    for _ in 0..100 {
        sim.step(&mut rng);
    }

    // Validate simulation state
    assert!(
        sim.state.frame_index >= 100,
        "Frame index should be at least 100"
    );

    // Validate hyphae
    for hypha in &sim.state.hyphae {
        if hypha.alive {
            assert!(hypha.energy >= 0.0 && hypha.energy <= 1.0);
            assert!(hypha.age >= 0.0);
            assert!(hypha.x >= 0.0 && hypha.x < sim.config.grid_size as f32);
            assert!(hypha.y >= 0.0 && hypha.y < sim.config.grid_size as f32);
            assert!(hypha.strength >= 0.0 && hypha.strength <= 1.0);
        }
    }

    // Validate connections
    for conn in &sim.state.connections {
        assert!(conn.hypha1 < sim.state.hyphae.len());
        assert!(conn.hypha2 < sim.state.hyphae.len());
        assert!(conn.strength >= 0.0 && conn.strength <= 1.0);
    }

    // Validate nutrients
    for x in 0..sim.config.grid_size {
        for y in 0..sim.config.grid_size {
            assert!(sim.state.nutrients.sugar[(x, y)] >= 0.0);
            assert!(sim.state.nutrients.nitrogen[(x, y)] >= 0.0);
        }
    }
}

#[test]
fn test_record_segments_disabled() {
    let mut rng = StdRng::seed_from_u64(42);
    let config = SimulationConfig {
        record_segments: false,
        ..SimulationConfig::default()
    };
    let mut sim = Simulation::with_config(&mut rng, config);
    sim.step_n(&mut rng, 80);
    assert!(
        sim.state.segments.is_empty(),
        "trails should not be recorded when record_segments is false"
    );
}

/// Indices stay consistent through branching, fusion, death, and compaction
#[test]
fn test_invariants_hold_every_step() {
    for seed in [1, 7, 42] {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut sim = Simulation::with_config(&mut rng, SimulationConfig::default());
        for _ in 0..600 {
            sim.step(&mut rng);
            assert_invariants(&sim);
        }
    }
}

/// The hypha cap evicts tips without leaving dangling indices behind
#[test]
fn test_invariants_hold_at_the_hypha_limit() {
    let mut rng = StdRng::seed_from_u64(3);
    let config = SimulationConfig {
        max_hyphae: 40,
        max_hyphae_branching_threshold: 0, // Unlimited branching, so the cap has to act
        branch_prob: 0.05,
        ..SimulationConfig::default()
    };
    let mut sim = Simulation::with_config(&mut rng, config);
    let mut peak = 0;
    for _ in 0..400 {
        sim.step(&mut rng);
        assert_invariants(&sim);
        peak = peak.max(sim.state.hyphae.len());
    }
    assert_eq!(peak, 40, "The colony should have grown into the cap");
}

/// The colony used to die out after ~8,000 steps because dead slots counted
/// against the branching threshold.
#[test]
fn test_colony_survives_long_run() {
    let (mut sim, mut rng) = create_test_simulation();
    for _ in 0..10_000 {
        sim.step(&mut rng);
    }
    assert_invariants(&sim);
    let (hyphae_count, ..) = sim.stats();
    assert!(hyphae_count > 0, "Colony died out within 10,000 steps");
}

#[test]
fn test_branching_stops_at_threshold() {
    let mut rng = StdRng::seed_from_u64(42);
    let config = SimulationConfig {
        max_hyphae_branching_threshold: 30,
        branch_prob: 0.05,
        fruiting_min_hyphae: usize::MAX, // No spores: branching is the only way to grow
        ..SimulationConfig::default()
    };
    let mut sim = Simulation::with_config(&mut rng, config);
    let mut peak = 0;
    for _ in 0..400 {
        sim.step(&mut rng);
        peak = peak.max(sim.state.hyphae.len());
    }
    assert!(peak <= 30, "Branching took the colony to {peak} hyphae");
    assert!(peak >= 25, "Colony only reached {peak} hyphae");
}

#[test]
fn test_snapshot_round_trip_continues_identically() {
    let mut rng = StdRng::seed_from_u64(42);
    let config = SimulationConfig {
        grid_size: 64,
        record_graph: true,
        ..SimulationConfig::default()
    };
    let mut original = Simulation::with_config(&mut rng, config);
    original.step_n(&mut rng, 300);
    assert!(!original.state.connections.is_empty());

    let json = original.to_json().unwrap();
    let mut restored = Simulation::from_json(&json).unwrap();
    assert_eq!(restored.config, original.config);
    assert_eq!(restored.to_json().unwrap(), json);
    assert_invariants(&restored);

    // Same RNG stream from here on: both must stay in lockstep
    let mut rng_a = StdRng::seed_from_u64(7);
    let mut rng_b = StdRng::seed_from_u64(7);
    original.step_n(&mut rng_a, 200);
    restored.step_n(&mut rng_b, 200);
    assert_eq!(restored.to_json().unwrap(), original.to_json().unwrap());
}

#[test]
fn test_snapshot_rejects_bad_input() {
    let mut rng = StdRng::seed_from_u64(42);
    let config = SimulationConfig {
        grid_size: 32,
        ..SimulationConfig::default()
    };
    let sim = Simulation::with_config(&mut rng, config);
    let json = sim.to_json().unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert!(matches!(
        Simulation::from_json("not json"),
        Err(SnapshotError::Format(_))
    ));

    let mut future = value.clone();
    future["version"] = 99.into();
    assert!(matches!(
        Simulation::from_json(&future.to_string()),
        Err(SnapshotError::Version(99))
    ));

    let mut dangling = value.clone();
    dangling["state"]["hyphae"][0]["parent"] = 1000.into();
    assert!(matches!(
        Simulation::from_json(&dangling.to_string()),
        Err(SnapshotError::Invalid(_))
    ));

    let mut resized = value.clone();
    resized["config"]["grid_size"] = 48.into();
    assert!(matches!(
        Simulation::from_json(&resized.to_string()),
        Err(SnapshotError::Invalid(_))
    ));

    let mut self_loop = value;
    self_loop["state"]["connections"] = serde_json::json!([
        { "hypha1": 0, "hypha2": 0, "strength": 0.1, "signal": 0.0, "flow_accumulator": 0.0 }
    ]);
    assert!(matches!(
        Simulation::from_json(&self_loop.to_string()),
        Err(SnapshotError::Invalid(_))
    ));
}

/// Two tips side by side, old enough to fuse, heading the same way.
fn neighbours(species: [u8; 2]) -> Vec<Hypha> {
    [(100.0, species[0]), (100.3, species[1])]
        .into_iter()
        .map(|(x, species)| Hypha {
            age: 1.0,
            ..Hypha::new(x, 100.0, 0.0, species)
        })
        .collect()
}

fn two_species_config() -> SimulationConfig {
    SimulationConfig {
        species: vec![SpeciesConfig::default(), SpeciesConfig::default()],
        ..quiet_config()
    }
}

#[test]
fn test_same_species_neighbours_fuse_or_connect() {
    let mut rng = StdRng::seed_from_u64(42);
    let mut sim = Simulation::with_config(&mut rng, two_species_config());
    sim.state.hyphae = neighbours([1, 1]);
    sim.step(&mut rng);
    assert_eq!(sim.state.hyphae.len(), 1, "Neighbours should have fused");

    sim.config.fusion_enabled = false;
    sim.state.hyphae = neighbours([1, 1]);
    sim.step(&mut rng);
    assert_eq!(sim.state.hyphae.len(), 2);
    assert_eq!(sim.state.connections.len(), 1);
    assert_invariants(&sim);
}

#[test]
fn test_species_do_not_fuse_or_connect() {
    let mut rng = StdRng::seed_from_u64(42);
    let mut sim = Simulation::with_config(&mut rng, two_species_config());
    sim.state.hyphae = neighbours([0, 1]);
    sim.step(&mut rng);
    assert_eq!(sim.state.hyphae.len(), 2, "Different species must not fuse");
    assert!(sim.state.connections.is_empty());
}

#[test]
fn test_species_are_seeded_apart_and_stay_separate() {
    let mut rng = StdRng::seed_from_u64(42);
    let config = SimulationConfig {
        species: vec![
            SpeciesConfig {
                name: "sprinter".into(),
                growth: 1.4,
                metabolism: 1.3,
                ..SpeciesConfig::default()
            },
            SpeciesConfig {
                name: "forager".into(),
                uptake: 1.3,
                chemotaxis: 1.5,
                ..SpeciesConfig::default()
            },
        ],
        initial_hyphae_count: 6,
        ..SimulationConfig::default()
    };
    let mut sim = Simulation::with_config(&mut rng, config);
    assert_eq!(sim.species_counts(), vec![3, 3]);
    for _ in 0..500 {
        sim.step(&mut rng);
        assert_invariants(&sim); // Includes: no connection joins two species
    }
    assert_eq!(sim.species_counts().iter().sum::<usize>(), sim.stats().0);
    for segment in &sim.state.segments {
        assert!(segment.species < 2);
    }
}

#[test]
fn test_light_patches_are_populated() {
    let (sim, _) = create_test_simulation();
    let light = sim.state.light_exposure.as_slice();
    let darkest = light.iter().copied().fold(f32::INFINITY, f32::min);
    let brightest = light.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(darkest < 0.3, "No shaded patch (darkest cell {darkest})");
    assert!(
        brightest > 0.7,
        "No sunlit patch (brightest cell {brightest})"
    );
    assert!(light.iter().all(|l| (0.0..=1.0).contains(l)));
}

#[test]
fn test_growth_factors() {
    // Moisture: full growth in the comfortable band, penalties scaled by sensitivity
    assert_eq!(moisture_growth_factor(0.5, 0.5), 1.0);
    assert!((moisture_growth_factor(0.0, 0.5) - 0.4).abs() < 1e-6);
    assert!((moisture_growth_factor(1.0, 0.5) - 0.7).abs() < 1e-6);
    assert_eq!(moisture_growth_factor(0.0, 1.0), 0.0);
    assert_eq!(moisture_growth_factor(0.0, 0.0), 1.0);
    // Light: brighter is slower
    assert_eq!(light_growth_factor(0.0, 0.4), 1.0);
    assert!((light_growth_factor(0.5, 0.4) - 0.8).abs() < 1e-6);
}

/// Water flowing toward +x carries nutrients toward +x
#[test]
fn test_flow_carries_nutrients_downstream() {
    let mut rng = StdRng::seed_from_u64(42);
    let mut sim = Simulation::with_config(&mut rng, quiet_config());
    sim.state.nutrients.sugar.fill(0.0);
    sim.state.nutrients.nitrogen.fill(0.0);
    sim.state.nutrients.sugar[(100, 100)] = 1.0;
    // Diffusion only runs around living hyphae
    sim.state.hyphae = vec![Hypha::new(100.0, 100.0, 0.0, 0)];
    sim.state.flow_vx = 0.3;
    sim.state.flow_vy = 0.0;

    let center_of_mass = |sim: &Simulation| {
        let mut mass = 0.0;
        let mut moment_x = 0.0;
        let mut moment_y = 0.0;
        for x in 0..sim.config.grid_size {
            for y in 0..sim.config.grid_size {
                let sugar = sim.state.nutrients.sugar[(x, y)];
                mass += sugar;
                moment_x += sugar * x as f32;
                moment_y += sugar * y as f32;
            }
        }
        (mass, moment_x / mass, moment_y / mass)
    };

    for _ in 0..5 {
        sim.diffuse_nutrients();
    }
    let (mass, x, y) = center_of_mass(&sim);
    assert!(
        (mass - 1.0).abs() < 1e-4,
        "Diffusion changed the mass to {mass}"
    );
    assert!(x > 100.0, "Sugar drifted upstream: x = {x}");
    assert!((y - 100.0).abs() < 1e-3, "Sugar drifted sideways: y = {y}");
}

#[test]
fn test_graph_records_the_whole_mycelium() {
    let mut rng = StdRng::seed_from_u64(42);
    let config = SimulationConfig {
        record_graph: true,
        initial_hyphae_count: 1,
        fruiting_min_hyphae: usize::MAX, // No spores: every tip descends from the first
        ..quiet_config()
    };
    let spacing = config.graph_node_spacing;
    let mut sim = Simulation::with_config(&mut rng, config);
    sim.step_n(&mut rng, 600);

    let graph = &sim.state.graph;
    let tips = sim.state.hyphae.len();
    assert!(tips > 1, "Expected the colony to branch");
    assert!(graph.nodes.len() > tips);
    for edge in &graph.edges {
        assert!((edge.a as usize) < graph.nodes.len());
        assert!((edge.b as usize) < graph.nodes.len());
    }
    assert_eq!(graph.component_count(), 1, "Mycelium graph fell apart");
    assert!(graph.total_length() > 0.0);

    // Every tip hangs off the graph, never further than one node spacing away
    for h in &sim.state.hyphae {
        let node = &graph.nodes[h.node.expect("tip without a graph node") as usize];
        let dist = ((node.x - h.x).powi(2) + (node.y - h.y).powi(2)).sqrt();
        assert!(dist <= spacing, "Tip is {dist} from its last node");
    }
    let first = sim.state.hyphae[0].node.unwrap();
    let last = sim.state.hyphae[tips - 1].node.unwrap();
    assert!(graph.shortest_path(first, last).is_some());
}

#[test]
fn test_graph_is_off_by_default() {
    let (mut sim, mut rng) = create_test_simulation();
    sim.step_n(&mut rng, 100);
    assert!(sim.state.graph.is_empty());
    assert!(sim.state.hyphae.iter().all(|h| h.node.is_none()));
}

#[test]
fn test_reset_starts_one_tip_per_species() {
    let mut rng = StdRng::seed_from_u64(42);
    let mut sim = Simulation::with_config(&mut rng, two_species_config());
    sim.step_n(&mut rng, 100);
    sim.reset(&mut rng);
    assert_eq!(sim.species_counts(), vec![1, 1]);
    assert!(sim.state.connections.is_empty());
    assert!(sim.state.segments.is_empty());
    sim.step_n(&mut rng, 50);
    assert_invariants(&sim);
}
