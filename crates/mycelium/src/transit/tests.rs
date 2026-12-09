use rand::rngs::StdRng;
use rand::SeedableRng;

use super::network::WIDEST_CROSSING;
use super::*;
use crate::graph::{EdgeKind, MyceliumGraph};
use crate::grid::Grid;

/// An empty plain with a town on each of the given points, the first one home.
fn plain(size: usize, towns: &[(f32, f32)]) -> Scenario {
    Scenario {
        name: "plain".into(),
        title: "A plain".into(),
        grid_size: size,
        km_per_cell: 1.0,
        towns: towns
            .iter()
            .map(|&(x, y)| Town {
                name: String::new(),
                x,
                y,
            })
            .collect(),
        home: 0,
        farms: Vec::new(),
        water: Grid::new(size, false),
        relief: Grid::new(size, 0.0),
        rail: Vec::new(),
    }
}

/// Lay a trail through the points, a node on each.
fn trail(graph: &mut MyceliumGraph, points: &[(f32, f32)]) {
    let mut previous = None;
    for &(x, y) in points {
        let node = graph
            .nearest_node(x, y)
            .filter(|&n| {
                let n = &graph.nodes[n as usize];
                n.x == x && n.y == y
            })
            .unwrap_or_else(|| graph.add_node(x, y, 0, 0));
        if let Some(previous) = previous {
            graph.add_edge(previous, node, EdgeKind::Growth);
        }
        previous = Some(node);
    }
}

/// Whether the links join all `count` towns into one network.
fn joins_all(count: usize, links: &[(usize, usize)]) -> bool {
    let mut reached = vec![false; count];
    reached[0] = true;
    let mut frontier = vec![0];
    while let Some(town) = frontier.pop() {
        for &(a, b) in links {
            let other = match town {
                t if t == a => b,
                t if t == b => a,
                _ => continue,
            };
            if !reached[other] {
                reached[other] = true;
                frontier.push(other);
            }
        }
    }
    reached.iter().all(|&r| r)
}

#[test]
fn scenarios_are_found_by_name() {
    for name in Scenario::NAMES {
        assert_eq!(
            Scenario::named(name).map(|s| s.name).as_deref(),
            Some(*name)
        );
    }
    assert!(Scenario::named("atlantis").is_none());
}

#[test]
fn tokyo_towns_stand_on_dry_land() {
    let tokyo = Scenario::tokyo();
    assert_eq!(tokyo.towns[tokyo.home].name, "Tokyo");
    for town in &tokyo.towns {
        let cell = tokyo.water.get(town.x as usize, town.y as usize);
        assert_eq!(cell, Some(&false), "{} is off the map or afloat", town.name);
        // Room for the food, and for a tip to come within reach
        let margin = FOOD_RADIUS;
        let far_side = tokyo.grid_size as f32 - margin;
        assert!(
            town.x >= margin && town.y >= margin && town.x <= far_side && town.y <= far_side,
            "{} is on the edge of the map",
            town.name
        );
    }
}

#[test]
fn tokyo_has_sea_and_mountains() {
    let tokyo = Scenario::tokyo();
    let cells = (tokyo.grid_size * tokyo.grid_size) as f32;
    let wet = tokyo.water.iter().filter(|&&w| w).count() as f32 / cells;
    assert!((0.2..0.5).contains(&wet), "{wet} of the map is water");
    let highest = tokyo.relief.iter().copied().fold(0.0, f32::max);
    assert!(highest > 0.8 && highest <= 1.0);
    // Tokyo bay lies between Kawasaki and Kisarazu
    let town = |name: &str| tokyo.towns.iter().position(|t| t.name == name).unwrap();
    assert!(tokyo.water_between(town("Kawasaki"), town("Kisarazu")) > WIDEST_CROSSING);
    assert_eq!(tokyo.water_between(town("Tokyo"), town("Saitama")), 0.0);
}

#[test]
fn rail_and_spanning_tree_join_every_town() {
    let tokyo = Scenario::tokyo();
    let count = tokyo.towns.len();
    assert!(joins_all(count, &tokyo.rail));

    let tree = TransitNetwork::spanning_tree(&tokyo);
    assert_eq!(tree.tubes.len(), count - 1);
    let links: Vec<(usize, usize)> = tree
        .tubes
        .iter()
        .map(|t| (t.a as usize, t.b as usize))
        .collect();
    assert!(joins_all(count, &links));
    for &(a, b) in &links {
        assert!(tokyo.water_between(a, b) <= WIDEST_CROSSING);
    }

    // The railways pay for shorter trips and spare routes with more track
    let (tree, rail) = (tree.measures(), TransitNetwork::railways(&tokyo).measures());
    assert_eq!(tree.fault_tolerance, 0.0);
    assert!(rail.length > tree.length);
    assert!(rail.mean_distance < tree.mean_distance);
    assert!(rail.fault_tolerance > 0.5);
}

