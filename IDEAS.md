# Ideas on the MycoRust core

MycoRust is split so the **growth engine** can be reused without the interactive UI.

```text
mycorust/
├── crates/mycorust-core   # library: step, nutrients, weather, graph, snapshots, metrics
├── crates/mycorust        # interactive app (Macroquad UI + headless HTTP API)
├── web/                   # cute in-browser garden (GitHub Pages)
└── ideas/*                # experiments that only depend on the core
```

Every idea crate does the same thing at heart:

1. Build a `SimulationConfig`
2. Create a `Simulation`
3. Seed nutrients, obstacles, or weather
4. Call `sim.step_n(...)`
5. Read `analyze(&sim)` (and sometimes the mycelium graph)

```rust
use mycorust_core::{analyze, Simulation, SimulationConfig};

let mut sim = Simulation::with_config(&mut rng, SimulationConfig::default());
sim.step_n(&mut rng, 400);
let metrics = analyze(&sim);
println!("resilience {:.3}", metrics.resilience_score());
```

Run any experiment from the repo root:

```bash
cargo run -p mycorust-climate --release
```

The interactive simulator is unchanged:

```bash
cargo run                    # UI (default member)
cargo run -- --headless      # HTTP API
```

---

## Core API the ideas share

| Piece | What it is for |
| --- | --- |
| `Simulation` / `SimulationConfig` | Grow hyphae, branch, fuse, remember, fruit |
| `Grid<T>` | Every field (`nutrients.sugar`, `obstacles`, `soil_moisture`, `zones`, …): flat storage indexed as `grid[(x, y)]`, plus `get`, `fill`, `iter`, `as_slice`, `size`, `to_nested` |
| `NutrientGrid::add_patch` / `clear` | Paint food, images, towns, mazes |
| `Weather` / `EnvironmentalStress` | Drought, flood, heat, cold, pollution |
| `Simulation::apply_stress` | Hold a climate shock on the live network |
| `analyze` → `NetworkMetrics` | Biomass, fragmentation, loops, moisture, memory |
| `SimulationConfig::record_segments` | Hyphal trails (`state.segments`, oldest first; `sim.segment_age(&segment)` for fading); leave **on** for the UI / generative SVG, **off** for other experiments |
| `SimulationConfig::record_graph` → `MyceliumGraph` | The whole mycelium body in `state.graph`, kept after tips die: `nodes`, `edges` (growth, fusion, anastomosis), `nearest_node`, `shortest_path`, `total_length`, `component_count`, `cycle_count`. Off by default; `graph_node_spacing` sets the detail |
| `SimulationConfig::species` / `SpeciesConfig` | Several species in one world, each with growth, branching, metabolism, uptake, and chemotaxis multipliers; `Hypha::species`, `sim.species_counts()`, `sim.spawn_hypha_of_species(...)` |
| `to_json` / `from_json`, `save_snapshot` / `load_snapshot` | Save a run (config + full state) and resume it later |

`NetworkMetrics` includes living hyphae, connections, energy, connected components, fragmentation (`1 - largest_component / living`), mean degree, cycle count, nutrient mass, memory mass, and a `resilience_score()` in `0..=1`. It describes the **living tips**; `state.graph` describes the body they have laid down.

Grids, the graph, species, and snapshots together:

```rust
use mycorust_core::{Simulation, SimulationConfig, SpeciesConfig};

let config = SimulationConfig {
    grid_size: 80,
    record_graph: true, // keep the whole body, not just the tips
    species: vec![
        SpeciesConfig { name: "pioneer".into(), growth: 1.3, ..SpeciesConfig::default() },
        SpeciesConfig { name: "hoarder".into(), uptake: 1.2, ..SpeciesConfig::default() },
    ],
    ..SimulationConfig::default()
};
let mut sim = Simulation::with_config(&mut rng, config);

// Grids are flat and indexed by (x, y)
sim.state.obstacles[(10, 12)] = true;
sim.state.nutrients.add_patch(60, 60, 6.0, 1.0, 0.5);
let sugar_here = sim.state.nutrients.sugar[(60, 60)];
let wet_cells = sim.state.soil_moisture.iter().filter(|&&m| m > 0.5).count();

sim.step_n(&mut rng, 400);
println!("living tips per species: {:?}", sim.species_counts());

// Route along the mycelium body
let graph = &sim.state.graph;
if let (Some(a), Some(b)) = (graph.nearest_node(40.0, 40.0), graph.nearest_node(60.0, 60.0)) {
    if let Some((length, nodes)) = graph.shortest_path(a, b) {
        println!("{length:.1} cells through {} nodes", nodes.len());
    }
}

// Stop here, carry on later (or somewhere else)
sim.save_snapshot("colony.json")?;
let mut resumed = Simulation::load_snapshot("colony.json")?;
resumed.step_n(&mut rng, 100);
```

