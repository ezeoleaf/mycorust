# Maps

A map is the playground of a transit scenario: towns to join, water nothing
grows across, and high ground the mycelium is slow on. The mycelium starts on
one town, forages until it has found the others, and what it explored is then
thinned into a network (see the README's Tokyo section for how).

```bash
cargo run --release -p mycorust -- --scenario tokyo              # a map that comes with the engine
cargo run --release -p mycorust -- --scenario maps/island.yaml   # a map file
cargo run --release -p mycorust -- --scenario maps/island.png    # a picture of a map
cargo run --release -p mycorust-infrastructure -- maps/island.yaml 7   # no window: the measures for seed 7
```

| File | What it is |
|------|------------|
| `tokyo.yaml` | Tokyo and the Kantō plain, drawn in degrees. Built into the engine as `tokyo` |
| `island.png` | An invented island, painted as a picture |
| `island.yaml` | What `--save-map` made of that picture, with the towns named by hand |

## From a picture

Paint a map, or take a screenshot of one, and mark the towns with red dots:

| In the picture | On the map |
|----------------|------------|
| Blue, and anything transparent | Water |
| A red dot | A town. The largest dot is where the mycelium starts |
| Green, white and other light colours | Level ground |
| Anything else | High ground: the darker, the higher |

Colours are read by what they look like, so they need not be exact: any blue
from navy to the pale blue of a street map is water. The picture's longer side
becomes 200 cells (`--map-size` changes that, from 40 to 400, and never more
cells than the picture has pixels); the rest of the square is sea. PNG, JPEG,
GIF, BMP, WebP and TIFF are read.

A picture has no names in it, so the towns are numbered from the top down, and
there are no railways to compare with and no farms. To name the towns, add
railways or farms, or set the scale, write the picture down as a map file and
edit that:

```bash
cargo run --release -p mycorust -- --scenario my-map.png --save-map my-map.yaml
```

What to expect of a picture that was not painted for this:

- Dark text and dark lines (roads, borders, labels) read as high ground. Thin
  ones mostly average out; heavy ones do not.
- Red roads and red labels read as towns. Paint over them. Red specks smaller
  than half a cell are ignored.
- Dots closer than 4 cells apart are refused, as are fewer than two dots.
- A dot at the very edge is moved 4 cells in, and a dot in the water gets a
  little land to stand on.

## Map files

YAML (JSON works too). The towns, and then the terrain in one of two ways.

```yaml
name: island              # short name
title: A painted island   # shown in the window; the name if left out
km_per_cell: 1.0          # scale, for the lengths in km; 1 if left out
home: Port Hypha          # where the mycelium starts; the first town if left out

towns:
  - {name: Port Hypha, x: 105.0, y: 137.5}   # in cells from the top left corner
  - {name: Northcape, x: 100.0, y: 55.0}

rail:                     # optional: today's links, to compare the mycelium with
  - [Port Hypha, Northcape]

farms:                    # optional: livestock farms, which only the lichens mind
  - {name: Dunmoor Farm, x: 82.0, y: 78.0}
```

### Terrain cell by cell

One character per cell, north at the top, as many rows as there are cells in a
row (40 to 400):

```yaml
terrain: |
  ~~~~~~~~~~~~
  ~~....12..~~
  ~...149^3..~
```

| Character | Ground |
|-----------|--------|
| `~` | Water |
| `.` | Level ground |
| `1` to `9` | Higher and higher ground, in tenths |
| `^` | The highest |

### Terrain in degrees

For a real place: give the middle of the map, and draw the land as shapes.
Towns are then given by latitude and longitude as well.

```yaml
grid_size: 200
center: {lat: 35.79, lon: 139.92}   # the middle of the grid

towns:
  - {name: Tokyo, lat: 35.681, lon: 139.767}

farms:
  - {name: Asahi, lat: 35.717, lon: 140.650}

coast:                    # the land, as a polygon of [lon, lat]; all land if left out
  - [139.40, 35.31]
  - [139.62, 35.30]
  - [139.75, 35.60]

lakes:                    # polygons of water inside the land
  - - [140.30, 36.15]
    - [140.45, 36.05]
    - [140.40, 35.98]

mountains:                # round hills; height is 0 to 1, and 1 if left out
  - {lat: 35.85, lon: 138.95, radius_km: 30.0, height: 1.0}
```

Hills drawn this way flatten out within 8 cells of a town, as towns stand in
valleys. A file has rows of terrain or shapes, not both. `tokyo.yaml` is a full
example.

## What the map does to the mycelium

- **Water** is an obstacle: no hypha crosses it, and no tube. The shortest tree
  the network is measured against may cross up to 4 cells of it, as a bridge.
- **High ground** slows growth, by up to 60% at the highest. The mycelium still
  climbs it, but the tubes that survive thinning mostly go round.
- **Towns** are food. Each needs to be at least 3 cells from the edge of the
  map and 4 cells from the next town, and has dry land for 2 cells around it.
- Exploring lasts at least 7.5 steps per cell of the map's side (1500 on a map
  of 200), and stops after 25 per cell even if a town was never found, such as
  one on an island of its own.

A map that breaks a rule is refused with a message saying which.

## Lichens on a map

The same maps work for the lichen engine, which reads them differently:

```bash
cargo run --release -p mycorust -- --lichen tokyo              # watch four lichens settle the land
cargo run --release -p mycorust -- --lichen maps/island.png
cargo run --release -p lichen-air -- maps/island.yaml          # no window: a table and a map of the air
cargo run --release -p lichen-farms -- maps/island.yaml        # no window: the farms read from the lichens
```

- **Water** is where no lichen can sit.
- **High ground** is a little more open to sun and wind than the plain.
- **Towns** leave smoke in the air around them, most in the middle and less
  with every cell away from it. Where towns stand close together their smoke
  adds up. No lichen gains from it, and each stands only so much.
- **Farms** leave ammonia around them in the same way. It feeds the rosette,
  harms the beard and the jelly, and is nothing to the crust. A farm can stand
  anywhere on the map, and the mycelium takes no notice of it.
- **Railways** and the home town are not used.

In the window, **A** switches the smoke of the towns off and on and **F** the
ammonia of the farms, and **4** shows both: smoke in red, ammonia in green.

A cell stands for a place there, not for a patch of rock, so read from it
where each lichen can live and not how fast one grew.