#[test]
fn measures_of_a_triangle() {
    let towns = plain(10, &[(1.0, 1.0), (5.0, 1.0), (1.0, 4.0)]);

    let ring = TransitNetwork::between_towns(&towns, &[(0, 1), (1, 2), (2, 0)]).measures();
    assert!((ring.length - 12.0).abs() < 1e-5);
    assert!((ring.mean_distance - 4.0).abs() < 1e-5);
    assert_eq!(ring.fault_tolerance, 1.0);

    // Without the long side the trip between its ends goes round the corner
    let corner = TransitNetwork::between_towns(&towns, &[(0, 1), (2, 0)]).measures();
    assert!((corner.length - 7.0).abs() < 1e-5);
    assert!((corner.mean_distance - 14.0 / 3.0).abs() < 1e-5);
    assert_eq!(corner.fault_tolerance, 0.0);
}

#[test]
fn only_bridges_between_towns_count_as_faults() {
    // 0 - 1 - 2 with a ring 2 - 3 - 4 - 2 hanging off the far end; towns on 0, 1 and 3
    let towns = plain(20, &[(2.0, 2.0), (6.0, 2.0), (14.0, 2.0)]);
    let mut graph = MyceliumGraph::default();
    trail(
        &mut graph,
        &[(2.0, 2.0), (6.0, 2.0), (10.0, 2.0), (14.0, 2.0)],
    );
    trail(&mut graph, &[(14.0, 2.0), (14.0, 6.0), (10.0, 2.0)]);
    let network = TransitNetwork::from_mycelium(&graph, &towns);
    assert_eq!(network.towns_connected(), 3);
    assert_eq!(network.tubes.len(), 5);

    let measures = network.measures();
    let ring = 4.0 + 4.0 + 32f32.sqrt();
    assert!((measures.length - (8.0 + ring)).abs() < 1e-4);
    assert!((measures.fault_tolerance - ring / (8.0 + ring)).abs() < 1e-4);
}

#[test]
fn mycelium_is_merged_and_trimmed() {
    let towns = plain(40, &[(10.0, 10.0), (30.0, 10.0), (20.0, 36.0)]);
    let mut graph = MyceliumGraph::default();
    let road: Vec<(f32, f32)> = (0..=10).map(|i| (10.0 + 2.0 * i as f32, 10.0)).collect();
    trail(&mut graph, &road);
    // A second trail over the same ground, a dead end, and a scrap nobody is joined to
    let again: Vec<(f32, f32)> = road.iter().map(|&(x, y)| (x + 0.5, y + 0.5)).collect();
    trail(&mut graph, &again);
    trail(&mut graph, &[(20.0, 10.0), (20.0, 6.0), (20.0, 2.0)]);
    trail(&mut graph, &[(4.0, 30.0), (8.0, 30.0)]);

    let network = TransitNetwork::from_mycelium(&graph, &towns);
    assert_eq!(network.tubes.len(), 10);
    assert_eq!(network.nodes.len(), 11);
    // The third town was never reached
    assert_eq!(network.towns_connected(), 2);
    assert_eq!(network.terminals[2], None);
    let home = network.terminals[0].unwrap();
    assert_eq!(network.nodes[home as usize], (10.0, 10.0));
}

#[test]
fn flow_keeps_the_short_way_and_drops_the_detour() {
    let towns = plain(40, &[(10.0, 10.0), (30.0, 10.0)]);
    let mut graph = MyceliumGraph::default();
    let road: Vec<(f32, f32)> = (0..=10).map(|i| (10.0 + 2.0 * i as f32, 10.0)).collect();
    trail(&mut graph, &road);
    let mut detour = vec![(10.0, 10.0)];
    detour.extend((1..=5).map(|i| (10.0, 10.0 + 2.0 * i as f32)));
    detour.extend((1..=10).map(|i| (10.0 + 2.0 * i as f32, 20.0)));
    detour.extend((1..=5).map(|i| (30.0, 20.0 - 2.0 * i as f32)));
    trail(&mut graph, &detour);

    let mut network = TransitNetwork::from_mycelium(&graph, &towns);
    assert_eq!(network.tubes.len(), 30);
    assert_eq!(network.measures().fault_tolerance, 1.0);

    let mut rng = StdRng::seed_from_u64(7);
    let model = Adaptation {
        flow: 1.0,
        ..Adaptation::default()
    };
    assert!(network.adapt(&mut rng, &model, model.max_iterations));
    assert!(network.iterations < model.max_iterations);
    assert_eq!(network.tubes.len(), 10);
    assert_eq!(network.towns_connected(), 2);
    let measures = network.measures();
    assert!((measures.length - 20.0).abs() < 1e-4);
    assert!((measures.mean_distance - 20.0).abs() < 1e-4);
    assert_eq!(measures.fault_tolerance, 0.0);
}