A snapshot does not include the random number generator, so a resumed run only repeats the original if both continue from identically seeded RNGs.

---

## Experiments

| # | Idea | Crate | Status | What it runs |
| --- | --- | --- | --- | --- |
| 1 | Climate bio-indicator | `mycorust-climate` | prototype | Grow → drought → recover; prints fragmentation and resilience |
| 2 | Fungal routing | `mycorust-routing` | prototype | Two nutrient patches; route along the recorded mycelium body vs Euclidean stretch |
| 3 | Living compression | `mycorust-compression` | prototype | Nutrient glyph → graph size vs occupied cells |
| 4 | Generative tools | `mycorust-generative` | prototype | Writes `mycelium-art.svg` from trails and fusions |
| 5 | Intelligence benchmark | `mycorust-benchmark` | prototype | Maze connect + memory + shock adaptation score, seeded, with ms/step |
| 6 | Urban infrastructure | `mycorust-infrastructure` | prototype | Towns as demand, river as terrain; reports road length, loops / degree. With a map (`tokyo`, or a map file): the Tokyo rail experiment, compared with the railways |
| 7 | Materials twin | `mycorust-materials` | prototype | Fill, porosity, cord thickness, insulation proxy |
| 8 | Ethics sandbox | `mycorust-ethics` | prototype | Exploit vs steward strategies on the same world |
| 9 | Sound / music | `mycorust-sound` | prototype | Maps growth to a `mycelium-score.wav` |
| 10 | Evolutionary sandbox | `mycorust-evolution` | prototype | Mutates genomes; selects biomass + resilience; candidates scored in parallel |

These are **working sketches**, not papers. They exist so the next step is science or design on top of a shared engine, not another copy of the simulator.

---

### 1. Mycelium as a climate-response model

Use growth as a **proxy sensor** for environmental stress: drought, flooding, heat, cold, pollution.

Instead of forecasting weather, you watch the network **collapse, reroute, or recover**.

**Why it is interesting**

- Mycelium is extremely sensitive to moisture and temperature
- Few simulations treat fungi as early-warning sensors
- Outputs map cleanly onto the core metrics: resilience, recovery time, fragmentation

**Who cares:** climate researchers, environmental NGOs, systems ecologists.

```bash
cargo run -p mycorust-climate --release
```

---

### 2. Fungal network optimization as a routing algorithm

Treat the mycelium as a graph:

- **nodes** — nutrient patches / points along the hyphae
- **edges** — hyphae and anastomoses
- **flow** — carbon and nitrogen

The experiment turns on `record_graph`, so the route runs through the mycelium the colony actually built (`graph.shortest_path`), including stretches whose tips have since died. Each patch centre is joined to every body node inside the patch, and the route is measured centre to centre. The tip-to-tip measure (`shortest_path_length` over living hyphae) is printed next to it; with the default seed it ends as `none`, because the tips that linked the patches are gone while the body they built still connects them.

Let it solve shortest paths, fault-tolerant routing, and congestion, then compare with Dijkstra, A*, or ant-colony methods.

**Why it is interesting**

- Slime molds are famous for this; fungi are not
- Mycelium forms loops and redundancy on its own
- Fungi already balance cost vs robustness

```bash
cargo run -p mycorust-routing --release
```

This is the most paper-shaped idea in the set.

---

### 3. Mycelium as a living compression algorithm

Feed spatial information in as nutrients. The fungus keeps a **minimal connecting structure**.

Example: input image → nutrient field → mycelial graph of what it considers essential.

**Why it is interesting**

- Unconventional / spatial computation
- Cousin of reservoir computing, almost no tooling

```bash
cargo run -p mycorust-compression --release
```

---

