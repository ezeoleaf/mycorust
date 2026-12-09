//! Maps: towns, farms, water and high ground on a grid, and the files they are
//! written down in. A map file is YAML, drawn either in degrees (a coastline,
//! lakes, round hills, as `maps/tokyo.yaml` is) or cell by cell (rows of
//! terrain, as the app writes them from a picture). `maps/README.md` describes
//! the format.

use std::fmt::{self, Write};
use std::path::Path;

use serde::Deserialize;

use crate::grid::Grid;

/// The maps that come with the engine.
const BUILT_IN: &[(&str, &str)] = &[("tokyo", include_str!("../../../maps/tokyo.yaml"))];

/// Around a town this much is kept clear of the edge of the map, in grid cells.
pub const TOWN_RADIUS: f32 = 3.0;
/// Smallest and largest side of a map, in grid cells.
pub const GRID_RANGE: (usize, usize) = (40, 400);
/// Around a town there is land at least this far out, in grid cells.
const HARBOUR_RADIUS: f32 = 2.0;
/// Around a town the hills of a map drawn in degrees flatten out this far, in grid cells.
const VALLEY_RADIUS: f32 = 8.0;
/// Towns closer together than this would share their food, in grid cells.
const CLOSEST_TOWNS: f32 = 4.0;

const WATER: char = '~';
const LEVEL: char = '.';
const PEAK: char = '^';

#[derive(Clone, Debug, PartialEq)]
pub struct Town {
    pub name: String,
    /// Position in grid cells.
    pub x: f32,
    pub y: f32,
}

/// A farm with livestock. Only the lichens mind it: its ammonia is in the air
/// around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Farm {
    pub name: String,
    /// Position in grid cells.
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Map {
    pub name: String,
    pub title: String,
    pub grid_size: usize,
    pub km_per_cell: f32,
    pub towns: Vec<Town>,
    /// Index of the town things start from.
    pub home: usize,
    /// A map may have none.
    pub farms: Vec<Farm>,
    /// Sea and lakes, which nothing grows across.
    pub water: Grid<bool>,
    /// Height of the ground, from 0 on the plain to 1 in the mountains.
    pub relief: Grid<f32>,
    /// Today's rail links between the towns, as pairs of town indices. A map
    /// may have none.
    pub rail: Vec<(usize, usize)>,
}

/// Why a map cannot be used.
#[derive(Clone, Debug, PartialEq)]
pub struct MapError(String);

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MapError {}