#[test]
fn thinning_never_parts_the_towns() {
    // A ladder between two towns: every rung and one of the rails must go
    let towns = plain(40, &[(4.0, 10.0), (34.0, 10.0)]);
    let mut graph = MyceliumGraph::default();
    let rail =
        |y: f32| -> Vec<(f32, f32)> { (0..=15).map(|i| (4.0 + 2.0 * i as f32, y)).collect() };
    trail(&mut graph, &rail(10.0));
    trail(&mut graph, &rail(12.0));
    for i in 0..=15 {
        let x = 4.0 + 2.0 * i as f32;
        trail(&mut graph, &[(x, 10.0), (x, 12.0)]);
    }

    let mut network = TransitNetwork::from_mycelium(&graph, &towns);
    let mut rng = StdRng::seed_from_u64(3);
    let model = Adaptation {
        flow: 0.5,
        ..Adaptation::default()
    };
    network.adapt(&mut rng, &model, model.max_iterations);
    assert_eq!(network.towns_connected(), 2);
    let measures = network.measures();
    assert!((measures.mean_distance - 30.0).abs() < 1e-3);
    assert!((measures.length - 30.0).abs() < 1e-3);
}

#[test]
fn a_run_explores_then_thins_what_it_found() {
    let grow = |seed: u64| {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut run = TransitRun::new(Scenario::tokyo(), &mut rng);
        assert_eq!(run.phase(), Phase::Exploring);
        assert_eq!(run.towns_found(), 1);
        for _ in 0..400 {
            run.step(&mut rng);
        }
        assert_eq!(run.phase(), Phase::Exploring);
        assert!(run.towns_found() > 5, "found {}", run.towns_found());

        run.begin_refining();
        assert_eq!(run.phase(), Phase::Refining);
        let explored = run.explored.clone().unwrap();
        for _ in 0..200 {
            run.step(&mut rng);
        }
        (run, explored)
    };

    let (run, explored) = grow(11);
    let network = run.network.as_ref().unwrap();
    assert_eq!(network.iterations, 200);
    assert!(network.tubes.len() < explored.tubes.len());
    assert_eq!(network.towns_connected(), explored.towns_connected());
    assert!(network.towns_connected() >= run.towns_found());
    // Nothing was grown across the water
    for node in &run.sim.state.graph.nodes {
        let cell = run.scenario.water.get(node.x as usize, node.y as usize);
        assert_eq!(cell, Some(&false));
    }
    // Every town in the network can still be reached from every other
    let towns = network.towns_connected() as f32;
    let measures = network.measures();
    assert!(measures.mean_distance > 0.0 && measures.mean_distance < towns * 200.0);
    assert!(measures.length < explored.measures().length);

    // The same seed grows the same network
    let (again, _) = grow(11);
    let again = again.network.unwrap();
    assert_eq!(again.nodes, network.nodes);
    assert_eq!(again.tubes, network.tubes);
}

/// A square of land in the sea with a lake, a hill, three towns and a farm on it.
const DRAWN: &str = "
name: square
km_per_cell: 2.0
grid_size: 60
center: {lat: 0.0, lon: 10.0}
home: West
towns:
  - {name: North, lat: 0.3, lon: 10.0}
  - {name: West, lat: 0.0, lon: 9.7}
  - {name: East, lat: 0.0, lon: 10.3}
farms:
  - {name: Dairy, lat: -0.2, lon: 10.2}
coast: [[9.6, 0.4], [10.4, 0.4], [10.4, -0.4], [9.6, -0.4]]
lakes:
  - [[9.95, 0.05], [10.05, 0.05], [10.05, -0.05], [9.95, -0.05]]
mountains:
  - {lat: -0.25, lon: 10.0, radius_km: 20}
rail:
  - [West, North]
  - [North, East]
";

