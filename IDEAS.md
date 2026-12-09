# Ideas on the MycoRust engines

MycoRust is split so the **engines** can be reused without the interactive UI. There are three: one grows a mycelium, one lichens, and one follows an ant colony with a fungus in it.

```text
mycorust/
├── crates/world           # library the engines stand on: grid, seasons and weather, map files
├── crates/mycelium        # library: step, nutrients, graph, snapshots, metrics, transit scenarios
├── crates/lichen          # library: lichens on rock, a day at a time
├── crates/cordyceps       # library: an ant colony and the fungus that drives its foragers up a leaf
├── crates/mycorust        # interactive app (Macroquad UI + headless HTTP API)
├── web/                   # cute in-browser gardens (GitHub Pages)
├── ideas/mycelium/*       # experiments that only depend on the mycelium engine
├── ideas/lichen/*         # experiments on the lichen engine
└── ideas/cordyceps/*      # experiments on the cordyceps engine
```

The mycelium ideas come first; the [lichen experiments](#lichen-experiments) and the [cordyceps experiments](#cordyceps-experiments) have sections of their own further down.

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

## Cordyceps experiments

The cordyceps engine (`mycorust-cordyceps`) is the third organism in the repo, and the first that is not only a fungus: it follows an ant colony with a fungus in it. Cordyceps is the everyday name. The fungus of the "zombie ants" is *Ophiocordyceps unilateralis* and its relatives, which Sung et al. (2007) returned to the genus *Ophiocordyceps* that Petch had named in 1931.

A `Forest` is a `Floor` (a square of forest floor in cells of 25 cm, with thickets, a nest and a few trees with food), a `Colony` (the workers in the nest as a number, the foragers one by one) and a `Climate`. A day is 72 steps, and a forager walks one cell in a step: out along a trail if there is one, home in a straight line, leaving a trail of her own when she carries food. A forager that crosses a cell with spores on it may catch one. About three weeks later, on the morning of her last day, the fungus drives her off her way, and at noon she bites a leaf and dies. A stalk grows out of her in two weeks of damp air, and for eight months it sheds spores on the ground below on damp nights. A dead ant can also be lost (near the ground, within a day or two), dry out (high up) or be taken by another fungus, and that ends the one inside her.

```rust
use mycorust_cordyceps::{Config, Floor, Forest};

let mut forest = Forest::new(Config::default(), Floor::forest(96, &mut rng));
forest.live_days(365, &mut rng);
let (x, y) = forest.busiest();
forest.hang(x, y); // a dead ant with a ripe stalk over the busiest trail
forest.live_days(5 * 365, &mut rng);
let census = forest.census();
println!("{} foragers with the fungus, {} ripe stalks", census.infected, census.fruiting);
```

| Piece | What it is for |
| --- | --- |
| `Forest` / `Config` | The colony, the dead and the spores on a floor: `step` (one of the 72 in a day), `live_days`, `hang` (a dead ant with a ripe stalk), `infect` (a spore from elsewhere), `busiest`, `humidity`, `census`, the running `tally`, and the grids `trail` and `spores`. The config holds the strain, the climate, the colony's numbers, spores arriving from elsewhere and the other fungus |
| `Floor` | The ground: `plain`, `forest`, the grid `damp`, the nest and the food |
| `Strain` | The numbers the fungus lives by: days in the ant, whether it drives her off, how far she walks, how high she bites, how long and how much a ripe stalk sheds |
| `Colony` / `Ant` / `Task` | The workers, the stores and every forager with what she is doing |
| `Cadaver` / `Stage` | Every dead ant still hanging: growing, ripe, spent, taken by another fungus, dried |
| `Climate` / `Day` | Rainy days a year, how damp the air is without rain, and how much of a dry season there is |

| # | Idea | Crate | What it runs |
| --- | --- | --- | --- |
| C1 | Where the dead end up | `cordyceps-graveyards` | Twenty years of dead ants put on a map of the floor: how close together they die, and how near the trails and the nest |
| C2 | Why not die at home | `cordyceps-home` | A fungus that lets the ant die where she is, one that leaves her on the ground and one that has her bite a leaf; then how far she walks first |
| C3 | The height of the bite | `cordyceps-height` | The same fungus at ten heights from the ground to the canopy |
| C4 | Chronic, not epidemic | `cordyceps-chronic` | Twelve colonies with the fungus for twenty years, month by month; then the same spores shed over one month, three or eight |
| C5 | A parasite of the parasite | `cordyceps-hyper` | The other fungus that grows over the dead, from none to four times as much, and without the rule that it finds crowded ones sooner |

```bash
cargo run --release -p cordyceps-graveyards   # ten seconds; the others about a minute each
make cordyceps-ideas                          # all five
cargo run --release -p mycorust-cordyceps --example garden   # a colony's counts, quarter by quarter
make run-cordyceps                            # a colony to watch, in a window
```

Read these with more care than the others. The numbers were chosen by hand so that the fungus comes back to a colony year after year without emptying it, and nothing is fitted. Three things that look like results are rules: a dead ant on the ground is lost within a day or two, one in the canopy dries out, and nothing grows from one that dies in the nest. They are taken from what happened in the field when dead ants were moved (Andersen et al., 2009; Loreto et al., 2014), and the experiments say so where they lean on them. One rule comes from no paper at all, the crowding in C5. Every figure given as "in the field" below was checked against the full text of the paper it is from; the references are in [`web/how-it-works.html`](web/how-it-works.html).

### C1. Where the dead end up

In a forest in southern Thailand, Pontoppidan et al. (2009) searched every leaf up to 2 m over 1,360 m² and found 2,243 ants killed by the fungus. They were not spread evenly. Inside the graveyards there were 4.4 dead ants to the square metre on average in one year and 4.3 in the next, and up to 26; outside them 0.8 and 2.4. A graveyard was at least 20 to 30 m across and stayed where it was from one year to the next, while the dense patches inside it, 3 to 6 m across, moved.

Here a colony lives with the fungus for 20 years on 24 m by 24 m of floor, and every ant that dies on a leaf is put on a map, a square metre to a mark:

```bash
cargo run --release -p cordyceps-graveyards
```

| Forest | Died in 20 years | Square metres nobody died over | Most over one square metre | Half of them died over | Most hanging at once | To the square metre | Over the fullest one |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 751 | 54% | 18 | 6.6% of the floor | 201 | 0.35 | 6 |
| 2 | 377 | 67% | 9 | 7.1% | 71 | 0.12 | 4 |
| 3 | 1285 | 34% | 24 | 8.3% | 153 | 0.27 | 5 |
| 4 | 158 | 82% | 6 | 5.0% | 73 | 0.13 | 4 |
| 5 | 1231 | 38% | 25 | 9.0% | 219 | 0.38 | 6 |
| 6 | 1329 | 34% | 23 | 8.7% | 283 | 0.49 | 10 |
| 7 | 634 | 55% | 17 | 6.9% | 104 | 0.18 | 4 |
| 8 | 127 | 84% | 5 | 5.6% | 51 | 0.09 | 3 |

| | To the nearest trail | To the nest |
| --- | ---: | ---: |
| An ant that died | 2.1 m | 5.2 m |
| Anywhere on the floor | 4.7 m | 9.2 m |

The first forest (`N` the nest, `T` a tree with food, a number the ants that died over that square metre, `#` ten or more):

```text
  . . . . . . . . . 1 . 1 2 . . . . . . . 1 . . 1
  . . 1 . . 2 . 1 . . 1 1 . . 2 1 1 1 . 1 2 . 1 .
  1 . . . . 1 . 1 . . . 2 . . . 2 1 . . 1 . 1 . .
  . . . . . . 1 1 . 1 3 2 1 . 2 1 1 . . 1 1 2 . .
  . . . . . . . . 1 . 1 . 1 . 2 1 . . . 1 1 . . .
  . 1 . 1 . . . 1 1 2 . . 1 . 1 5 . 1 . . . . . 1
  . . . 1 . 1 1 2 1 4 . . 1 4 1 2 1 2 1 . . 1 . .
  1 . . . . . 1 . 4 T 2 3 1 . 3 2 3 2 1 . . . . 1
  2 . . 1 1 . 1 4 . 3 2 4 2 4 3 1 3 T . 1 1 . . .
  . . . . . 1 2 3 3 8 9 # # 9 7 2 2 2 3 2 . . . .
  . . . . 4 1 . . 5 # 9 7 9 9 # 2 . 2 . . . 1 . .
  1 1 . 1 1 1 . . 2 # 6 5 8 # # 9 6 2 . . 1 2 . .
  . . 1 . . . . 2 1 # # 3 N 7 5 # 6 3 1 . . 2 3 .
  1 . 1 . 2 1 . . 1 6 # # # # # 3 1 . 2 1 2 . . 2
  . . . . 1 . 1 1 2 5 9 # # 8 6 T 2 1 1 . 1 . 1 .
  . . . 1 . 2 . 1 1 2 4 6 3 6 3 1 1 . 1 1 2 . . .
  . . . . . . . 1 . 3 3 1 . 3 2 4 1 . 2 . 1 . 1 .
  . . . . . 1 . . T . 3 2 . . . . 1 . 1 1 1 . 1 .
  . 1 . . . 1 . 1 2 1 1 . 2 2 . . 1 1 1 . . . . 1
  . . . . . . . 1 . 1 1 . . . . . 1 . . . . . . 1
  . . . . . . . . . 1 . . . . . . . . . . . . . 1
  . . . . . 1 1 . 1 . . . . . . . . . 1 . 1 1 . .
  . . . . . 1 . . . 1 1 . . 2 . 1 . 2 . . . . 1 .
  1 . . . . . . . 1 . . 1 2 1 . . . . . . . 1 . 1
```

The dead do end up together, though no rule says where: half of them die over a twentieth to a tenth of the floor, and a third to four fifths of the floor never sees one. The graveyard of the model is a ring a few metres from the nest. A forager spends much of her day in the nest, so that is where the morning of her last day most often finds her, and all the trails run together there, so that is where the next ant walks under her. Around all 17 nests of the Brazilian study there were dead ants on the leaves within a metre (Loreto et al., 2014), which is what happens here. It is not the Thai graveyard, whose ants nest 20 to 25 m up in the canopy and whose trails on the ground go back up after 3 to 5 m.

The model's graveyards are also far thinner. The most that ever hung at once was half a dead ant to the square metre of floor and ten over the fullest one. The colony is one nest of 500 ants, and nothing was done to make the numbers meet.

### C2. Why not die at home

Killing the ant is not enough for this fungus. In the field, dead ants put on the forest floor were gone within a day (14 of 16) and the other two never grew a normal stalk (Andersen et al., 2009), and of 28 fresh ones kept in nest material for ten days, with ants or without, none grew a stalk at all (Loreto et al., 2014). Those two findings are rules of the engine, so the first table only adds them up. The fungus is given to 40 foragers of a colony, once, and nothing arrives from elsewhere afterwards. Means of 16 forests:

```bash
cargo run --release -p cordyceps-home
```

| The fungus | Died at home | On the ground | On a leaf | Ripe stalks | Caught it in the year after | Still there after 10 years | Dead in 10 years |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Lets her die where she is | 6.2 | 22.8 | 0 | 0 | 0 | 0 of 16 | 29 |
| Drives her off, and leaves her on the ground | 0 | 28.7 | 0 | 0 | 0 | 0 of 16 | 29 |
| Has her bite a leaf | 0 | 0 | 28.4 | 13.2 | 138.6 | 1 of 16 | 457 |

About 12 of the 40 die of something else first. A fungus that only kills goes no further than the ants it was given to: one in five of them dies in the nest, and the rest are on the ground. Driving her away from the others without lifting her changes nothing. On a leaf, about half the dead get a ripe stalk, and those infect over a hundred ants in the next year.

The second table is not decided by a rule. Infected ants in Thailand walked alone, crossed twice the leaves a healthy ant does, and all bit within 3 m of where they were first seen (Hughes et al., 2011). The engine has her walk 3 m. Tried at other distances:

| She walks | On a leaf | Ripe stalks | Caught it in the year after | Still there after 10 years | Dead in 10 years |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 m | 27.8 | 12.5 | 223.2 | 2 of 16 | 462 |
| 1.5 m | 29.6 | 13.2 | 140.0 | 0 of 16 | 251 |
| 3 m | 28.4 | 13.2 | 138.6 | 1 of 16 | 457 |
| 6 m | 29.2 | 15.8 | 128.9 | 1 of 16 | 337 |
| 9 m | 28.8 | 14.1 | 99.1 | 0 of 16 | 236 |

The model does not explain the walk. An ant that bites where she stands hangs over the trail she was on and infects the most, and from 1.5 m out it matters little how far she went. The last column differs more between forests than between rows. Whatever the walk is for in a real forest, it is not among these rules.

One more thing shows in both tables and is taken up in C4: with nothing arriving from elsewhere, the fungus is gone from nearly every forest within ten years.

### C3. The height of the bite

The ants of the Thai forest hung 25.20 ± 2.46 cm above the ground (51 ants; Andersen et al., 2009), on the underside of a leaf, and the other survey found none above 2 m. Moved up to 15 m in the canopy, seven dead ants stayed where they were put and none grew a normal stalk. Here the fungus bites at ten heights; the rest is as in C2. Means of 8 forests:

```bash
cargo run --release -p cordyceps-height
```

| Height | Killed by the fungus | Lost | Dried | Still growing | Ripe | Caught it in the year after | Lasted | Dead in 10 years |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 m | 27.9 | 27.6 | 0 | 0 | 0 | 0 | 0.2 years | 28 |
| 0.05 m | 27.4 | 25.8 | 0 | 0 | 0.2 | 0.1 | 0.2 years | 27 |
| 0.1 m | 28.0 | 22.8 | 0 | 0.4 | 4.2 | 2.6 | 0.3 years | 30 |
| 0.25 m | 27.5 | 4.9 | 0 | 3.5 | 14.5 | 137.1 | 6.1 years | 634 |
| 0.5 m | 27.9 | 3.4 | 0 | 3.8 | 13.8 | 170.4 | 5.9 years | 604 |
| 1 m | 27.8 | 3.6 | 0.6 | 3.2 | 14.4 | 164.8 | 7.6 years | 708 |
| 2 m | 27.4 | 3.0 | 2.9 | 2.2 | 13.4 | 138.2 | 5.0 years | 468 |
| 5 m | 27.4 | 3.4 | 3.9 | 3.2 | 10.1 | 67.4 | 3.0 years | 162 |
| 10 m | 27.2 | 2.9 | 7.9 | 4.6 | 3.5 | 20.9 | 1.1 years | 44 |
| 15 m | 27.2 | 3.0 | 13.8 | 2.8 | 0 | 0.5 | 0.5 years | 28 |

Lost, dried, still growing and ripe are what had become of the first dead eight weeks on; the rest had been taken by another fungus.

Both ends are put in by hand: near the ground a dead ant is lost, and the air gets drier with every metre. What the model adds is the middle, and it is flat. From a hand above the ground to 2 m, about half the dead get a ripe stalk and the fungus does equally well, within what 8 forests can tell apart. Higher up the spores fall wider and thinner, but the ants cross more of the ground they fall on, and the two cancel. So the model gives a floor and a ceiling and no reason for 25 cm over 1 m. In the Thai forest the air was damper and cooler in the lowest metre than from 5 m up, and a second, rarer host hung at 78 cm; a finer rule for the air near the ground would be the place to look.

### C4. Chronic, not epidemic

Loreto et al. (2014) followed four colonies of the Brazilian host for twenty months. In the six months from December 2010 to May 2011 they found 347 newly dead ants, 14.5 a month to a colony, and only once did one colony have none. No colony died, and none got rid of the fungus. The paper calls it a chronic infection: the fungus stays outside the nest, takes a few foragers at a time, and always has more to take.

Twelve colonies with the default fungus for 20 years:

```bash
cargo run --release -p cordyceps-chronic
```

| | |
| --- | ---: |
| Colonies that died | 0 of 12 |
| The fewest ants a colony ever had | 488 of the 500 its nest holds |
| The most foragers with the fungus at once | 42% |
| Dead in a month, to a colony | 2.6 |
| Months with a dead ant | 45% |
| The longest a colony went without one | 22 months, on average |

| Month | Jan | Feb | Mar | Apr | May | Jun | Jul | Aug | Sep | Oct | Nov | Dec |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Dead in an average year | 2.1 | 1.8 | 2.1 | 2.0 | 2.3 | 2.6 | 2.8 | 3.3 | 3.0 | 3.4 | 2.9 | 2.6 |

Half of the picture holds. No colony dies or comes near it: only foragers meet the fungus, a forager does not live long anyway, and the queen makes up the loss. That much is close to a rule, since the nest is given room for 500 ants and eggs to fill it.

The other half does not. The fungus here is not a steady loss. It comes in waves: more than half the months have no dead ant, a colony goes almost two years without one at some point, and at the height of a wave two foragers in five carry it. The wet season of the model peaks in mid-July, and the dead follow it by a month or two, far more weakly than in the field, where December had 146 new dead and March 12. And as C2 showed, the fungus does not hold on in one colony by itself. It is there year after year because two spores a year arrive from elsewhere.

What the slowness is for shows when every ripe stalk sheds the same spores over a shorter time:

| Shed over | Dead a year | Months with a dead ant | Longest without | Fewest ants | Lasts alone |
| --- | ---: | ---: | ---: | ---: | ---: |
| 30 days | 81 | 42% | 25 months | 475 | 1.5 years |
| 90 days | 74 | 51% | 21 months | 483 | 2.1 years |
| 240 days | 31 | 45% | 22 months | 488 | 4.9 years |

"Lasts alone" is how long the fungus stays in a colony it is given to once, with nothing arriving afterwards, of 10 years at most. A fungus that sheds everything in a month kills more than twice as many ants and is gone three times as soon: it runs through the foragers, crowds its own dead together, and the other fungus takes them (C5). Andersen et al. (2012) argue from the life of the fungus and from their model that a stalk sheds in many small bouts over a long time; they did not measure for how long, and the eight months here are a choice.

### C5. A parasite of the parasite

Of 432 dead ants in five Brazilian graveyards, Andersen et al. (2012) found 55.4% overgrown by other fungi and only 6.5% with a ripe stalk, and none of 15 ripe ones they watched in the field let go of a spore. Their model of the counts has 1.42 new dead ants for every one that gets ripe. In Thailand, 30 of 31 dead ants followed for eighteen months ended up overgrown.

In the engine a dead ant is taken with a small chance every day, a tenth of it once the stalk is ripe (the paper's model has 0.55 against 0.057 for the two stages). Here that chance is turned down and up. Means of 8 forests over 20 years, with the dead that hang counted once a month:

```bash
cargo run --release -p cordyceps-hyper
```

| The other fungus | Dead a year | Fewest ants | Taken in the end | Hanging: growing | Ripe | Spent | Taken | Dried |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| None | 732 | 442 | 0% | 21% | 48% | 31% | 0% | 0% |
| A quarter | 266 | 484 | 42% | 10% | 21% | 11% | 58% | 0% |
| Half | 139 | 486 | 50% | 9% | 17% | 8% | 66% | 0% |
| As usual | 37 | 488 | 56% | 8% | 14% | 7% | 71% | 0% |
| Twice | 15 | 488 | 63% | 6% | 11% | 5% | 77% | 0% |
| Four times | 5 | 489 | 79% | 4% | 6% | 2% | 87% | 0% |
| As usual, blind to crowds | 479 | 454 | 32% | 11% | 27% | 15% | 47% | 0% |
| In the field | | | | 25% | 6.5% | | 55% | 13% |

The field row is the Brazilian count: fresh or with a stalk growing, with a ripe stalk, overgrown, and damaged with nothing growing.

Nothing else in the model holds the ant fungus down as much. Without the other fungus it kills twenty times as many ants, 732 a year from a nest of 500, and the colony still lives. With four times the usual it is hardly there. At the usual setting the dead that hang look roughly like the Brazilian count, most of them overgrown and few ripe, with too many ripe ones and none dried.

The last row but one is the warning. "Blind to crowds" takes out the rule that another fungus finds a dead ant sooner the more dead hang around her, and the ant fungus then kills thirteen times as many. That rule is a guess of this model. No paper read for it says it, and the balance the other experiments show rests on it.

---

## Adding a new idea

1. Copy an existing crate from `ideas/mycelium/`, `ideas/lichen/` or `ideas/cordyceps/`.
2. Depend only on the engine it is about: `mycorust-mycelium`, `mycorust-lichen` or `mycorust-cordyceps` (and `rand` if you need a seeded RNG, `rayon` if you run many simulations at once).
3. Add the member path to the root `Cargo.toml` workspace list.
4. Keep the interactive UI out of the experiment — if you need pictures, write SVG/CSV from core state, or drive the existing headless API.
5. Seed the RNG (`StdRng::seed_from_u64`) so a run can be repeated, and turn on `record_graph` when the question is about the network's shape rather than its living tips.