fn refuse<T>(reason: impl Into<String>) -> Result<T, MapError> {
    Err(MapError(reason.into()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapFile {
    name: String,
    title: Option<String>,
    #[serde(default = "one")]
    km_per_cell: f32,
    /// The town the mycelium starts from; the first one if left out.
    home: Option<String>,
    towns: Vec<Place>,
    #[serde(default)]
    farms: Vec<Place>,
    #[serde(default)]
    rail: Vec<(String, String)>,

    /// Where the middle of the grid is, for everything given in degrees.
    center: Option<Degrees>,
    grid_size: Option<usize>,
    /// The land as a polygon of (longitude, latitude); all land if left out.
    #[serde(default)]
    coast: Vec<(f32, f32)>,
    #[serde(default)]
    lakes: Vec<Vec<(f32, f32)>>,
    #[serde(default)]
    mountains: Vec<Mountain>,

    /// One row of characters per row of cells, instead of the shapes above.
    terrain: Option<String>,
}

/// A town or a farm, in degrees or in cells.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    name: String,
    lat: Option<f32>,
    lon: Option<f32>,
    x: Option<f32>,
    y: Option<f32>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Degrees {
    lat: f32,
    lon: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mountain {
    lat: f32,
    lon: f32,
    radius_km: f32,
    #[serde(default = "one")]
    height: f32,
}

fn one() -> f32 {
    1.0
}

/// Degrees to grid cells, north up, true to scale at the middle of the grid.
struct Projection {
    center: Degrees,
    cells_per_lon: f32,
    cells_per_lat: f32,
    half: f32,
}

impl Projection {
    fn new(center: Degrees, km_per_cell: f32, grid_size: usize) -> Self {
        Self {
            center,
            cells_per_lon: 111.32 * center.lat.to_radians().cos() / km_per_cell,
            cells_per_lat: 110.95 / km_per_cell,
            half: grid_size as f32 / 2.0,
        }
    }

    fn cell(&self, lon: f32, lat: f32) -> (f32, f32) {
        // Latitude runs against y
        (
            self.half + (lon - self.center.lon) * self.cells_per_lon,
            self.half + (self.center.lat - lat) * self.cells_per_lat,
        )
    }

    fn outline(&self, points: &[(f32, f32)]) -> Result<Vec<(f32, f32)>, MapError> {
        if points.len() < 3 {
            return refuse("a coast or a lake needs at least three points");
        }
        Ok(points
            .iter()
            .map(|&(lon, lat)| self.cell(lon, lat))
            .collect())
    }
}

impl MapFile {
    fn build(self) -> Result<Map, MapError> {
        if !(self.km_per_cell.is_finite() && self.km_per_cell > 0.0) {
            return refuse("km_per_cell has to be more than nothing");
        }
        let drawn = !(self.coast.is_empty() && self.lakes.is_empty() && self.mountains.is_empty());
        let rows =
            match &self.terrain {
                Some(_) if drawn => return refuse(
                    "a map has either rows of terrain or a coast, lakes and mountains, not both",
                ),
                Some(terrain) => Some(terrain_rows(terrain)?),
                None => None,
            };
        let grid_size = match (&rows, self.grid_size) {
            (Some(rows), None) => rows.len(),
            (Some(rows), Some(size)) if size == rows.len() => size,
            (Some(rows), Some(size)) => {
                let rows = rows.len();
                return refuse(format!(
                    "grid_size is {size}, but there are {rows} rows of terrain"
                ));
            }
            (None, Some(size)) => size,
            (None, None) => return refuse("a map without rows of terrain needs a grid_size"),
        };
        check_size(grid_size)?;
        let projection = self
            .center
            .map(|center| Projection::new(center, self.km_per_cell, grid_size));

        let cell = |place: &Place| match (place.lat, place.lon, place.x, place.y) {
            (Some(lat), Some(lon), None, None) => match &projection {
                Some(projection) => Ok(projection.cell(lon, lat)),
                None => refuse(format!(
                    "{} is given in degrees, but the map has no center",
                    place.name
                )),
            },
            (None, None, Some(x), Some(y)) => Ok((x, y)),
            _ => refuse(format!("{} needs lat and lon, or x and y", place.name)),
        };
        let mut towns = Vec::with_capacity(self.towns.len());
        for town in self.towns {
            let (x, y) = cell(&town)?;
            let name = town.name;
            towns.push(Town { name, x, y });
        }
        let mut farms = Vec::with_capacity(self.farms.len());
        for farm in self.farms {
            let (x, y) = cell(&farm)?;
            let name = farm.name;
            farms.push(Farm { name, x, y });
        }
        let index = |name: &str| {
            towns
                .iter()
                .position(|t| t.name == name)
                .ok_or_else(|| MapError(format!("there is no town called {name}")))
        };
        let home = self.home.as_deref().map(&index).transpose()?.unwrap_or(0);
        let rail = self
            .rail
            .iter()
            .map(|(a, b)| Ok((index(a)?, index(b)?)))
            .collect::<Result<_, MapError>>()?;

        let (water, relief) = match rows {
            Some(rows) => terrain_grids(&rows)?,
            None if !drawn => (Grid::new(grid_size, false), Grid::new(grid_size, 0.0)),
            None => {
                let Some(projection) = &projection else {
                    return refuse("a coast, lakes and mountains need a center");
                };
                let shapes = Shapes {
                    coast: if self.coast.is_empty() {
                        None
                    } else {
                        Some(projection.outline(&self.coast)?)
                    },
                    lakes: self
                        .lakes
                        .iter()
                        .map(|lake| projection.outline(lake))
                        .collect::<Result<_, _>>()?,
                    hills: self
                        .mountains
                        .iter()
                        .map(|m| {
                            let (x, y) = projection.cell(m.lon, m.lat);
                            (x, y, m.radius_km / self.km_per_cell, m.height)
                        })
                        .collect(),
                };
                if shapes.hills.iter().any(|h| !(h.2 > 0.0 && h.3 >= 0.0)) {
                    return refuse("a mountain needs a radius_km, and a height of 0 or more");
                }
                shapes.grids(grid_size, &towns)
            }
        };

        Map {
            title: self.title.unwrap_or_else(|| self.name.clone()),
            name: self.name,
            grid_size,
            km_per_cell: self.km_per_cell,
            towns,
            home,
            farms,
            water,
            relief,
            rail,
        }
        .checked()
    }
}

fn check_size(grid_size: usize) -> Result<(), MapError> {
    let (smallest, largest) = GRID_RANGE;
    if (smallest..=largest).contains(&grid_size) {
        Ok(())
    } else {
        refuse(format!(
            "a map is {smallest} to {largest} cells a side, not {grid_size}"
        ))
    }
}

/// A map drawn in degrees, already brought onto the grid.
struct Shapes {
    coast: Option<Vec<(f32, f32)>>,
    lakes: Vec<Vec<(f32, f32)>>,
    /// (x, y, radius, height).
    hills: Vec<(f32, f32, f32, f32)>,
}

impl Shapes {
    fn grids(&self, size: usize, towns: &[Town]) -> (Grid<bool>, Grid<f32>) {
        let mut water = Grid::new(size, false);
        let mut relief = Grid::new(size, 0.0);
        for x in 0..size {
            for y in 0..size {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let at_sea = self
                    .coast
                    .as_ref()
                    .is_some_and(|coast| !inside(coast, px, py));
                water[(x, y)] = at_sea || self.lakes.iter().any(|lake| inside(lake, px, py));
                let height = self
                    .hills
                    .iter()
                    .map(|&(hx, hy, radius, height)| {
                        let d = ((hx - px).powi(2) + (hy - py).powi(2)).sqrt() / radius;
                        height * (1.0 - d * d)
                    })
                    .fold(0.0, f32::max);
                // The towns stand in valleys
                let to_town = nearest_town(towns, px, py);
                relief[(x, y)] = height.min(1.0) * (to_town / VALLEY_RADIUS).min(1.0);
            }
        }
        (water, relief)
    }
}

fn nearest_town(towns: &[Town], x: f32, y: f32) -> f32 {
    towns
        .iter()
        .map(|t| ((t.x - x).powi(2) + (t.y - y).powi(2)).sqrt())
        .fold(f32::INFINITY, f32::min)
}

/// Even-odd test of a point against a polygon.
fn inside(polygon: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut previous = polygon[polygon.len() - 1];
    for &current in polygon {
        let ((ax, ay), (bx, by)) = (previous, current);
        if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

/// The rows of a terrain block, top row first.
fn terrain_rows(terrain: &str) -> Result<Vec<Vec<char>>, MapError> {
    let rows: Vec<Vec<char>> = terrain
        .lines()
        .map(|row| row.trim().chars().collect::<Vec<char>>())
        .filter(|row| !row.is_empty())
        .collect();
    if let Some(row) = rows.iter().position(|row| row.len() != rows.len()) {
        return refuse(format!(
            "the terrain has to be square: there are {} rows, but row {} is {} cells long",
            rows.len(),
            row + 1,
            rows[row].len()
        ));
    }
    Ok(rows)
}

fn terrain_grids(rows: &[Vec<char>]) -> Result<(Grid<bool>, Grid<f32>), MapError> {
    let mut water = Grid::new(rows.len(), false);
    let mut relief = Grid::new(rows.len(), 0.0);
    for (y, row) in rows.iter().enumerate() {
        for (x, &cell) in row.iter().enumerate() {
            match cell {
                WATER => water[(x, y)] = true,
                LEVEL => {}
                PEAK => relief[(x, y)] = 1.0,
                '1'..='9' => relief[(x, y)] = cell.to_digit(10).unwrap_or(0) as f32 / 10.0,
                _ => {
                    return refuse(format!(
                        "row {} of the terrain has a {cell:?}: \
                         a cell is {WATER} (water), {LEVEL} (level ground), \
                         1 to 9 (higher ground) or {PEAK} (the highest)",
                        y + 1
                    ))
                }
            }
        }
    }
    Ok((water, relief))
}

impl Map {
    /// Names [`Map::named`] knows.
    pub const NAMES: &'static [&'static str] = &["tokyo"];

    pub fn tokyo() -> Self {
        Self::named("tokyo").expect("the Tokyo map comes with the engine")
    }

    /// One of the maps that come with the engine.
    pub fn named(name: &str) -> Option<Self> {
        let (_, map) = BUILT_IN.iter().find(|(known, _)| *known == name)?;
        Some(Self::from_yaml(map).unwrap_or_else(|e| panic!("the {name} map is broken: {e}")))
    }

    /// A built-in map by its name, or else the map file at that path.
    pub fn open(map: &str) -> Result<Self, MapError> {
        if let Some(scenario) = Self::named(map) {
            return Ok(scenario);
        }
        if !Path::new(map).exists() {
            let known = Self::NAMES.join(", ");
            return refuse(format!(
                "There is no map file {map}, and no map of that name. Known maps: {known}"
            ));
        }
        Self::from_file(map)
    }

    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, MapError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|e| MapError(format!("Cannot read {}: {}", path.display(), e)))?;
        Self::from_yaml(&text).map_err(|e| MapError(format!("{}: {}", path.display(), e)))
    }

    /// Read a map file. JSON works as well, being YAML too.
    pub fn from_yaml(text: &str) -> Result<Self, MapError> {
        let file: MapFile = serde_yaml_ng::from_str(text).map_err(|e| MapError(e.to_string()))?;
        file.build()
    }

    /// Check a scenario put together by hand, and clear the water from under
    /// its towns. Maps read from a file have been through this.
    pub fn checked(mut self) -> Result<Self, MapError> {
        let size = self.grid_size;
        check_size(size)?;
        if self.water.size() != size || self.relief.size() != size {
            return refuse("the water and the relief have to be as large as the map");
        }
        if !(self.km_per_cell.is_finite() && self.km_per_cell > 0.0) {
            return refuse("km_per_cell has to be more than nothing");
        }
        if self.towns.len() < 2 {
            return refuse("a map needs at least two towns");
        }
        if self.home >= self.towns.len() {
            return refuse("the home town is not one of the towns");
        }

        // Room for the food, and for a tip to come within reach
        let far_side = size as f32 - TOWN_RADIUS;
        for (i, town) in self.towns.iter().enumerate() {
            let on_map = |c: f32| (TOWN_RADIUS..=far_side).contains(&c);
            if !(on_map(town.x) && on_map(town.y)) {
                return refuse(format!(
                    "{} is off the map or on its edge, at ({:.1}, {:.1}) of {size} cells",
                    town.name, town.x, town.y
                ));
            }
            for other in &self.towns[..i] {
                if other.name == town.name {
                    return refuse(format!("there are two towns called {}", town.name));
                }
                let apart = ((town.x - other.x).powi(2) + (town.y - other.y).powi(2)).sqrt();
                if apart < CLOSEST_TOWNS {
                    return refuse(format!(
                        "{} and {} are {apart:.1} cells apart: \
                         towns need {CLOSEST_TOWNS} cells between them",
                        other.name, town.name
                    ));
                }
            }
        }
        let on_map = |c: f32| (0.0..size as f32).contains(&c);
        if let Some(farm) = self.farms.iter().find(|f| !(on_map(f.x) && on_map(f.y))) {
            return refuse(format!(
                "the farm {} is off the map, at ({:.1}, {:.1}) of {size} cells",
                farm.name, farm.x, farm.y
            ));
        }
        let towns = self.towns.len();
        if self.rail.iter().any(|&(a, b)| a >= towns || b >= towns) {
            return refuse("a rail link names a town that is not there");
        }
        if let Some(&(a, _)) = self.rail.iter().find(|(a, b)| a == b) {
            let name = &self.towns[a].name;
            return refuse(format!("a rail link joins {name} to itself"));
        }

        for town in &self.towns {
            let reach = HARBOUR_RADIUS.ceil() as i32;
            for dx in -reach..=reach {
                for dy in -reach..=reach {
                    let (x, y) = ((town.x as i32 + dx) as usize, (town.y as i32 + dy) as usize);
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let near = (px - town.x).powi(2) + (py - town.y).powi(2)
                        <= HARBOUR_RADIUS * HARBOUR_RADIUS;
                    if near && x < size && y < size {
                        self.water[(x, y)] = false;
                    }
                }
            }
        }
        Ok(self)
    }

    /// Distance between two towns in grid cells.
    pub fn distance(&self, a: usize, b: usize) -> f32 {
        let (a, b) = (&self.towns[a], &self.towns[b]);
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    /// Water under the straight line between two towns, in grid cells.
    pub fn water_between(&self, a: usize, b: usize) -> f32 {
        const STRIDE: f32 = 0.5;
        let (from, to) = (&self.towns[a], &self.towns[b]);
        let samples = (self.distance(a, b) / STRIDE).ceil().max(1.0) as usize;
        let wet = (0..=samples)
            .filter(|&i| {
                let t = i as f32 / samples as f32;
                let x = from.x + (to.x - from.x) * t;
                let y = from.y + (to.y - from.y) * t;
                self.water.get(x as usize, y as usize) == Some(&true)
            })
            .count();
        wet as f32 * STRIDE
    }

    /// Write the map down cell by cell, in the format [`Map::from_yaml`] reads.
    pub fn to_yaml(&self) -> String {
        // JSON strings are YAML strings, whatever is in the name
        let quoted = |text: &str| serde_json::Value::from(text).to_string();
        let mut out = String::new();
        // Writing into a String cannot fail
        let _ = self.write_yaml(&mut out, quoted);
        out
    }

    fn write_yaml(&self, out: &mut String, quoted: impl Fn(&str) -> String) -> fmt::Result {
        writeln!(
            out,
            "# A map for the transit scenarios of MycoRust, drawn cell by cell."
        )?;
        writeln!(out, "# maps/README.md explains every field.")?;
        writeln!(out, "name: {}", quoted(&self.name))?;
        writeln!(out, "title: {}", quoted(&self.title))?;
        writeln!(out, "km_per_cell: {}", self.km_per_cell)?;
        writeln!(out, "home: {}", quoted(&self.towns[self.home].name))?;
        writeln!(out, "\n# Positions in cells from the top left corner")?;
        writeln!(out, "towns:")?;
        for town in &self.towns {
            let name = quoted(&town.name);
            writeln!(
                out,
                "  - {{name: {name}, x: {:.2}, y: {:.2}}}",
                town.x, town.y
            )?;
        }
        if !self.farms.is_empty() {
            writeln!(out, "\n# Farms with livestock: only the lichens mind them")?;
            writeln!(out, "farms:")?;
            for farm in &self.farms {
                let name = quoted(&farm.name);
                writeln!(
                    out,
                    "  - {{name: {name}, x: {:.2}, y: {:.2}}}",
                    farm.x, farm.y
                )?;
            }
        }
        if !self.rail.is_empty() {
            writeln!(
                out,
                "\n# Today's links between the towns, to compare the mycelium with"
            )?;
            writeln!(out, "rail:")?;
            for &(a, b) in &self.rail {
                let (a, b) = (quoted(&self.towns[a].name), quoted(&self.towns[b].name));
                writeln!(out, "  - [{a}, {b}]")?;
            }
        }
        writeln!(
            out,
            "\n# One character per cell, north at the top: {WATER} water, {LEVEL} level ground,"
        )?;
        writeln!(out, "# 1 to 9 higher and higher ground, {PEAK} the highest")?;
        writeln!(out, "terrain: |")?;
        for y in 0..self.grid_size {
            let row: String = (0..self.grid_size)
                .map(|x| match (self.water[(x, y)], self.relief[(x, y)]) {
                    (true, _) => WATER,
                    (false, relief) => match (relief * 10.0).round() as u32 {
                        0 => LEVEL,
                        tenths @ 1..=9 => char::from_digit(tenths, 10).unwrap_or(PEAK),
                        _ => PEAK,
                    },
                })
                .collect();
            writeln!(out, "  {row}")?;
        }
        Ok(())
    }
}