#[test]
fn a_map_can_be_drawn_in_degrees() {
    let map = Scenario::from_yaml(DRAWN).unwrap();
    assert_eq!(
        (map.name.as_str(), map.title.as_str()),
        ("square", "square")
    );
    assert_eq!((map.grid_size, map.km_per_cell), (60, 2.0));
    assert_eq!(map.towns[map.home].name, "West");
    assert_eq!(map.rail, vec![(1, 0), (0, 2)]);

    // A degree is some 111 km, or 55 cells: north is up and east is right
    let (north, west, east) = (&map.towns[0], &map.towns[1], &map.towns[2]);
    assert!((north.x - 30.0).abs() < 0.01 && (north.y - 13.4).abs() < 0.1);
    assert!((west.x - 13.3).abs() < 0.1 && (west.y - 30.0).abs() < 0.01);
    assert!((east.x - 46.7).abs() < 0.1 && (east.y - 30.0).abs() < 0.01);
    // A farm is placed the way a town is
    let dairy = &map.farms[0];
    assert_eq!((map.farms.len(), dairy.name.as_str()), (1, "Dairy"));
    assert!((dairy.x - 41.1).abs() < 0.1 && (dairy.y - 41.1).abs() < 0.1);

    // Sea round the square, the lake in its middle, the hill to the south
    assert!(map.water[(2, 2)] && map.water[(57, 30)] && map.water[(30, 30)]);
    assert!(!map.water[(20, 20)] && !map.water[(30, 44)]);
    assert!(map.relief[(30, 44)] > 0.9);
    assert_eq!(map.relief[(20, 20)], 0.0);
    assert_eq!(map.water_between(1, 2), 6.0);
}

/// A map of `size` cells a side, all sea but for a block of land with a ridge down its middle.
fn rows(size: usize) -> String {
    let mut terrain = String::new();
    for y in 0..size {
        terrain += "  ";
        for x in 0..size {
            let land = (5..size - 5).contains(&x) && (5..size - 5).contains(&y);
            terrain.push(match (land, x) {
                (false, _) => '~',
                (true, 20) => '^',
                (true, 19 | 21) => '5',
                (true, _) => '.',
            });
        }
        terrain.push('\n');
    }
    terrain
}

#[test]
fn a_map_can_be_drawn_cell_by_cell() {
    let towns = "towns:\n  - {name: A, x: 10.5, y: 12.5}\n  - {name: B, x: 30.5, y: 12.5}\n  - {name: Pier, x: 20.5, y: 3.5}\n";
    let text = format!(
        "name: block\ntitle: A block\n{towns}terrain: |\n{}",
        rows(40)
    );
    let map = Scenario::from_yaml(&text).unwrap();
    assert_eq!((map.grid_size, map.km_per_cell, map.home), (40, 1.0, 0));
    assert_eq!(map.title, "A block");
    assert!(map.rail.is_empty());
    assert!(map.water[(2, 20)] && map.water[(20, 37)] && !map.water[(6, 20)]);
    assert_eq!(map.relief[(20, 20)], 1.0);
    assert_eq!(map.relief[(21, 20)], 0.5);
    assert_eq!(map.relief[(22, 20)], 0.0);
    // The pier was put in the sea: it stands on a little land of its own
    assert!(!map.water[(20, 3)] && !map.water[(21, 4)] && map.water[(20, 0)]);
    assert!(map.water[(25, 3)]);

    // With no railways to compare with, there is still the shortest tree
    assert!(TransitNetwork::railways(&map).tubes.is_empty());
    assert_eq!(TransitNetwork::spanning_tree(&map).tubes.len(), 2);
}

