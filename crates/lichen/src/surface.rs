//! The rock a lichen sits on.

use mycorust_world::{Grid, Map};
use rand::Rng;

/// Exposure and water holding of rock nothing is known about.
const ORDINARY: f32 = 0.5;
/// Exposure and water holding of the plain of a map, and how much more
/// exposed its mountains are: ground every default lichen can live on.
const MAP_GROUND: (f32, f32) = (0.55, 0.8);
const RELIEF_EXPOSURE: f32 = 0.15;
/// Cells between the knots of a boulder's broad features and of its grain.
const COARSE: usize = 24;
const FINE: usize = 7;

/// A square of ground: where there is rock at all, and what kind of place for
/// a lichen each cell of it is. Everything but `rock` runs from 0 to 1.
#[derive(Clone, Debug)]
pub struct Surface {
    /// Where a lichen can sit.
    pub rock: Grid<bool>,
    /// How open to sun and wind the rock is. More light, and faster drying.
    pub exposure: Grid<f32>,
    /// How well the rock keeps water: cracks and hollows stay wet longest.
    pub holding: Grid<f32>,
    /// How much smoke is in the air: sulphur dioxide, which no lichen gains
    /// from.
    pub pollution: Grid<f32>,
    /// How much ammonia is in the air, as around a farm: it feeds some lichens
    /// and harms others.
    pub ammonia: Grid<f32>,
}

impl Surface {
    /// The same ordinary rock everywhere, in clean air.
    pub fn plain(size: usize) -> Self {
        Self {
            rock: Grid::new(size, true),
            exposure: Grid::new(size, ORDINARY),
            holding: Grid::new(size, ORDINARY),
            pollution: Grid::new(size, 0.0),
            ammonia: Grid::new(size, 0.0),
        }
    }

    /// A boulder seen from above: sunlit on one side and shaded on the other,
    /// smooth in some places and rough enough to keep water in others, with
    /// cracks across it that stay wet and lie out of the wind.
    pub fn boulder<R: Rng>(size: usize, rng: &mut R) -> Self {
        let mut surface = Self::plain(size);
        let outline = noise(size, COARSE, rng);
        let roughness = noise(size, COARSE, rng);
        let cracks = noise(size, COARSE, rng);
        let grain = noise(size, FINE, rng);
        let half = size as f32 / 2.0;
        for x in 0..size {
            for y in 0..size {
                let at = (x, y);
                let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
                let from_centre = (dx * dx + dy * dy).sqrt() / half;
                surface.rock[at] = from_centre < 0.85 + 0.3 * (outline[at] - 0.5);
                // A crack runs wherever its field crosses the middle.
                let crack = (1.0 - (2.0 * cracks[at] - 1.0).abs()).powi(8);
                let rough = ((roughness[at] - 0.5) * 2.0 + 0.5).clamp(0.0, 1.0);
                let sun = x as f32 / size as f32;
                surface.exposure[at] =
                    (0.2 + 0.7 * sun + 0.2 * (grain[at] - 0.5) - 0.4 * crack).clamp(0.05, 1.0);
                surface.holding[at] = (0.15 + 0.6 * rough + 0.5 * crack).clamp(0.0, 1.0);
            }
        }
        surface
    }

    /// The land of a map, with a cell standing for a place and not a patch of
    /// rock: the water is left out, the ground is good enough for every
    /// default lichen and a little more exposed in the mountains, every town
    /// dirties the air around it and every farm leaves ammonia in it. `towns`
    /// and `farms` are the strength and the reach of one of each, see
    /// [`Surface::pollute`].
    pub fn from_map(map: &Map, towns: (f32, f32), farms: (f32, f32)) -> Self {
        let size = map.grid_size;
        let mut surface = Self::plain(size);
        for x in 0..size {
            for y in 0..size {
                let at = (x, y);
                surface.rock[at] = !map.water[at];
                surface.exposure[at] = MAP_GROUND.0 + RELIEF_EXPOSURE * map.relief[at];
                surface.holding[at] = MAP_GROUND.1;
            }
        }
        for town in &map.towns {
            surface.pollute(town.x, town.y, towns.0, towns.1);
        }
        for farm in &map.farms {
            surface.manure(farm.x, farm.y, farms.0, farms.1);
        }
        surface
    }

    /// Adds a source of smoke: `strength` at the source, falling to about a
    /// third of that every `reach` cells. Sources add up the way haze does,
    /// never past 1.
    pub fn pollute(&mut self, x: f32, y: f32, strength: f32, reach: f32) {
        spread(&mut self.pollution, x, y, strength, reach);
    }

    /// Adds a source of ammonia, a farm, the way [`Surface::pollute`] adds
    /// one of smoke.
    pub fn manure(&mut self, x: f32, y: f32, strength: f32, reach: f32) {
        spread(&mut self.ammonia, x, y, strength, reach);
    }

    /// Clean air again everywhere: no smoke and no ammonia. What it did to
    /// the lichens stays done.
    pub fn clear_air(&mut self) {
        self.pollution.fill(0.0);
        self.ammonia.fill(0.0);
    }

    pub fn size(&self) -> usize {
        self.rock.size()
    }

    /// How many cells of rock there are.
    pub fn area(&self) -> usize {
        self.rock.iter().filter(|rock| **rock).count()
    }
}

/// One more source of something in the air.
fn spread(air: &mut Grid<f32>, x: f32, y: f32, strength: f32, reach: f32) {
    let size = air.size();
    let strength = strength.clamp(0.0, 1.0);
    for cx in 0..size {
        for cy in 0..size {
            let (dx, dy) = (cx as f32 + 0.5 - x, cy as f32 + 0.5 - y);
            let here = strength * (-(dx * dx + dy * dy).sqrt() / reach.max(1e-3)).exp();
            let air = &mut air[(cx, cy)];
            *air = 1.0 - (1.0 - *air) * (1.0 - here);
        }
    }
}

/// Smooth random values between 0 and 1, with `spacing` cells between one
/// random knot and the next.
fn noise<R: Rng>(size: usize, spacing: usize, rng: &mut R) -> Grid<f32> {
    let knots = size / spacing + 2;
    let lattice: Vec<f32> = (0..knots * knots).map(|_| rng.gen()).collect();
    let knot = |i: usize, j: usize| lattice[i * knots + j];
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let mut field = Grid::new(size, 0.0);
    for x in 0..size {
        for y in 0..size {
            let (fx, fy) = (x as f32 / spacing as f32, y as f32 / spacing as f32);
            let (i, j) = (fx as usize, fy as usize);
            let (tx, ty) = (ease(fx - i as f32), ease(fy - j as f32));
            let near = knot(i, j) + (knot(i + 1, j) - knot(i, j)) * tx;
            let far = knot(i, j + 1) + (knot(i + 1, j + 1) - knot(i, j + 1)) * tx;
            field[(x, y)] = near + (far - near) * ty;
        }
    }
    field
}
