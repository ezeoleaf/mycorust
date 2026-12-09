# Ideas on the MycoRust engines

MycoRust is split so the **engines** can be reused without the interactive UI. There are two: one grows a mycelium, the other lichens.

```text
mycorust/
├── crates/world           # library both engines stand on: grid, seasons and weather, map files
├── crates/mycelium        # library: step, nutrients, graph, snapshots, metrics, transit scenarios
├── crates/lichen          # library: lichens on rock, a day at a time
├── crates/mycorust        # interactive app (Macroquad UI + headless HTTP API)
├── web/                   # cute in-browser gardens (GitHub Pages)
├── ideas/mycelium/*       # experiments that only depend on the mycelium engine
└── ideas/lichen/*         # experiments on the lichen engine
```

The mycelium ideas come first; the [lichen experiments](#lichen-experiments) have a section of their own further down.

Every mycelium idea crate does the same thing at heart:

1. Build a `SimulationConfig`
2. Create a `Simulation`
3. Seed nutrients, obstacles, or weather
4. Call `sim.step_n(...)`
5. Read `analyze(&sim)` (and sometimes the mycelium graph)

```rust
use mycorust_mycelium::{analyze, Simulation, SimulationConfig};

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
use mycorust_mycelium::{Simulation, SimulationConfig, SpeciesConfig};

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

## Mycelium experiments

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

**The Tokyo rail experiment.** Tero et al. (Science, 2010) let a slime mould join oat flakes laid out like the towns around Tokyo, and got a network comparable to the region's railways. `mycorust_mycelium::transit` plays it with the mycelium: hyphae explore a hand-drawn map of the Kantō plain (sea as obstacles, mountains as light, towns as food), then the paper's tube model thins what they explored by pushing flow between the towns. The result is compared with a simplified railway graph and the minimum spanning tree on total length, mean trip, and fault tolerance.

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

## Lichen experiments

The lichen engine (`mycorust-lichen`) is the second organism in the repo. A lichen is a fungus with an alga or a cyanobacterium living inside it; it is alive only while wet, and grows at its edge. The engine steps a `Community` of thalli on a `Surface` one day at a time under a `Climate`: wet days earn or cost each cell carbon, cells of one thallus share it, and a cell with enough saved takes the rock beside it. The README's *Lichens* section has the rules and the four invented lichens.

```rust
use mycorust_lichen::{Community, Config, Surface};

let mut rock = Community::new(Config::default(), Surface::boulder(128, &mut rng));
rock.grow_years(100.0, &mut rng);
let census = rock.census();
for (species, standing) in rock.config.species.iter().zip(&census.species) {
    println!("{}: {:.0}% of the rock, {} thalli", species.name, standing.cover * 100.0, standing.thalli);
}
```

| Piece | What it is for |
| --- | --- |
| `Community` / `Config` | The thalli on a surface: `step` (one day), `grow_years`, `plant`, `census`, and the grids `owner`, `reserve`, `soil`, `nitrogen`. The config holds the species, the climate, arrivals from elsewhere, how spores find partners, and losses |
| `Surface` | The rock: `plain`, `boulder`, `from_map`, `pollute` (smoke), `manure` (ammonia), `clear_air`, with the grids `rock`, `exposure`, `holding`, `pollution`, `ammonia` |
| `Climate` / `Day` | Showers a year and how long each lasts, dewy nights, temperature, and whether the rain leans to winter |
| `Species` | The numbers a lichen lives by. `Species::defaults()` gives the four invented ones |
| `carbon` / `yearly` | What a day, or an average year, leaves one cell on given rock, without growing anything |
| `Map`, `Grid`, `Season` | Shared with the mycelium engine through `mycorust-world` |

| # | Idea | Crate | What it runs |
| --- | --- | --- | --- |
| L1 | Wet and dry | `lichen-wetdry` | The same hours of rain as many short showers or a few long ones: what a year leaves each lichen |
| L2 | Territory | `lichen-territory` | Two thalli side by side for a century, every pair of lichens, then one pair on poorer and poorer rock |
| L3 | Air-quality map | `lichen-air` | Each lichen grown on a map whose towns dirty the air; the air is read back from which lichens live where |
| L4 | Dating a surface | `lichen-dating` | A growth curve from surfaces of known age, used to date others, and how wrong it goes |
| L5 | Finding a partner | `lichen-partners` | Fragments against spores on open rock and across a gap of bare ground |
| L6 | From rock to soil | `lichen-soil` | Lichens make soil of a bare boulder, then a mycelium is planted in it |
| L7 | Coming back to cleaner air | `lichen-recovery` | Smoke builds up over a boulder until it is bare and then clears, fast or slowly: when each lichen is back, and in what order |
| L8 | Farms read from lichens | `lichen-farms` | The lichens together on a map with farms and without them, with the towns' air clean and smoky: who holds the land at each distance from a farm |

```bash
cargo run --release -p lichen-wetdry     # most take a few seconds, the last two about a minute
make lichen-ideas                        # all eight
```

The same warning as above, and more: the lichens are invented, the constants were chosen by hand, and nothing is fitted. A result here says what the model's rules lead to. Whether real lichens do the same is what the papers named with each idea are for (full references in [`web/how-it-works.html`](web/how-it-works.html)).

### L1. Wet and dry

A lichen is switched on by water and off by drying, and both cost it something: it burns carbon for as long as it is wet, and loses some each time rain wakes it from dry. So the hours of rain in a year say little. What matters is how they fall.

Every sky here drops 450 hours of rain a year. Carbon one cell is left with after a year, in cells of lichen, with dew on three rainless nights in ten:

| Showers a year | Hours each | Map crust | Sun rosette | Old beard | Rain jelly |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 900 | 0.5 | +0.59 | −5.46 | −3.16 | −3.31 |
| 450 | 1 | +0.41 | −0.97 | −0.91 | −0.93 |
| 225 | 2 | +0.29 | +0.46 | −0.08 | −0.02 |
| 150 | 3 | +0.23 | +0.61 | +0.16 | +0.16 |
| 75 | 6 | +0.18 | +0.55 | +0.43 | +0.22 |
| 38 | 12 | +0.16 | +0.47 | +0.57 | +0.19 |
| 19 | 24 | +0.14 | +0.41 | +0.63 | +0.13 |

The thin crust fills quickly and pays little to wake, so it does best on many short showers, which ruin the other three. The rosette wants showers of about three hours, the jelly six, and the beard does best with rain seldom and long, living on dew in between: without dew it barely breaks even under any sky. Grown for 30 years, one rosette is dead under one-hour showers, 80 cells wide under three-hour ones and 46 under twelve-hour ones.

*In the field:* green-algal lichens wake in damp air alone, cyanobacterial ones need liquid water (Lange, Kilian & Ziegler, 1986).

### L2. Territory

Two thalli are set down 16 cells apart on rock that suits all four lichens and left for 100 years.

| Pair | Met in year | What happens |
| --- | ---: | --- |
| Two of a kind (any) | 15 to 61 | They grow together into one |
| Map crust, Sun rosette | 20 | The rosette grows over the crust, and takes the whole rock |
| Map crust, Old beard | 44 | They stop where they meet |
| Map crust, Rain jelly | 49 | They stop where they meet |
| Sun rosette, Old beard | 18 | The beard grows over the rosette, slowly: 113 cells by the end of the century |
| Sun rosette, Rain jelly | 20 | The rosette grows over the jelly |
| Old beard, Rain jelly | 58 | The beard grows over the jelly |

Being overgrown is not the end of the crust, though. The same crust and rosette on rock that holds less and less water:

| Water holding | What happens |
| ---: | --- |
| 0.8, 0.6, 0.5 | The rosette grows over the crust |
| 0.4 | They stop where they meet: the rosette reaches the crust with nothing left to push with (4 cells against 1893) |
| 0.3, 0.2 | The rosette dies on its own, and the crust has the rock |

The slow lichen keeps the ground the quick one cannot live on, which is the usual reading of why crusts hold the driest, barest rock.

*In the field:* Pentecost (1980) on competition between lichens on rock.

### L3. Air-quality map

Lichens take everything from the air and cannot keep pollutants out, and each kind stands a different amount, so which lichens live at a place says how clean its air has been. Hawksworth & Rose (1970) made a scale of zones of it for England and Wales.

Here every town of a map dirties the air around it. Each of the four lichens is grown alone on the land for 40 years, and at each place the lichens living there are counted:

```bash
cargo run --release -p lichen-air              # Tokyo
cargo run --release -p lichen-air -- maps/island.yaml
```

| From a town | Air | Map crust | Sun rosette | Old beard | Rain jelly | Lichens | Reading |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 0–2 km | 0.50 | 60% | 0% | 0% | 0% | 0.6 | dirty |
| 2–4 km | 0.38 | 96% | 0% | 0% | 0% | 1.0 | dirty |
| 4–8 km | 0.24 | 100% | 2% | 0% | 0% | 1.0 | dirty |
| 8–12 km | 0.12 | 100% | 65% | 1% | 0% | 1.7 | poor |
| 12–16 km | 0.06 | 100% | 95% | 19% | 2% | 2.2 | poor |
| 16–24 km | 0.02 | 100% | 100% | 82% | 46% | 3.3 | fair |
| over 24 km | 0.00 | 100% | 100% | 100% | 98% | 4.0 | clean |

The program also prints the map itself, a digit for each place. The towns of the Kantō plain stand so close that most of it reads 1 or 2, and the 4s are at its edges: the mountains in the west, the north-east, and the south of the Bōsō peninsula.

Two things had to be decided for this to work, and both are worth knowing. On a map a cell is a place a kilometre across, so cells of one thallus do not feed each other; with sharing left on, a rosette rooted in clean air keeps cells alive far into the dirty air. And the lichens are grown one at a time: together they crowd each other out (in clean air the beard took nearly everything), and the count then says more about who won than about the air. The towns' dirt is invented too: every town is as dirty as the next, whatever its size.

### L4. Dating a surface

A crust grows so slowly and so steadily that the widest one on a surface says how long the surface has been bare: a moraine, a rockfall, a gravestone. This is lichenometry. A growth curve is made from surfaces of known age, and other surfaces are read off it.

The widest Map crust on four surfaces of each known age, measured as the largest circle around its starting point that is all crust:

| Age in years | 15 | 30 | 45 | 60 | 75 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Widest crust, in cells | 1.0 | 4.9 | 14.6 | 25.4 | 45.5 |

After a slow start the widest crust gains about 1.3 cells a year. A surface that is in fact 50 years old, dated with that curve:

| The surface | Widest | Dated | Error |
| --- | ---: | ---: | ---: |
| The same as the known ones | 18.4 | 50 | 0 |
| Shadier rock | 4.4 | 28 | −22 |
| A sunnier, windier face | 41.0 | 72 | +22 |
| A drier sky, a third less rain | 9.5 | 37 | −13 |
| Other lichens growing there too | 0.0 | no crust to measure | |
| One thallus in fifty lost a year | 17.2 | 49 | −1 |
| A boulder a sixteenth the area | 9.0 | 36 | −14 |

The curve only holds for rock and weather like those it was made on: a different face of the same boulder is out by twenty years in fifty. A smaller surface dates younger because fewer spores land on it: the first crust starts later, and there are fewer to pick the widest from. These are the known weaknesses of the method (Innes, 1985; Loso & Doak, 2006; Armstrong & Bradwell, 2010).

The slow start is the model's own: a young crust has to earn every cell by itself. Real crusts also have a slow first phase, but the shape of this curve should not be read as theirs. Width is measured around the starting point because two crusts that touch grow together, and the area of the merged thallus says nothing about age.

### L5. Finding a partner

The fungus of a lichen can travel as a spore, light and far, but a spore is the fungus alone: where it lands it has to find the alga. A fragment carries both partners and falls close by. The traveller here is the Old beard, sent out one way or the other.

One thallus in the middle of open rock, and the share of the rock covered as the years go by:

| Travelling as | 10 y | 20 y | 30 y | 40 y | Thalli started |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fragments | 0% | 5% | 34% | 92% | 168 |
| Spores, no free partners | 0% | 5% | 38% | 99% | 1355 |
| Spores, 1 in 100 finds one | 0% | 5% | 47% | 100% | 1530 |
| Spores, 1 in 10 finds one | 0% | 7% | 91% | 100% | 1492 |

With no alga living free on the rock, a spore can only start beside a lichen that has the alga already, so spores then do little better than fragments. The difference shows when there is a gap to cross, 20 cells of bare ground with more rock beyond:

| Travelling as | Across in | Cover beyond, after 100 years |
| --- | --- | ---: |
| Fragments | never | 0% |
| Spores, no free partners | never | 0% |
| Spores, 1 in 100 finds a free partner | year 15 | 100% |
| Spores, none free, but crusts with the same alga across | year 11 | 18% |

In the last row the spore takes its alga from the crusts that live there, and then has to share the rock with them.

*In the field:* spores taking up algae again has been watched on leaves (Sanders & Lücking, 2002), a lichen that starts by taking the alga of another is described by Friedl (1987), and partners are not always kept even when they travel together (Wornik & Grube, 2010).

### L6. From rock to soil

This one joins the two engines. Lichens are among the first things to live on bare rock. They break it up, their dead add to it, and those with cyanobacteria fix nitrogen from the air (Chen, Blume & Beyer, 2000, review the weathering). What they leave is the first soil.

A boulder is given to the lichens for a number of years. Then its soil and nitrogen become the sugar and nitrogen of a mycelium world, a mycelium is planted in the middle, and nothing grows back:

| Lichens for | Food | Nitrogen | Most hyphae at once | Lived |
| --- | ---: | ---: | ---: | ---: |
| 0 years | 0.000 | 0.0000 | 87 | 1062 steps |
| 25 years | 0.001 | 0.0001 | 92 | 1219 steps |
| 50 years | 0.014 | 0.0024 | 201 | 2211 steps |
| 100 years | 0.127 | 0.0178 | 243 | 4652 steps |
| 200 years | 0.409 | 0.0434 | 227 | 11460 steps |
| 200 years, no cyanobacteria | 0.263 | 0.0000 | 257 | 3636 steps |

Food and nitrogen are what an average cell holds. On bare rock the mycelium lives about a thousand steps on the energy it was planted with, so that is the zero of the last column. Two centuries of lichens keep it alive ten times as long, and the same two centuries without the Rain jelly, the only one that fixes nitrogen, a third as long. That is less than on the boulder of 100 years, which has half the food: food without nitrogen does not go far.

How much soil a year of lichen makes, and how much food for a fungus a unit of that soil is, are both plain guesses (`weathering` in `Species`, `FOOD_IN_SOIL` in the idea). The order of the rows is the result, not the numbers in them.

### L7. Coming back to cleaner air

Sulphur dioxide had left the middle of London with very few lichens, and when the air was cleaned they began to come back (Rose & Hawksworth, 1981). Hawksworth & McManus (1989) went to 50 sites in north-west London in 1988 to see what had changed since 1980, while the sulphur dioxide of an average winter fell from about 130 μg m⁻³ to between 29 and 55. They found 49 species on trees and wood, 25 of them not recorded within 16 km of the centre in the twentieth century. The lichens had not come back in the order of the 1970 scale, though: species that stand a middling amount of sulphur dioxide had not reached central London, while more sensitive ones were already in its parks. They called this zone skipping, and put it down to how fast the air had cleared.

Here the four lichens settle a boulder for 150 years in clean air. Smoke then builds up, to 0.2 over 100 years and on to 0.8 over 30, more than any of them lives in, stays for 30 years and clears, while fragments and spores keep arriving from elsewhere. A lichen counts as there while it covers half a percent of the rock. For each one the program works out the most smoke it can live in somewhere on that rock, and notes the year the air was that clean again and the year the lichen was back. Means over 8 boulders:

```bash
cargo run --release -p lichen-recovery        # 8 boulders, about a minute
cargo run --release -p lichen-recovery -- 3
```

| Before the smoke cleared | Settled bare rock | Can live in smoke of | There on | Gone at smoke of |
| --- | ---: | ---: | ---: | ---: |
| Map crust | year 20 | 0.55 | 8 of 8 | 0.80 |
| Sun rosette | year 23 | 0.15 | 8 of 8 | 0.09 |
| Old beard | year 38 | 0.07 | 6 of 8 | 0.07 |
| Rain jelly | year 26 | 0.05 | 8 of 8 | 0.05 |

| The smoke clears over 10 years | Back on | Air fit again | Back | Late by |
| --- | ---: | ---: | ---: | ---: |
| Map crust | 8 of 8 | year 4 | year 19 | 16 years |
| Sun rosette | 8 of 8 | year 8 | year 39 | 30 years |
| Old beard | 7 of 8 | year 10 | year 81 | 71 years |
| Rain jelly | 8 of 8 | year 10 | year 34 | 24 years |

| The smoke clears over 150 years | Back on | Air fit again | Back | Late by |
| --- | ---: | ---: | ---: | ---: |
| Map crust | 8 of 8 | year 48 | year 93 | 45 years |
| Sun rosette | 6 of 8 | year 122 | year 169 | 48 years |
| Old beard | 0 of 8 | year 138 | never | |
| Rain jelly | 8 of 8 | year 140 | year 170 | 30 years |

Both things the survey found happen here. Every lichen is back long after the air would let it, since it has to arrive and then grow before it covers enough rock to be found. And the order is not that of the smoke they stand, which would be crust, rosette, beard, jelly. After the fast clearing it is crust, jelly, rosette, beard, and on 6 of the 8 boulders some lichen is back before one that stands more smoke than it does.

The model does not bear out the reason the paper gives. With the smoke clearing over 150 years the order is out of step on all 8 boulders, and the beard is not back on any of them in the 250 years watched. A beard is slow to return in any case, and in the decades it needs the crust takes the rock, which a beard cannot grow over (L2): on four of these boulders grown once more without the crust, the beard was back in strength on two. So here the order comes from how each lichen travels and grows and from who gets to the rock first, whether the air clears fast or slowly.

Only the title of the 1981 paper was read for this; what the survey found is from the abstract of the 1989 one.

### L8. Farms read from lichens

Smoke is not the only dirty air. Livestock farms give off ammonia, and lichens split over it: some, the nitrophytes, do well in it, and others, the acidophytes, go. Van Herk (1999) describes how the lichens on oaks are counted in the Netherlands to map ammonia: how many nitrophytes grow on them is a useful measure of it, as long as dust, climate, exposure, the age of the tree and other pollutants are kept in mind. At remote sites across Europe several acidophytes become less likely to be found from very little nitrogen in the rain upwards (van Herk, Mathijssen-Spiekman & de Zwart, 2003).

In the engine ammonia is a second thing in the air (`Surface::ammonia`, `Species::ammonia`). It adds to the photosynthesis of the Sun rosette, takes from that of the Old beard and the Rain jelly, and leaves the Map crust alone. A map file can have `farms:` on it. The four lichens are grown together on the land for 60 years, with the farms and without them, four times over each, and the land is counted in rings around the nearest farm: the share held by a lichen that ammonia feeds, and by one it harms. All of that is done twice, with the air of the towns clean and with their smoke in it.

```bash
cargo run --release -p lichen-farms                        # Tokyo, about a minute
cargo run --release -p lichen-farms -- maps/island.yaml
```

On the Tokyo map, with three farms:

| From a farm | Ammonia | Clean towns: fed, harmed | The same without farms | Smoking towns: fed, harmed | The same without farms |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0–2 km | 0.47 | 100%, 0% | 43%, 57% | 100%, 0% | 98%, 2% |
| 2–4 km | 0.33 | 100%, 0% | 45%, 55% | 100%, 0% | 91%, 7% |
| 4–8 km | 0.19 | 100%, 0% | 54%, 46% | 100%, 0% | 92%, 7% |
| 8–12 km | 0.10 | 100%, 0% | 51%, 49% | 97%, 0% | 89%, 4% |
| 12–16 km | 0.04 | 96%, 4% | 56%, 44% | 85%, 0% | 76%, 3% |
| 16–24 km | 0.01 | 79%, 21% | 49%, 51% | 69%, 2% | 65%, 3% |
| over 24 km | 0.00 | 44%, 55% | 43%, 56% | 45%, 17% | 44%, 17% |

While the towns keep their air clean, a farm can be read off the lichens: the rosette holds all the land for 12 km around it and the beard and the jelly none, where they share it about evenly without the farms. The program prints that as a map too, tenths of the land the rosette holds, and the farms stand in patches of 9s.

With the towns smoking there is little left to read. The farms of this map stand where the smoke has already taken the beard and the jelly, so the rosette has nearly all of that land with a farm or without one. Counted by distance from the nearest town instead, the same land shows it: within 8 km of a town neither kind lives, and from 8 to 16 km out the rosette holds 48% and then 85% of the land while the other two hold next to none. A survey that counted only nitrophytes would see a farm there. This is the other pollutant the paper warns of, and the reason every map is grown without its farms as well.

On `maps/island.yaml`, where the two farms stand further from the towns, the smoke hides less: within 8 km of a farm the rosette holds all the land with the farms and 65 to 76% of it without.

What the model leaves out is most of it: how ammonia acts on a lichen, which here is one number added to or taken from its photosynthesis, and the trees the real lichens grow on. The strength and reach of a farm are invented, like those of a town. Asahi, Hokota and Omitama on the Tokyo map are real farming districts; how much livestock they keep was not looked up.

---

## Adding a new idea

1. Copy an existing crate from `ideas/mycelium/` or `ideas/lichen/`.
2. Depend only on the engine it is about: `mycorust-mycelium` or `mycorust-lichen` (and `rand` if you need a seeded RNG, `rayon` if you run many simulations at once).
3. Add the member path to the root `Cargo.toml` workspace list.
4. Keep the interactive UI out of the experiment — if you need pictures, write SVG/CSV from core state, or drive the existing headless API.
5. Seed the RNG (`StdRng::seed_from_u64`) so a run can be repeated, and turn on `record_graph` when the question is about the network's shape rather than its living tips.