#[test]
fn a_scenario_survives_being_written_down() {
    let tokyo = Scenario::tokyo();
    let copy = Scenario::from_yaml(&tokyo.to_yaml()).unwrap();
    assert_eq!((&copy.name, &copy.title), (&tokyo.name, &tokyo.title));
    assert_eq!((copy.grid_size, copy.km_per_cell), (200, 1.0));
    assert_eq!((copy.home, &copy.rail), (tokyo.home, &tokyo.rail));
    assert_eq!(copy.water, tokyo.water);
    for (a, b) in copy.towns.iter().zip(&tokyo.towns) {
        assert_eq!(a.name, b.name);
        assert!((a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01);
    }
    assert_eq!(copy.farms.len(), 3);
    for (a, b) in copy.farms.iter().zip(&tokyo.farms) {
        assert_eq!(a.name, b.name);
        assert!((a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01);
    }
    // Heights are written in tenths, and only those of the land
    for x in 0..200 {
        for y in 0..200 {
            let drawn = if tokyo.water[(x, y)] {
                0.0
            } else {
                tokyo.relief[(x, y)]
            };
            assert!((copy.relief[(x, y)] - drawn).abs() <= 0.051);
        }
    }
    // Written down again, nothing changes
    assert_eq!(
        Scenario::from_yaml(&copy.to_yaml()).unwrap().to_yaml(),
        copy.to_yaml()
    );

    // Names are safe whatever is in them
    let mut odd = copy;
    odd.towns[0].name = "Saint: \"Elsewhere\" #1".into();
    odd.title = "yes".into();
    let back = Scenario::from_yaml(&odd.to_yaml()).unwrap();
    assert_eq!(back.towns[0].name, odd.towns[0].name);
    assert_eq!(back.title, "yes");
}

#[test]
fn bad_maps_are_refused() {
    let head = "name: bad\ngrid_size: 40\n";
    let two = "towns:\n  - {name: A, x: 10, y: 10}\n  - {name: B, x: 30, y: 30}\n";
    let cases = [
        (format!("{head}{two}colour: blue\n"), "colour"),
        (format!("name: bad\n{two}"), "grid_size"),
        (format!("name: bad\ngrid_size: 12\n{two}"), "40 to 400"),
        (format!("{head}{two}km_per_cell: 0\n"), "km_per_cell"),
        (format!("{head}towns:\n  - {{name: A, x: 10, y: 10}}\n"), "two towns"),
        (format!("{head}{two}  - {{name: A, x: 20, y: 20}}\n"), "two towns called A"),
        (format!("{head}{two}  - {{name: C, x: 39, y: 20}}\n"), "C is off the map"),
        (format!("{head}{two}  - {{name: C, x: 11, y: 11}}\n"), "A and C"),
        (format!("{head}{two}  - {{name: C, x: 20}}\n"), "C needs"),
        (format!("{head}{two}  - {{name: C, lat: 1, lon: 2}}\n"), "no center"),
        (format!("{head}{two}farms:\n  - {{name: F, x: 40, y: 10}}\n"), "the farm F is off the map"),
        (format!("{head}{two}farms:\n  - {{name: F, x: 20}}\n"), "F needs"),
        (format!("{head}{two}farms:\n  - {{name: F, x: 20, y: 20, cows: 90}}\n"), "cows"),
        (format!("{head}{two}home: C\n"), "no town called C"),
        (format!("{head}{two}rail: [[A, C]]\n"), "no town called C"),
        (format!("{head}{two}rail: [[A, A]]\n"), "A to itself"),
        (format!("{head}{two}coast: [[0, 0], [1, 0], [1, 1]]\n"), "need a center"),
        (
            format!("{head}{two}center: {{lat: 0, lon: 0}}\ncoast: [[0, 0], [1, 1]]\n"),
            "three points",
        ),
        (format!("name: bad\n{two}terrain: |\n  ~~~\n  ~~\n  ~~~\n"), "square"),
        (
            format!("{head}{two}terrain: |\n{}", rows(40).replace('5', "x")),
            "'x'",
        ),
        (
            format!("{head}{two}center: {{lat: 0, lon: 0}}\nlakes: [[[0, 0], [1, 0], [1, 1]]]\nterrain: |\n{}", rows(40)),
            "not both",
        ),
        (format!("name: bad\ngrid_size: 41\n{two}terrain: |\n{}", rows(40)), "40 rows"),
    ];
    for (text, reason) in cases {
        let error = Scenario::from_yaml(&text)
            .map(|_| ())
            .unwrap_err()
            .to_string();
        assert!(error.contains(reason), "{reason:?} is not in {error:?}");
    }
    // The same map, put right: it needs no farms, and may have one beside a town
    let right = Scenario::from_yaml(&format!("{head}{two}")).unwrap();
    assert!(right.farms.is_empty());
    let farm = "farms:\n  - {name: F, x: 11, y: 11}\n";
    let farmed = Scenario::from_yaml(&format!("{head}{two}{farm}")).unwrap();
    assert_eq!(farmed.farms[0].name, "F");

    let error = Scenario::open("atlantis").unwrap_err().to_string();
    assert!(
        error.contains("atlantis") && error.contains("tokyo"),
        "{error}"
    );
    assert_eq!(Scenario::open("tokyo").unwrap().name, "tokyo");
}

#[test]
fn exploring_takes_as_long_as_the_map_is_wide() {
    // Two towns side by side on an empty plain are found at once
    let run = |size: usize| {
        let map = plain(size, &[(20.0, 20.0), (26.0, 20.0)]);
        let mut rng = StdRng::seed_from_u64(5);
        let mut run = TransitRun::new(map, &mut rng);
        while run.phase() == Phase::Exploring {
            run.step(&mut rng);
        }
        assert_eq!(run.towns_found(), 2);
        run.sim.state.frame_index
    };
    assert_eq!(run(40), 300);
    assert_eq!(run(80), 600);
}
