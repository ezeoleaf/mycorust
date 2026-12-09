## MycoRust — Mycelium Growth Simulation

A mycelium/hyphae growth simulation in Rust. Hyphae follow nutrient gradients, branch, form connections (anastomosis), avoid collisions, and leave fading trails. Features advanced network intelligence, weather simulation, adaptive growth, and memory systems.

The growth engine lives in **`mycorust-mycelium`**. The interactive UI and HTTP API live in **`mycorust`**. **`mycorust-wasm`** wraps the engines for the browser. Experiments that reuse the engine (climate stress, routing, generative art, evolution, …) live in **`ideas/mycelium/`** — see [IDEAS.md](IDEAS.md).

A second engine, **`mycorust-lichen`**, grows [lichens](#lichens) on rock: slow crusts, leafy rosettes, beards and jelly lichens that live by the shower, compete for the rock, die in dirty air, and come back, late, when it clears. Its experiments live in **`ideas/lichen/`**.

A third, **`mycorust-cordyceps`**, follows an ant colony with [cordyceps](#cordyceps) in it: foragers catch the fungus under the dead ants that hang beside their trails, and weeks later leave the trail and bite into a leaf. Its experiments live in **`ideas/cordyceps/`**. The engines stand on **`mycorust-world`**: the grid, the seasons and weather, and the map files.

**Three ways to play:**
- **UI Mode**: Interactive visualization using Macroquad (default)
- **Headless Mode**: HTTP API server for integration with custom visualization tools
- **Web gardens**: three cute in-browser gardens in [`web/`](web/), one for the mycelium, one for the lichens and one for the cordyceps, running the same engines as WebAssembly (GitHub Pages via Actions)

The site opens on a page about the project ([`web/index.html`](web/index.html)) that leads to the three gardens. [`web/how-it-works.html`](web/how-it-works.html), published next to them, walks through the three engines, the transit scenarios, the tools in this repo, and the papers behind them.

### Web gardens

```bash
rustup target add wasm32-unknown-unknown   # once
make web                                   # builds web/mycorust.wasm
cd web
python3 -m http.server 8765
```

Open http://localhost:8765 and pick a garden:

- **The mycelium garden** (`mycelium.html`) — a spore lands and the mycelium starts growing. Tap to feed it crumbs.
- **The lichen garden** (`lichen.html`) — four lichens settle a bare boulder, ten years a second. Tap to sow fragments, to let smoke rise or to set down a farm, tap those again to take them away, and make it rain more or less.
- **The cordyceps garden** (`cordyceps.html`) — an ant colony forages on a forest floor with a fungus living off it. Tap to hang a dead ant or to put food down, tap food to take it away, and make it rain more or less.

Add `?seed=42` to any of them to grow the same garden again. Pushing to `main` builds the engines and deploys the site with `.github/workflows/pages.yml` once Pages is set to **GitHub Actions**. See [`web/README.md`](web/README.md).

### Prerequisites

- Rust toolchain (stable) — install via `https://rustup.rs`

### Run

#### UI Mode (Default)
```bash
cargo run -p mycorust
# or for better performance
cargo run --release -p mycorust
```

Useful flags (after `--`):

| Flag | Meaning |
|------|---------|
| `-c, --config <FILE>` | Load a YAML configuration instead of `config.yaml` / the defaults |
| `--seed <N>` | Seed the random generator, so the same seed and config grow the same colony |
| `--load <FILE>` | Continue from a snapshot saved with **F5** or `GET /snapshot` (not together with `--config`) |
| `--warmup <STEPS>` | Run this many steps before the window opens / the server starts |
| `--screenshot-after <FRAMES>` | UI only: save a screenshot after this many frames and exit |
| `--scenario <MAP>` | UI only: grow a transport network between the towns of a map instead of the usual simulation. `MAP` is a built-in map (`tokyo`), a map file, or a picture of a map |
| `--lichen [MAP]` | UI only: grow lichens instead of a mycelium, on a boulder or, with `MAP`, on the land of a map (see [Lichens](#lichens)). `--warmup` then counts days |
| `--cordyceps` | UI only: watch an ant colony with cordyceps in it instead of a mycelium (see [Cordyceps](#cordyceps)). `--warmup` then counts days |
| `--map-size <CELLS>` | With `--scenario` or `--lichen` and a picture: cells along the picture's longer side (default 200) |
| `--save-map <FILE>` | With `--scenario`: write the map to a map file and exit |

```bash
cargo run --release -p mycorust -- --seed 42 --warmup 2000
```

#### Tokyo Rail Scenario
```bash
cargo run --release -p mycorust -- --scenario tokyo
# or
make run-tokyo
```

A take on the experiment of Tero et al., *Rules for Biologically Inspired Adaptive Network Design* (Science, 2010). There a slime mould (*Physarum polycephalum* — not a fungus) was given oat flakes laid out like the towns around Tokyo, and joined them with a network much like the region's railways in cost, efficiency, and fault tolerance. Here the mycelium stands in for the slime mould.

A run has two phases:

1. **Exploring** — hyphae start on Tokyo and forage across the Kantō plain. The sea and Lake Kasumigaura are obstacles, the mountains are bright light that slows growth, and every town is a patch of food that is never eaten bare. This is the ordinary engine with weather, zones, and fruiting switched off.
2. **Thinning** — everything the mycelium explored becomes a mesh of tubes, and the paper's tube model runs on it: each round pushes a flow between two random towns, tubes that carry flow thicken, the rest wither and are removed. The network has settled once nothing has been removed for 400 rounds.

The side panel sets the result beside two references, using the paper's measures:

| Column | Meaning |
|--------|---------|
| `km`, `cost` | Total length of the network, in km and in multiples of the shortest tree |
| `trip`, `x` | Mean distance between two towns over the network, in km and against the shortest tree |
| `safe` | Fault tolerance: the chance that one broken link (a link being as likely to break as it is long) leaves every town connected |

- **Railways** — today's lines between the 36 towns, simplified to 58 straight links.
- **Shortest tree** — the minimum spanning tree of the towns: the cheapest network there could be, and one where any break cuts a town off.

With the default flow, seeds 1 to 8 settle at 1.3–1.6 times the length of the shortest tree with a fault tolerance of 0.6–0.9, against 2.2 and 0.94 for the simplified railways. The flow is the knob the paper turns: less of it leaves little more than a tree, more of it keeps the spare routes open (and costs more).

| Key | Action |
|-----|--------|
| **SPACE** | Pause/Resume |
| **Enter** | Stop exploring and thin now; while thinning or settled, thin again from what was explored |
| **Up / Down** | More / less flow (restarts the thinning) |
| **Shift+Left / Shift+Right** | Slower / faster |
| **1** | Show the railways |
| **2** | Show the shortest tree |
| **H** | Show the mycelium's trails |
| **L** | Show the town names |
| **R** | New run |
| **P** | Take screenshot |

`--seed`, `--warmup`, and `--screenshot-after` work here too. Warmup counts exploring steps and then rounds of thinning, so a large value opens the window on the settled network:

```bash
cargo run --release -p mycorust -- --scenario tokyo --seed 1 --warmup 100000
```

The same run without a window, as a table: `cargo run -p mycorust-infrastructure --release -- tokyo [seed] [flow]`. From code it is `mycorust_mycelium::transit` (`Scenario::tokyo()`, `TransitRun`, `TransitNetwork::measures()`). The map itself is [`maps/tokyo.yaml`](maps/tokyo.yaml).

**What is approximate:** the map is drawn by hand. The coast is a few dozen straight lines, the mountains are round hills, the towns are a list of 36 cities rather than the paper's food sources, and the railway graph is a simplified reading of today's network. Flow is pushed between towns picked evenly, so Tokyo counts no more than Chichibu. Treat the numbers as a sketch of the paper's comparison, not a reproduction of it.

#### Your Own Map
```bash
cargo run --release -p mycorust -- --scenario maps/island.png    # a picture of a map
cargo run --release -p mycorust -- --scenario maps/island.yaml   # a map file
# or
make run-map MAP=maps/island.png
```

The Tokyo map is a file like any other ([`maps/tokyo.yaml`](maps/tokyo.yaml)), and the same run works on a map of your own. There are two ways to make one:

- **Paint it.** In a picture, blue is water, a red dot is a town (the largest dot is where the mycelium starts), green and light colours are level ground, and anything else is high ground, the higher the darker. Colours are read by what they look like, so a screenshot of a map with red dots painted on it works too. [`maps/island.png`](maps/island.png) is an example.
- **Write it.** A map file is YAML: the towns, optional rail links to compare with, optional farms for the lichens, and the terrain either cell by cell (rows of `~`, `.`, `1`–`9`, `^`) or as shapes in degrees (a coastline, lakes, round hills), which is how Tokyo is drawn.

A picture has no names in it, so its towns are numbered. `--save-map` turns the picture into a map file to name them in, add railways, and set the scale:

```bash
cargo run --release -p mycorust -- --scenario my-map.png --save-map my-map.yaml
```

Without railways the panel compares the mycelium with the shortest tree only. Map files also run without a window: `cargo run -p mycorust-infrastructure --release -- maps/island.yaml [seed] [flow]`. [`maps/README.md`](maps/README.md) describes the format, the colours, and what a map does to the mycelium; from code it is `Scenario::from_file`, `Scenario::from_yaml` and `Scenario::to_yaml`.

#### Lichens
```bash
cargo run --release -p mycorust -- --lichen                    # a boulder
cargo run --release -p mycorust -- --lichen tokyo              # the land of a map
cargo run --release -p mycorust -- --lichen maps/island.png
# or
make run-lichen
make run-lichen-map MAP=tokyo
```

A lichen is a fungus that keeps an alga or a cyanobacterium inside it and lives on what that partner makes from light. It cannot hold water, so it is alive only while it is wet: rain or dew switches it on, drying switches it off, and it grows at its edge, slowly. The lichen engine (`crates/lichen`) keeps that much:

- **A step is a day.** The sky deals out showers and dewy nights. On a wet day every cell of lichen earns carbon while it is damp and lit, burns some for as long as it is wet, and pays again each time rain wakes it from dry. How long it stays wet depends on the rock under it: open rock dries fast, cracks and hollows hold water.
- **Growth is at the edge.** Cells of one thallus pass savings to their neighbours, and a cell that has saved the price of a cell takes the bare rock beside it. A cell deep in debt dies and leaves a little soil.
- **Lichens meet.** Two thalli of one kind grow together into one. Two of different kinds either stop at a line neither crosses, or one grows over the other.
- **They travel.** A grown thallus sends out fragments, which fall close by with both partners in them, or spores, which go anywhere but have to find the partner where they land. A few arrive from elsewhere each year.
- **Dirty air** comes in two kinds. Smoke takes away photosynthesis, at a different level for each lichen. Ammonia, the air around a livestock farm, adds to the photosynthesis of some lichens and takes from that of others.

Four invented lichens come with it, one for each way of living the engine tells apart:

| Lichen | Shape and partner | How it lives |
|--------|-------------------|--------------|
| Map crust | A crust with a green alga, travelling as spores | Slow, asks for little, and stands sun, drought and dirty air |
| Sun rosette | Leafy, with a green alga, travelling as fragments | The quickest on rock that holds water, the readiest to grow over a neighbour, and the one that ammonia feeds |
| Old beard | A small beard with a green alga, travelling as fragments | Lives on dew more than on rain, on open rock, and dies in dirty air, smoke and ammonia alike |
| Rain jelly | A jelly lichen with a cyanobacterium, travelling as fragments | At home in the shade and in long rain, sleeps through dew, and leaves nitrogen behind. Dirty air of either kind kills it first |

On a **boulder** the window shows one side in the sun and one in the shade, smooth rock and rough, and cracks that stay wet, and each lichen ends up where it does best. On a **map** the water is left out, every town leaves smoke in the air around it and every farm ammonia, so the crust is alone near the towns, the others appear with distance, and around a farm the rosette is the one that gains. A cell there stands for a place and not a patch of rock, so cells do not feed each other: read where each lichen lives, not how fast it grew.

| Key | Action |
|-----|--------|
| Space | Pause |
| Up / Down | More / fewer showers a year |
| Shift+Right / Shift+Left | Faster / slower (about ten years a second at normal speed) |
| S | Losses on and off: now and then a whole thallus is scraped off by rockfall or a snail |
| A | On a map: the smoke of the towns off and on. The lichens stay as they are, and come back in their own time |
| F | On a map: the ammonia of the farms off and on |
| 1–5 | What is drawn under the lichens: the rock, light and wind, the water the rock holds, smoke (red) and ammonia (green), soil |
| H | Hide or show the lichens |
| L | Names of the towns and farms, on a map |
| R | Bare rock again: a new boulder, or the same map |
| P | Screenshot |

The panel counts, for each lichen, the share of the rock it covers, its thalli, and the width of its largest, and the soil and nitrogen the lichens have made. `--seed` and `--warmup` work as elsewhere, with a warm-up counted in days (`--warmup 36500` opens the window on a boulder a hundred years old).

Eight experiments use the engine without a window: what the timing of rain does to a lichen, who wins where two meet, an air-quality map read from which lichens live where, dating a surface by its largest crust, how a spore finds its partner, a mycelium moving into the soil lichens made of bare rock, lichens coming back when the smoke clears, and the farms of a map read from the lichens around them. Run them with `cargo run --release -p lichen-wetdry` (`-territory`, `-air`, `-dating`, `-partners`, `-soil`, `-recovery`, `-farms`), or all of them with `make lichen-ideas`; [IDEAS.md](IDEAS.md#lichen-experiments) has what each one found. From code it is `mycorust_lichen` (`Community`, `Config`, `Surface`, `Climate`, `Species`).

**What is approximate:** everything. The four lichens are invented and are not real species. Their numbers were chosen by hand so that the growth forms keep the order they have in the field (crusts slow and tough, leafy lichens quick and thirsty, cyanobacterial lichens needing liquid water), and nothing is fitted to measurements. A cell has no fixed size and a year of growth is not calibrated to millimetres. Read it as a toy model to experiment with, as with the mycelium.

#### Cordyceps

A third engine follows an ant colony with a fungus in it: the one known as cordyceps, which grows inside a forager, takes her off the trail on her last morning, has her bite into a leaf, and grows a stalk out of her head that sheds spores on the ants that walk below. (The fungus of the "zombie ants" is *Ophiocordyceps unilateralis* and its relatives. Cordyceps is the everyday name, and the one used here.)

```bash
cargo run --release -p mycorust -- --cordyceps                # the window
# or
make run-cordyceps

# A colony's counts, quarter by quarter, for ten years, without a window
cargo run --release -p mycorust-cordyceps --example garden

# The five experiments, one after the other (about four minutes)
make cordyceps-ideas
```

The floor is a square of forest seen from above, in cells of 25 cm, with thickets where the air stays damp, a nest in the middle and a few trees with food. Most of the colony is a number, the workers in the nest; the foragers are followed one by one, 72 steps to the day.

- **The colony** forages along trails that fade, eats what is carried home, raises workers while there is food and room, and keeps a fifth of its ants outside.
- **Catching it.** Spores lie on the ground under a ripe stalk for a few days. A forager that crosses them may catch one. Nothing passes from ant to ant.
- **The last day.** About three weeks later she wanders off for 3 m, and at noon bites the underside of a leaf 25 cm up and dies there.
- **The stalk** needs two weeks of damp air to grow, and then sheds a few spores on every damp night for eight months.
- **Most of the dead shed nothing.** An ant that dies in the nest is carried out and nothing grows from her. On the ground she is gone in a day or two. High up the air is too dry. And another fungus grows over the dead, the sooner the more of them hang close together.

The window opens on a colony that has foraged for 40 days, with five dead ants with ripe stalks hung beside its busiest trails, as the web garden (`cordyceps.html`) does. Foragers are pale dots, yellow on their way home with food and red with the fungus in them; one that has left the trail to bite is larger, with a ring. A dead ant is a diamond while the fungus in her is alive, orange with the stalk growing and pale yellow with a ripe one, and a small square after: pale blue if another fungus has grown over her, grey if she is spent or dried out. Spores on the ground are a violet haze.

| Key | Action |
|-----|--------|
| Space | Pause |
| Up / Down | More / fewer rainy days a year, from 40 to 330 |
| Shift+Right / Shift+Left | Faster / slower (about four days a second at normal speed) |
| 1–4 | What is drawn under the ants: the forest floor, how damp the undergrowth keeps the air, the spores on the ground, the trails |
| Click | Hang a dead ant with a ripe stalk there, though not over the nest |
| Right click | Put food down, in up to eight places and not on the doorstep of the nest. On food: take it away |
| R | Another forest, under the same rain |
| P | Screenshot |

The panel counts the colony, its foragers outside the nest by what they are doing, the dead ants on leaves by what has become of them, and what has happened since the forest began. `--seed` and `--warmup` work as elsewhere, with a warm-up counted in days (`--warmup 730` opens the window two years on).

Five experiments use the engine without a window: where the dead end up, why the fungus does not let the ant die at home, why she bites where she does, whether the fungus stays with a colony without killing it, and what the fungus that grows over the dead does to the one in the ants. See [IDEAS.md](IDEAS.md#cordyceps-experiments) for what each one found, set beside the field counts.

**What is approximate:** everything, and here it shows, because the experiments are set beside what was counted in real forests. The rules about the nest, the ground and the canopy are put in by hand from field experiments, so the model cannot be said to explain them. That another fungus finds crowded dead ants sooner is a guess from no paper, and the balance between colony and fungus rests on it. The fungus does not hold on in one colony by itself: it is there year after year because two spores a year arrive from elsewhere, and it comes in waves, not as the steady small loss the field studies describe. The dead are far thinner on the ground than in a real graveyard. The papers the rules and the comparisons come from are listed on [`web/how-it-works.html`](web/how-it-works.html).

#### Headless Mode (HTTP API Server)
Run the simulation without a UI, exposing an HTTP API to access simulation state:

```bash
# Headless mode (no UI dependencies)
cargo run -p mycorust --no-default-features -- --headless --port 8080

# Headless mode with UI features compiled (but not used; no window opens)
cargo run -p mycorust -- --headless --port 8080

# Default port is 8080 if not specified
cargo run -p mycorust --no-default-features -- --headless
```

The server listens on `127.0.0.1` only. Use `--host 0.0.0.0` to reach it from other machines, and `--allow-origin <ORIGIN>` (repeatable) to let a web page that is not served from localhost call it.

The simulation runs automatically at ~60 FPS in the background. You can access the current state via HTTP endpoints (see [Headless Mode & API](#headless-mode--api) section below).

### Run Tests

```bash
# Run all tests (the three engines, API, wasm wrapper, idea crates)
cargo test --workspace

# Run specific test
cargo test -p mycorust-mycelium test_simulation_creation

# Run tests with output
cargo test --workspace -- --nocapture
```

The simulation can be tested without requiring a graphics context, making it CI/CD friendly.

`make fmt`, `make clippy` and `make test` run the same checks as CI. `make bench` times the engine on eight fixed seeds (`crates/mycelium/examples/bench.rs`) and prints ms/step and the end state per seed, which is handy for checking that an optimisation did not change behaviour.

### Features

#### Core Simulation
- Nutrient field rendered as a brown→green heatmap (with diffusion over time). Realistic organic patch-based distribution with multiple nutrient types (sugar and nitrogen).
- **Directional Nutrient Flow**: Water flow field that drags nutrients in a specific direction, creating anisotropic diffusion. Flow strength and direction are configurable, and rain increases flow strength. This produces beautiful emergent branching behavior as hyphae follow nutrient gradients that are shaped by water flow.
- **Pressure-Based Nutrient Flow**: Nutrients (carbon and nitrogen) flow from high concentration to low concentration along hyphal connections, creating adaptive routing and reinforcing key pathways. This forms "highways" through the mycelium network.
- **Carbon/Nitrogen Ratio Requirements**: Hyphae require specific C:N ratios (default 10:1) for optimal growth. Growth efficiency decreases when the ratio deviates from optimal, creating realistic nutrient balance constraints.
- Hyphae growth: gradient following + small random wander.
- Branching with configurable probability.
- Edge reflection with axis-correct bounce and a slight jitter.
- Obstacle avoidance and hyphae-to-hyphae avoidance to reduce overlaps.
- **Mycelial Density + Self-Inhibition**: Fungi avoid overcrowding their own filaments. A density map tracks hyphae density in each region, and growth is inhibited when density exceeds a threshold. This makes the network look more natural by preventing excessive clustering.
- **Contaminants/Competitors**: Environmental challenges that affect mycelium growth:
  - **Toxic Zones**: Harm hyphae by reducing energy and increasing senescence
  - **Competitor Zones**: Consume nutrients (like Trichoderma), competing with mycelium
  - **Deadwood Patches**: Nutrient-rich areas that provide food sources
  - Hyphae detect and avoid toxic/competitor zones, rerouting around dangerous areas
- Energy model: tips consume nutrients locally and die when energy is depleted.
- **Hyphal Senescence & Death**: Biological aging system where hyphae die based on:
  - Low nutrient flow through connections
  - Distance from main network (unsupported branches collapse)
  - Extreme weather conditions (too hot/cold)
  - Visual decay: brown/grey coloring for dying hyphae
- Anastomosis: nearby hyphae connect; simple energy balancing along connections.
- Trails persist and fade over time; old segments are removed to limit memory growth.
- Live statistics overlay (Hyphae, Spores, Connections, Fruiting Bodies, Avg Energy, Speed, FPS, Weather).
- Minimap overlay showing nutrients and live hyphae positions.
- Pulsing, age-faded anastomosis connection visualization (toggle).
- Adjustable simulation speed (0.1x to 10x) with visual feedback.
- Performance optimizations: spatial hashing, flat grids, heatmaps drawn as textures, trails baked into render-target layers.
- **Species**: optional competing species with their own growth, branching, metabolism, uptake and chemotaxis; hyphae only fuse and share with their own kind (see [Species](#species)).
- **Deterministic runs**: `--seed` reproduces a run; snapshots (**F5**, `GET /snapshot`, `--load`) save and continue one.
- **Network graph**: optional recording of the network as a graph of nodes and edges (`record_graph`), served by `GET /graph`.
- Scientific tweaks: Sobel chemotaxis and global tropism bias.

#### Network Intelligence & Computation
- **Signal Propagation**: Internal signaling (electrical/chemical pulses) travels through the mycelium network, triggering behaviors like growth direction changes and resource redistribution. Signals propagate along connections and decay over time.
- **Adaptive Growth**: Reinforces efficient paths and prunes redundant hyphae using reinforcement learning. Branches strengthen with high nutrient flow and weaken/decay with low flow. Weak connections are automatically pruned.
- **Memory & Learning**: Short-term memory of nutrient locations using decaying weights. Memory influences growth direction, allowing hyphae to remember and return to productive areas. Visualized as a purple overlay.

#### Weather Simulation
- **Dynamic Weather System**: Realistic weather conditions affect mycelium growth and behavior:
  - **Temperature**: Affects growth rate and energy consumption
  - **Humidity**: Influences nutrient diffusion and spore germination
  - **Rain**: Impacts overall growth conditions
  - **Seasonal Cycles**: Four distinct seasons (Spring, Summer, Autumn, Winter) with different temperature and humidity curves, affecting growth and fruiting patterns
  - **Soil Moisture System**: Separate moisture grid that affects tip growth speed, branching factor, survival, and nutrient availability
  - **Light Exposure System**: Shaded vs sunlit zones affect mycelium growth, with fungi avoiding bright light
- Weather conditions change over time, creating dynamic environmental challenges.
- Weather affects growth rate, energy consumption, nutrient diffusion, and spore germination.

#### Growth Management
- **Growth Limits**: Configurable maximum hyphae count to prevent performance degradation.
- **Branching Thresholds**: Stop branching when hyphae count exceeds a threshold.
- **Fusion**: When two hyphae meet very close together, they merge (true biological fusion/anastomosis with merging), combining their energy and taking maximum strength.

#### Visualization & Interaction
- **Enhanced Visualization**: 
  - Age-based coloring (young = white, old = dark)
  - Nutrient flow intensity visualization (green pulses)
  - Environmental stress visualization (red/orange for low energy, white/blue for high energy)
  - **Senescence decay visualization**: Brown/grey coloring for dying hyphae (brown for early decay, grey for advanced decay)
  - Pulsing animations for resource movement and signaling
- **Heatmap Layers**: Toggleable overlays for visualizing:
  - **Nutrients**: Nutrient distribution (default: on)
  - **Moisture**: Soil moisture levels (blue gradient)
  - **Age**: Hyphal age distribution (green→yellow→red gradient)
  - **Flow**: Resource flow intensity (cyan→white gradient)
  - **Growth Probability**: Predicted growth probability based on nutrients, moisture, and light (purple→pink gradient)
- **Camera System**: Pan and zoom to explore the network at multiple scales (optional, disabled by default).
- **Screenshot**: Capture high-resolution images of the simulation (P key).
- **Snapshot**: Save the whole simulation to JSON (F5 key) and continue it later with `--load`.
- **Spatial Culling**: Only visible objects are rendered for better performance.

#### Headless Mode & API
- **HTTP API Server**: Run the simulation without a UI, exposing REST endpoints
- **Automatic Simulation**: Simulation runs continuously at ~60 FPS in the background
- **JSON State Access**: Get the simulation state as JSON for custom visualization (the heavy grids and trails only on request)
- **Control via API**: Step, pause, reset, and query simulation state remotely
- **No Graphics Dependencies**: Headless mode can run without macroquad/OpenGL

#### Testing
- Engine test suite (39 tests) plus API and wasm-wrapper tests
- Tests run without macroquad (no graphics context required)
- Validates simulation state after multiple iterations
- Tests energy levels, bounds checking, connections, memory, weather, and more

### Controls

#### Basic Controls
- **SPACE**: Pause/Resume (only when not panning)
- **R**: Reset simulation
- **Shift+C**: Clear trails
- **X**: Toggle connections visibility
- **M**: Toggle minimap visibility
- **H**: Toggle hyphae visibility
- **I**: Toggle memory overlay (purple)
- **S**: Spawn a new hypha at mouse position
- **N**: Add a sugar patch at mouse position (small radius)
- **T**: Add a nitrogen patch at mouse position
- **Left Mouse Button**: Add a single sugar cell at mouse
- **Right Mouse Button**: Add a single nitrogen cell at mouse
- **P**: Take screenshot (saved as PNG with timestamp)
- **F5**: Save a snapshot (`mycorust_snapshot_<timestamp>.json`); continue from it with `--load <FILE>`

#### Speed Controls
- **Shift+Left Arrow (←)**: Decrease simulation speed
- **Shift+Right Arrow (→)**: Increase simulation speed
- **0**: Reset speed to 1x

#### Camera Controls (when enabled)
- **Arrow Keys / WASD**: Pan the camera
- **Mouse Wheel**: Zoom in/out (at mouse position)
- **Middle Mouse Button / Space+Left Mouse**: Drag to pan
- **Home**: Reset camera to default position and zoom
- **C**: Toggle camera enabled/disabled

#### Visualization Controls
- **V**: Toggle enhanced visualization (age/flow/stress coloring)
- **F**: Toggle flow visualization (green pulses)
- **1**: Toggle stress visualization (red/orange for low energy)

#### Heatmap Layers
Toggleable heatmap overlays for visualizing different aspects of the simulation:
- **W**: Toggle nutrients heatmap (default: on) - shows nutrient distribution
- **U**: Toggle moisture heatmap - shows soil moisture levels (blue gradient)
- **A**: Toggle age heatmap - shows hyphal age distribution (green→yellow→red)
- **L**: Toggle flow heatmap - shows resource flow intensity (cyan→white)
- **G**: Toggle growth probability heatmap - shows predicted growth probability (purple→pink)

Controls help is shown at the bottom of the screen. Press **F1** to toggle the help popup.

### Headless Mode & API

When running in headless mode, the simulation exposes an HTTP API server that allows you to:
- Query the current simulation state
- Control the simulation (step, pause, reset)
- Integrate with custom visualization tools
- Run the simulation on servers without graphics capabilities

#### Starting the Headless Server

```bash
# Run headless mode (default: 127.0.0.1:8080)
cargo run -p mycorust --no-default-features -- --headless

# Specify custom port
cargo run -p mycorust --no-default-features -- --headless --port 3000

# Listen on every interface and let a page on another origin call the API
cargo run -p mycorust --no-default-features -- --headless --host 0.0.0.0 --allow-origin https://example.com

# Reproducible run, or continue a saved one
cargo run -p mycorust --no-default-features -- --headless --seed 42
cargo run -p mycorust --no-default-features -- --headless --load snapshot.json
```

The server will start and print available endpoints. The simulation runs automatically in the background at ~60 FPS.

#### API Endpoints

All endpoints return JSON.

**Cross-origin requests**: browsers may call the API from pages served on `localhost`, `127.0.0.1` or `[::1]` (any port). Requests carrying any other `Origin` are answered with `403` unless that origin was passed with `--allow-origin`. Tools that send no `Origin` header (curl, scripts) are not affected.

##### `GET /state?include=…`
Get the current simulation state.

**Query Parameters**:
- `include` (optional): comma-separated list of the heavy parts to add: `segments`, `nutrients`, `memory`, `obstacles`, or `all`. An unknown name is a `400`.

**Response**: `SimulationStateResponse` JSON containing:
- `hyphae`: Array of all hyphae with positions, energy, age, strength, species, etc.
- `spores`: Array of all spores
- `connections`: Network connections between hyphae
- `fruit_bodies`: Fruiting bodies
- `weather`: Current weather conditions (temperature, humidity, rain, multipliers)
- `stats`: Statistics (hyphae count, spores count, connections count, fruit count, avg energy, total energy, frame index, `species_counts`)

and, only when asked for with `include`:
- `segments`: Trail segments (for visualization)
- `nutrients`: Sugar and nitrogen grids (2D arrays)
- `nutrient_memory`: Memory grid (2D array)
- `obstacles`: Obstacle grid (2D boolean array)

The default response is a few kilobytes; with `include=all` it is megabytes.

**Example**:
```bash
curl http://localhost:8080/state | jq '.stats'
curl "http://localhost:8080/state?include=segments,nutrients" | jq '.segments | length'
```

##### `GET /stats`
Get simulation statistics only (lighter than `/state`).

**Response**: `StatsData` JSON with counts and energy information.

**Example**:
```bash
curl http://localhost:8080/stats
```

##### `POST /step?steps=N`
Manually step the simulation forward N times (default: 1).

**Query Parameters**:
- `steps` (optional): Number of steps to advance (default: 1, at most 10,000 per request; more is a `400`)
- `include` (optional): as for `/state`

**Response**: `SimulationStateResponse` after stepping.

**Example**:
```bash
# Step once
curl -X POST http://localhost:8080/step

# Step 10 times
curl -X POST "http://localhost:8080/step?steps=10"
```

##### `POST /reset`
Reset the simulation to its initial state.

**Response**: `SimulationStateResponse` after reset (`include` works as for `/state`).

**Example**:
```bash
curl -X POST http://localhost:8080/reset
```

##### `POST /pause`
Toggle the pause state of the simulation.

**Response**: JSON with current pause state: `{"paused": true}` or `{"paused": false}`

**Example**:
```bash
curl -X POST http://localhost:8080/pause
```

##### `GET /config`
Get the current simulation configuration.

**Response**: `SimulationConfig` JSON with all parameters.

**Example**:
```bash
curl http://localhost:8080/config | jq '.grid_size'
```

##### `GET /graph`
Get the network as a graph: nodes (positions) and edges (hyphal segments and fusions). Empty unless `record_graph: true` is set in the configuration.

**Example**:
```bash
curl http://localhost:8080/graph | jq '.nodes | length'
```

##### `GET /snapshot`
Get the whole simulation (configuration and state) as JSON. Save it and continue later with `--load`. Snapshots include every trail segment, so they run to megabytes.

**Example**:
```bash
curl http://localhost:8080/snapshot -o snapshot.json
cargo run -p mycorust --no-default-features -- --headless --load snapshot.json
```

#### Example Usage

```bash
# Start the headless server
cargo run -p mycorust --no-default-features -- --headless

# In another terminal, query the state
curl http://localhost:8080/state | jq '.stats.hyphae_count'

# Get statistics
curl http://localhost:8080/stats

# Pause the simulation
curl -X POST http://localhost:8080/pause

# Step manually (even when paused, manual steps work)
curl -X POST "http://localhost:8080/step?steps=5"

# Step and get the trails and grids back too
curl -X POST "http://localhost:8080/step?steps=5&include=all" | jq '.segments | length'

# Resume (unpause)
curl -X POST http://localhost:8080/pause

# Reset the simulation
curl -X POST http://localhost:8080/reset
```

#### Integration Example (Go)

```go
package main

import (
    "encoding/json"
    "fmt"
    "io"
    "net/http"
)

type Hypha struct {
    X      float32 `json:"x"`
    Y      float32 `json:"y"`
    Alive  bool    `json:"alive"`
    Energy float32 `json:"energy"`
}

type Stats struct {
    HyphaeCount   int   `json:"hyphae_count"`
    FrameIndex    int64 `json:"frame_index"`
}

type StateResponse struct {
    Hyphae []Hypha `json:"hyphae"`
    Stats  Stats   `json:"stats"`
}

const apiBaseURL = "http://localhost:8080"

func main() {
    // Get current state
    resp, err := http.Get(apiBaseURL + "/state")
    if err != nil {
        panic(err)
    }
    defer resp.Body.Close()

    body, err := io.ReadAll(resp.Body)
    if err != nil {
        panic(err)
    }

    var state StateResponse
    if err := json.Unmarshal(body, &state); err != nil {
        panic(err)
    }

    // Access hyphae data
    for _, hypha := range state.Hyphae {
        if hypha.Alive {
            fmt.Printf("Hypha at (%.2f, %.2f) with energy %.3f\n",
                hypha.X, hypha.Y, hypha.Energy)
        }
    }

    // Get statistics
    resp, err = http.Get(apiBaseURL + "/stats")
    if err != nil {
        panic(err)
    }
    defer resp.Body.Close()

    body, err = io.ReadAll(resp.Body)
    if err != nil {
        panic(err)
    }

    var stats Stats
    if err := json.Unmarshal(body, &stats); err != nil {
        panic(err)
    }

    fmt.Printf("Active hyphae: %d\n", stats.HyphaeCount)
    fmt.Printf("Frame: %d\n", stats.FrameIndex)

    // Step simulation
    apiURL := apiBaseURL + "/step?steps=10"
    req, err := http.NewRequest("POST", apiURL, nil)
    if err != nil {
        panic(err)
    }

    client := &http.Client{}
    resp, err = client.Do(req)
    if err != nil {
        panic(err)
    }
    defer resp.Body.Close()

    fmt.Println("Stepped simulation 10 times")
}
```

#### Integration Example (JavaScript/TypeScript)

A page calling the API has to be served from localhost, or from an origin passed with `--allow-origin`.

```typescript
// Fetch simulation state (add ?include=segments,nutrients for trails and grids)
const response = await fetch('http://localhost:8080/state');
const state = await response.json();

// Access data
console.log(`Hyphae count: ${state.stats.hyphae_count}`);
console.log(`Frame: ${state.stats.frame_index}`);

// Draw hyphae (example with Canvas API)
const canvas = document.getElementById('canvas');
const ctx = canvas.getContext('2d');
ctx.clearRect(0, 0, canvas.width, canvas.height);

state.hyphae.forEach(hypha => {
  if (hypha.alive) {
    ctx.fillStyle = `rgba(255, 255, 255, ${hypha.energy})`;
    ctx.fillRect(hypha.x * 4, hypha.y * 4, 2, 2);
  }
});

// Step simulation
await fetch('http://localhost:8080/step?steps=1', { method: 'POST' });
```

### Screenshots

<img width="793" height="797" alt="image" src="https://github.com/user-attachments/assets/7efaf73c-66f8-4376-b319-a34cdd6a5b81" />

<img width="636" height="655" alt="image" src="https://github.com/user-attachments/assets/df870878-a154-47b9-a918-fc552936c246" />

### Configuration

The simulation uses a `SimulationConfig` struct for all parameters, located in `crates/mycelium/src/config.rs`. The app reads `config.yaml` from the working directory (or the file given with `--config`); fields left out keep their defaults. From code, build a custom config:

```rust
use mycorust_mycelium::config::SimulationConfig;
use mycorust_mycelium::simulation::Simulation;

let mut config = SimulationConfig::default();
config.grid_size = 300;  // Larger grid
config.branch_prob = 0.005;  // More branching
config.camera_enabled = true;  // Enable camera
// ... customize other parameters

let sim = Simulation::with_config(&mut rng, config);
```

### Key parameters (in `SimulationConfig`)

#### Grid/Display
- `grid_size: usize` — logical grid resolution; window size = `grid_size * cell_size` (default: 200)
- `cell_size: f32` — pixels per grid cell (default: 4.0)
- `camera_enabled: bool` — enable camera pan/zoom functionality (default: false)

#### Growth & Branching
- `branch_prob: f32` — branching probability per step (default: 0.008)
- `step_size: f32` — movement step length per frame (default: 0.5)
- `angle_wander_range: f32` — random wander added to direction each frame (default: 0.05)
- `gradient_steering_strength: f32` — steering toward nutrient gradient (default: 0.1)

#### Nutrients
- `nutrient_decay: f32` — max nutrient absorbed per step at a tip (default: 0.01)
- `diffusion_rate: f32` — how quickly nutrients diffuse across neighbors (default: 0.05)
- `spore_germination_threshold: f32` — nutrient threshold for spores to germinate (default: 0.6)
- `spore_max_age: f32` — maximum age before spores die (default: 5.0)
- `tropism_angle: f32`, `tropism_strength: f32` — global tropism bias (default: π/4, 0.01)
- `nutrient_regen_rate: f32` — rate of nutrient regeneration (default: 0.004)
- `nutrient_regen_floor: f32` — minimum nutrient level for regeneration (default: 0.12)

#### Directional Flow (Water Drags Nutrients)
- `flow_enabled: bool` — enable directional nutrient flow (default: true)
- `flow_strength: f32` — strength of directional flow (0.0-1.0) (default: 0.3)
- `flow_direction: f32` — flow direction in radians (0 = right, π/2 = down) (default: π/4)
- `flow_variation: f32` — random variation in flow direction per timestep (default: 0.1)

#### Carbon/Nitrogen Ratio & Pressure-Based Flow
- `cn_ratio_required: f32` — required C:N ratio for optimal growth (default: 10.0 = 10:1)
- `cn_ratio_tolerance: f32` — tolerance around required ratio (default: 0.3 = 30%)
- `pressure_flow_enabled: bool` — enable pressure-based nutrient flow along connections (default: true)
- `nutrient_flow_rate: f32` — rate of nutrient flow along connections (default: 0.015)

#### Energy
- `energy_decay_rate: f32` — passive energy decay per step (default: 0.9985)
- `min_energy_to_live: f32` — below this, hyphae die (default: 0.005)

#### Hyphal Senescence & Death
- `senescence_enabled: bool` — enable hyphal senescence and death system (default: true)
- `senescence_base_probability: f32` — base death probability per timestep (0.0-1.0) (default: 0.00001)
- `senescence_nutrient_flow_threshold: f32` — low nutrient flow threshold that increases death probability (default: 0.005)
- `senescence_distance_threshold: f32` — distance from main network that increases death probability (default: 30.0)
- `senescence_weather_extreme_threshold: f32` — weather temperature threshold for extreme conditions (default: 0.3)
- `senescence_unsupported_collapse_distance: f32` — distance beyond which unsupported branches collapse (default: 50.0)
- `senescence_min_age: f32` — minimum age before senescence applies, giving hyphae time to establish (default: 5.0)

#### Networking
- `anastomosis_distance: f32` — distance within which hyphae connect (default: 2.0)
- `connection_flow_rate: f32` — diffusive energy flow along connections (default: 0.02)

#### Avoidance
- `hyphae_avoidance_distance: f32` — hyphae turn away if the next step is closer than this (default: 2.0)

#### Contaminants/Competitors
- `zones_enabled: bool` — enable contaminant/competitor zones (default: true)
- `toxic_zone_count: usize` — number of toxic zones (default: 5)
- `competitor_zone_count: usize` — number of competitor zones (Trichoderma-like) (default: 3)
- `deadwood_patch_count: usize` — number of deadwood patches (default: 8)
- `toxic_zone_radius: f32` — radius of toxic zones (default: 8.0)
- `competitor_zone_radius: f32` — radius of competitor zones (default: 10.0)
- `toxic_zone_damage_rate: f32` — energy damage per timestep in toxic zones (default: 0.01)
- `competitor_nutrient_consumption: f32` — nutrient consumption rate for competitors (default: 0.005)
- `zone_growth_rate: f32` — rate at which zones grow over time (default: 0.001)

#### Mycelial Density + Self-Inhibition
- `density_inhibition_enabled: bool` — enable density-based growth inhibition (default: true)
- `density_map_resolution: usize` — resolution of density map (cells per grid unit) (default: 4)
- `density_inhibition_threshold: f32` — density threshold above which growth is inhibited (default: 3.0)
- `density_inhibition_strength: f32` — how strongly density inhibits growth (0.0-1.0) (default: 0.5)
- `density_decay_rate: f32` — rate at which density map decays over time (default: 0.99)

#### Trails
- `max_segment_age: f32` — maximum age before segments are removed (default: 10.0)
- `segment_age_increment: f32` — how fast segments age per frame (default: 0.01)
- `record_segments: bool` — keep trail segments at all; turn off for long headless runs that do not draw them (default: true)

#### Network Graph
- `record_graph: bool` — record the network as a graph of nodes and edges, for `GET /graph` and the analysis in `metrics.rs` (default: false)
- `graph_node_spacing: f32` — distance a tip travels between graph nodes (default: 2.0)

#### Species
- `species: Vec<SpeciesConfig>` — competing species; empty means a single species (default: empty)

Each entry starts its own colony and has a `name` plus multipliers on the shared parameters, all defaulting to 1.0: `growth` (step size), `branching` (branch probability), `metabolism` (energy loss per step), `uptake` (nutrient absorbed per step) and `chemotaxis` (gradient steering strength). Hyphae only connect, fuse and share energy within their own species, so different species compete for the same soil. The UI colours each species differently and shows a count per species.

```yaml
species:
  - name: Pioneer
    growth: 1.3
    metabolism: 1.2
  - name: Forager
    chemotaxis: 1.5
    uptake: 1.2
  - name: Weaver
    branching: 1.4
```

#### Fruiting
- `fruiting_min_hyphae: usize` — minimum hyphae count to spawn fruiting bodies (default: 12)
- `fruiting_threshold_total_energy: f32` — minimum total energy for fruiting (default: 6.0)
- `fruiting_cooldown: f32` — cooldown between fruiting body spawns (default: 10.0)
- `fruiting_lifespan_min: f32`, `fruiting_lifespan_max: f32` — fruiting body lifespan range (default: 12.0-20.0)
- `fruiting_spore_count: usize` — number of spores released by fruiting bodies (default: 6)
- `fruiting_spore_release_interval: f32` — interval between spore releases (default: 0.15)

#### Network Intelligence: Signal Propagation
- `signal_propagation_enabled: bool` — enable signal propagation (default: true)
- `signal_decay_rate: f32` — rate at which signals decay over time (default: 0.95)
- `signal_strength_threshold: f32` — minimum signal strength to trigger behavior (default: 0.1)
- `signal_trigger_nutrient_threshold: f32` — nutrient threshold to trigger signals (default: 0.5)

#### Network Intelligence: Adaptive Growth
- `adaptive_growth_enabled: bool` — enable adaptive growth (default: true)
- `flow_strengthening_rate: f32` — how fast connections strengthen with flow (default: 0.002)
- `flow_decay_rate: f32` — how fast connection strength decays (default: 0.998)
- `min_connection_strength: f32` — minimum connection strength (default: 0.1)
- `pruning_threshold: f32` — prune branches with strength below this (default: 0.05)

#### Network Intelligence: Memory & Learning
- `memory_enabled: bool` — enable memory system (default: true)
- `memory_decay_rate: f32` — rate at which memory decays over time (default: 0.995)
- `memory_update_strength: f32` — how strongly nutrient discoveries update memory (default: 0.3)
- `memory_influence: f32` — how much memory affects growth direction (0.0-1.0) (default: 0.15)

#### Performance: Growth Limits
- `max_hyphae: usize` — maximum number of hyphae (0 = unlimited) (default: 2000)
- `max_hyphae_branching_threshold: usize` — stop branching when hyphae count exceeds this (default: 1500)

#### Weather
- `weather_enabled: bool` — enable weather system (default: true)
- `weather_affects_growth: bool` — weather affects growth rate (default: true)
- `weather_affects_energy: bool` — weather affects energy consumption (default: true)

#### Seasonal Cycles
- `seasonal_cycles_enabled: bool` — enable seasonal temperature/humidity cycles (default: true)
  - **Spring**: Rapid growth, high humidity, frequent rains
  - **Summer**: Drought stress, high temperature, low humidity
  - **Autumn**: Maximum fruiting, moderate conditions
  - **Winter**: Dormancy, cold temperature, low growth

#### Soil Moisture System
- `soil_moisture_enabled: bool` — enable soil moisture grid (default: true)
- `moisture_diffusion_rate: f32` — rate of moisture diffusion (default: 0.02)
- `moisture_decay_rate: f32` — rate of moisture evaporation (default: 0.999)
- `moisture_rain_gain: f32` — moisture gain from rain (default: 0.05)
- `moisture_growth_multiplier: f32` — how much moisture affects growth (default: 0.5)
- `moisture_branching_multiplier: f32` — how much moisture affects branching (default: 0.5)
- `moisture_nutrient_multiplier: f32` — how much moisture affects nutrient availability (default: 0.4)

#### Light Exposure System
- `light_exposure_enabled: bool` — enable light exposure grid (default: true)
- `light_growth_penalty: f32` — growth penalty in bright areas (default: 0.4)
- `shaded_zone_count: usize` — number of shaded zones (default: 8)
- `sunlit_zone_count: usize` — number of sunlit zones (default: 5)

#### Fusion
- `fusion_enabled: bool` — enable fusion (default: true)
- `fusion_distance: f32` — distance threshold for fusion (should be < anastomosis_distance) (default: 1.0)
- `fusion_energy_transfer: f32` — energy transfer rate when fusing (default: 0.5)
- `fusion_min_age: f32` — minimum age for hyphae to be eligible for fusion (default: 0.1)

#### Initialization
- `initial_hyphae_count: usize` — number of hyphae at simulation start (default: 5)
- `obstacle_count: usize` — number of obstacles in the grid (default: 300)

You can tweak these parameters to change speed, density, network behavior, and look of the simulation. Larger `grid_size` with `--release` gives smoother visuals, but uses more CPU/GPU.

### Testing

The simulation includes a comprehensive test suite that can run without a graphics context:

```bash
# Run all tests
cargo test --workspace

# Run specific test
cargo test -p mycorust-mycelium test_validation_after_100_iterations

# Run tests with output
cargo test --workspace -- --nocapture
```

#### Test Coverage
- **Simulation Creation**: Verifies simulation initializes correctly
- **Simulation Runs**: Ensures simulation runs without panicking
- **Hyphae Validation**: Checks energy levels, positions, and bounds
- **Connections Validation**: Validates connection references and strengths
- **Nutrients**: Verifies nutrient consumption and regeneration
- **Memory**: Tests memory system when enabled
- **Growth Limits**: Ensures max_hyphae limit is respected
- **Weather**: Validates weather system updates
- **Statistics**: Checks simulation statistics are accurate
- **Long Simulation**: Runs 1000 steps to ensure stability
- **Segments**: Validates segment aging
- **Branching**: Tests branching behavior
- **Fusion**: Tests fusion when enabled
- **Validation**: Comprehensive validation after 100 iterations
- **Invariants**: Checked on every step, at the hypha limit, and over a long run that the colony has to survive
- **Snapshots**: A saved and reloaded simulation continues identically; bad input is rejected
- **Species, Graph, Grid**: Species stay separate, the recorded graph covers the whole mycelium, flat grids index correctly
- **API**: `include` parsing, the slim default state and the origin check (in `crates/mycorust`)
- **Web engines**: the `myco_*`, `lichen_*` and `cordyceps_*` exports the gardens use, including that the same seed grows the same garden (in `crates/mycorust-wasm`)
- **Lichens**: a day's carbon (a dry day changes nothing, dew wakes an alga but not a cyanobacterium, sheltered rock stays wet longer), growth at the edge, fusion and overgrowth, spores and their partners, smoke and ammonia, nitrogen, the census, maps with their towns and farms, and that the same seed grows the same boulder (in `crates/lichen`)
- **Cordyceps**: the colony fills its nest, lays trails and starves without food; only a forager catches the fungus; a driven ant bites at noon away from the nest and one that is not dies at home or on the ground; a stalk gets ripe a hand above the ground but not on it or in the canopy; spores fall under a ripe stalk, wider from higher up, and do not last; another fungus takes more of the dead where they hang close; the census; and that the same seed gives the same forest (in `crates/cordyceps`)

### Notes

- Reflection flips direction on the axis of impact and adds jitter to avoid sticking.
- Nutrients only decay via local consumption by hyphae; a diffusion step spreads nutrients.
- Obstacles can be enabled in the grid; tips reflect and re-steer when colliding.
- Weather conditions change dynamically, affecting growth, energy, and nutrient diffusion.
- Memory system allows hyphae to remember and return to productive nutrient locations.
- Adaptive growth strengthens efficient paths and prunes weak branches automatically.
- Fusion merges very close hyphae, combining their energy and characteristics.

### Architecture

The simulation is a Cargo workspace:

- **`crates/world`** (`mycorust-world`) — what the engines stand on: `Grid<T>`, the seasons and weather, and map files (`Map`).
- **`crates/mycelium`** (`mycorust-mycelium`) — the headless mycelium engine (`Simulation`, nutrients, `analyze()` metrics, transit scenarios). No UI.
- **`crates/lichen`** (`mycorust-lichen`) — the headless lichen engine (`Community`, `Surface`, `Climate`, `Species`). No UI.
- **`crates/cordyceps`** (`mycorust-cordyceps`) — the headless cordyceps engine (`Forest`, `Floor`, `Colony`, `Strain`, `Cadaver`). No UI.
- **`crates/mycorust`** — interactive Macroquad app and headless HTTP API.
- **`crates/mycorust-wasm`** — the three engines behind a small C ABI for the gardens in `web/` (built with `make web`).
- **`ideas/mycelium/*`** — small binaries that only depend on the mycelium engine. Run with `cargo run -p mycorust-climate` (see [IDEAS.md](IDEAS.md)).
- **`ideas/lichen/*`** — the same for the lichen engine. Run with `cargo run --release -p lichen-air`. `lichen-soil` uses both engines.
- **`ideas/cordyceps/*`** — the same for the cordyceps engine. Run with `cargo run --release -p cordyceps-graveyards`.

`cargo run -p mycorust` launches the interactive simulator. Plain `cargo build` / `cargo test` cover the app and the mycelium engine; add `--workspace` for the world, the lichen and cordyceps engines, the wasm wrapper and the idea crates.

#### Core (`mycorust-mycelium`)
- **`simulation/`** — `Simulation` / `SimulationState` and the step, split by concern:
  - **`mod.rs`** — state, construction, the step loop, toggles and stats
  - **`environment.rs`** — nutrients, moisture, light, zones, weather, density map, memory and signal decay
  - **`growth.rs`** — tip movement, steering, branching, energy, senescence
  - **`network.rs`** — fusion, anastomosis, flow along connections, pruning
  - **`reproduction.rs`** — fruiting bodies and spores
  - **`spatial.rs`** — spatial hash used for neighbour queries
  - **`snapshot.rs`** — save / load as JSON
  - **`tests.rs`**
- **`config.rs`** — `SimulationConfig`, `SpeciesConfig`
- **`graph.rs`** — `MyceliumGraph`, the recorded network
- **`hypha.rs`**, **`spore.rs`**, **`nutrients.rs`**, **`types.rs`**
- **`metrics.rs`** — network fragmentation, resilience, shortest paths
- **`transit/`** — transit scenarios: the run in two phases (`mod.rs`), and the tube network with its thinning and measures (`network.rs`). The map is `mycorust_world::Map`, known here as `Scenario`

`Grid`, `Weather`, `Season` and `EnvironmentalStress` are re-exported from the world, so code that uses the engine does not need to name it.

#### World (`mycorust-world`)
- **`grid.rs`** — `Grid<T>`, the flat 2D array behind every field
- **`weather.rs`** — `Weather`, `Season`, `EnvironmentalStress`
- **`map.rs`** — `Map`: reading and writing `maps/*.yaml`, and the built-in Tokyo map

#### Lichens (`mycorust-lichen`)
- **`community.rs`** — `Community`: the thalli on a surface and the day they live through (earning, sharing, growing, meeting, travelling, dying), `census()`, and `forget_dead()` for a garden left running
- **`carbon.rs`** — what one day does to one cell of lichen
- **`sky.rs`** — `Climate` and `Day`: showers and dew by the day
- **`species.rs`** — `Species` and the four invented lichens
- **`surface.rs`** — `Surface`: a boulder, or the land of a map with the smoke of its towns and the ammonia of its farms
- **`examples/`** — `growth`, `niches` and `garden`, three small programs that print what the engine does

#### Cordyceps (`mycorust-cordyceps`)
- **`forest.rs`** — `Forest`: a colony, its dead and the day they live through, `census()`, `hang()` and `infect()`
- **`colony.rs`** — `Colony`: the workers in the nest as a number and the foragers one by one
- **`strain.rs`** — `Strain`: what one kind of the fungus does to its ant
- **`cadaver.rs`** — `Cadaver` and `Stage`: a dead ant on a leaf and what becomes of her stalk
- **`floor.rs`** — `Floor`: the undergrowth, the nest and the food
- **`sky.rs`** — `Climate`: rainy days and how damp the air is, by the day and by the height
- **`examples/garden.rs`** — a colony's counts, quarter by quarter

#### App (`mycorust`)
- **`visualization.rs`**, **`trails.rs`**, **`controls.rs`**, **`camera.rs`** — UI only (`trails.rs` bakes the fading trails into render-target layers)
- **`transit_ui.rs`** — the window for `--scenario`
- **`lichen_ui.rs`** — the window for `--lichen`
- **`cordyceps_ui.rs`** — the window for `--cordyceps`
- **`map_image.rs`** — a picture of a map read into a scenario
- **`api.rs`** — HTTP API for headless mode
- **`main.rs`** — UI and headless entry points

#### Web (`mycorust-wasm`)
- **`lib.rs`** — how a page reads the render buffers, shared by the gardens
- **`mycelium.rs`** — the mycelium garden: the `myco_*` exports
- **`lichen.rs`** — the lichen garden: the `lichen_*` exports
- **`cordyceps.rs`** — the cordyceps garden: the `cordyceps_*` exports

The `Simulation` struct contains:
- `state: SimulationState` — All mutable simulation data (nutrients, hyphae, spores, connections, memory, weather, etc.)
- `config: SimulationConfig` — All configuration parameters
- Control flags (`paused`, `connections_visible`, `minimap_visible`, `memory_visible`, `enhanced_visualization`, etc.)
- `camera: Camera` — Camera for pan/zoom (when enabled)

### Troubleshooting

#### UI Mode
- If the window is too large, lower `grid_size` or `cell_size` in the config.
- If performance is low, use `cargo run --release -p mycorust` and/or reduce `grid_size`. You can also toggle connections (X), minimap (M), enhanced visualization (V), or lower `max_segment_age`.
- If trails overwhelm the scene, reduce `max_segment_age` or increase `segment_age_increment` in the config.
- If hyphae grow too fast, reduce `branch_prob` or enable growth limits (`max_hyphae`).
- If memory overlay is not visible, ensure `memory_enabled` is true and wait for hyphae to discover nutrients (memory accumulates over time).
- If camera is not working, ensure `camera_enabled` is true in the config.

#### Headless Mode
- If the API server doesn't start, check that the port isn't already in use: `lsof -i :8080`
- If you get connection refused, ensure the server is running and check the port number
- The simulation runs automatically in the background - you don't need to call `/step` unless you want manual control
- Use `POST /pause` to pause the automatic simulation loop
- The simulation respects the pause state, so paused simulations won't advance automatically
- If a web page gets `403` from the API, its origin is not allowed: serve the page from localhost or start the server with `--allow-origin <ORIGIN>`
- If another machine cannot connect, the server is only listening on `127.0.0.1`: start it with `--host 0.0.0.0`
- If `segments`, `nutrients`, `nutrient_memory` or `obstacles` are missing from `/state`, ask for them with `?include=`

#### General
- If tests fail, check that all dependencies are installed: `cargo test --no-run` to verify compilation.
- For headless mode without UI dependencies: `cargo run -p mycorust --no-default-features -- --headless`
- For headless mode with UI features available: `cargo run -p mycorust -- --headless`

### License

MIT — see `LICENSE` if present, or adapt for personal use.