### 4. Digital mycelium for creative tools

The same simulator as a generative engine: textures, album art, architectural layouts, textile patterns — parameterized by **biology**, not Perlin noise.

```bash
cargo run -p mycorust-generative --release
# writes mycelium-art.svg
```

Low competition, high aesthetic value.

---

### 5. Mycelium network intelligence benchmark

Score the network the way you would score a model:

- solve a maze
- optimize transport between patches
- remember past nutrient locations
- adapt after a shock

**Why it is interesting**

- Most “bio-inspired AI” ignores fungi
- Reservoir computing with mycelium is barely explored

```bash
cargo run -p mycorust-benchmark --release          # seed 19
cargo run -p mycorust-benchmark --release -- 7     # any other seed
```

The scores are identical for a given seed; only the final `ms/step` line depends on the machine.

---

### 6. Urban infrastructure inspired by fungi

Grow road, power, or drainage networks from the bottom up. Constraints become terrain, demand (population), and failure tolerance.

**Why it is interesting**

- Most infrastructure optimization is top-down
- Fungi are adaptive and redundant

```bash
cargo run -p mycorust-infrastructure --release
```

**The Tokyo rail experiment.** Tero et al. (Science, 2010) let a slime mould join oat flakes laid out like the towns around Tokyo, and got a network comparable to the region's railways. `mycorust_core::transit` plays it with the mycelium: hyphae explore a hand-drawn map of the Kantō plain (sea as obstacles, mountains as light, towns as food), then the paper's tube model thins what they explored by pushing flow between the towns. The result is compared with a simplified railway graph and the minimum spanning tree on total length, mean trip, and fault tolerance.

```bash
cargo run -p mycorust-infrastructure --release -- tokyo [seed] [flow]   # table
cargo run -p mycorust --release -- --scenario tokyo                      # watch it
```

See *Tokyo Rail Scenario* in the [README](README.md) for the measures and for what is approximate.

**Other maps.** The Tokyo map is a file ([`maps/tokyo.yaml`](maps/tokyo.yaml)), and the experiment runs on any map written the same way, or painted as a picture (blue water, red dots for towns, darker ground for hills):

```bash
cargo run -p mycorust-infrastructure --release -- maps/island.yaml [seed] [flow]   # table
cargo run -p mycorust --release -- --scenario maps/island.png                       # watch it
```

[`maps/README.md`](maps/README.md) describes the map files and the colours.

---

### 7. Digital twin for mycelium materials

Simulate composite growth (density, thickness, weak spans) to estimate strength, porosity, and insulation.

Could interest sustainable-materials companies and architecture labs.

```bash
cargo run -p mycorust-materials --release
```

---

### 8. Fungal ethics simulator

Tradeoffs: growth vs sustainability, exploitation vs resilience, cooperation vs competition. Fungi as a metaphor for sharing, collapse, and regeneration.

Fits education, installations, and systems philosophy.

```bash
cargo run -p mycorust-ethics --release
```

---

### 9. Mycelium × sound

Map growth rate → tempo, branching → harmony, nutrient flow → volume, weather → effects. The fungus composes while it grows.

```bash
cargo run -p mycorust-sound --release
# writes mycelium-score.wav
```

---

### 10. Evolutionary fungal sandbox

Multiple strategies (later: species) with mutation, selection, extinction, and symbiosis. Watch dominant tactics emerge and fragile ones disappear.

Almost no open-source tools exist for this.

```bash
cargo run -p mycorust-evolution --release
```

Each generation's candidates are scored in parallel (rayon). Every candidate runs in its own simulation with its own RNG, seeded from the generation number, so the output is the same on any number of threads. Real multi-species worlds are available through `SimulationConfig::species`; this sandbox still evolves one strategy per world.

---

## Adding a new idea

1. Copy an existing `ideas/*` crate.
2. Depend only on `mycorust-core` (and `rand` if you need a seeded RNG, `rayon` if you run many simulations at once).
3. Add the member path to the root `Cargo.toml` workspace list.
4. Keep the interactive UI out of the experiment — if you need pictures, write SVG/CSV from core state, or drive the existing headless API.
5. Seed the RNG (`StdRng::seed_from_u64`) so a run can be repeated, and turn on `record_graph` when the question is about the network's shape rather than its living tips.
