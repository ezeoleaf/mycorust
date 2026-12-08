//! The lichens on a surface, and the day they live through.

use std::f32::consts::{PI, SQRT_2, TAU};

use mycorust_world::Grid;
use rand::Rng;

use crate::carbon::{Rates, CARBON};
use crate::sky::{poisson, Climate};
use crate::species::{Partner, Propagule, Species};
use crate::surface::Surface;

const DAYS_IN_YEAR: u32 = 365;
/// Days between one round of dispersal and the next.
const MONTH: u32 = 30;
const MONTHS_IN_YEAR: f32 = DAYS_IN_YEAR as f32 / MONTH as f32;
/// The most a cell can save, in cells of lichen. What it earns beyond this is
/// lost.
const CAPACITY: f32 = 2.0;
/// How far below nothing a cell's savings can fall before it dies.
const ENDURANCE: f32 = 0.5;
/// What a new thallus starts with.
const STARTER: f32 = 0.5;
/// Share of a cell's cost that pushing at another lichen costs, whether or
/// not the push takes the cell.
const PUSH: f32 = 0.2;
/// Soil a dead cell of lichen leaves.
const LITTER: f32 = 0.5;
/// Nitrogen a cyanobacterium fixes for every cell of carbon it makes.
const FIXED: f32 = 0.005;
/// How far past the edge of its thallus a fragment falls, in cells.
const SCATTER: f32 = 4.0;
/// Spores sent out for every fragment: they are smaller and there are more of
/// them.
const SPORES_FOR_A_FRAGMENT: f32 = 10.0;

/// The eight cells around a cell and how far away each is.
const AROUND: [(isize, isize, f32); 8] = [
    (1, 0, 1.0),
    (-1, 0, 1.0),
    (0, 1, 1.0),
    (0, -1, 1.0),
    (1, 1, SQRT_2),
    (1, -1, SQRT_2),
    (-1, 1, SQRT_2),
    (-1, -1, SQRT_2),
];

/// What can live on the surface and under what sky.
#[derive(Clone, Debug)]
pub struct Config {
    pub species: Vec<Species>,
    pub climate: Climate,
    /// Fragments of each species that arrive from elsewhere in a year. Of a
    /// species that sends out spores, ten times as many arrive.
    pub arrivals_per_year: f32,
    /// Chance that a spore landing away from any lichen finds a partner living
    /// free on the rock.
    pub free_partner: f32,
    /// How near a lichen with the right partner has to be for a spore to take
    /// some from it, in cells.
    pub partner_radius: usize,
    /// Chance in a year that a thallus is scraped off: rockfall, frost, a
    /// grazing snail.
    pub losses_per_year: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            species: Species::defaults(),
            climate: Climate::default(),
            arrivals_per_year: 0.5,
            free_partner: 0.1,
            partner_radius: 3,
            losses_per_year: 0.0,
        }
    }
}

/// One lichen: every cell grown from one propagule.
#[derive(Clone, Debug, PartialEq)]
pub struct Thallus {
    /// Index into the config's species.
    pub species: usize,
    /// Where it started.
    pub x: usize,
    pub y: usize,
    /// The day it started on.
    pub born: u32,
    /// Cells it holds now. A thallus with none is dead, or has grown together
    /// with a larger one of its species.
    pub cells: u32,
}

impl Thallus {
    /// Width of a disc with the thallus' area, in cells.
    pub fn diameter(&self) -> f32 {
        2.0 * (self.cells as f32 / PI).sqrt()
    }
}

/// How one species stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    /// Share of the rock it covers.
    pub cover: f32,
    /// Living thalli.
    pub thalli: usize,
    /// Diameter of its largest thallus, in cells.
    pub largest: f32,
    /// Age of its oldest living thallus, in years.
    pub oldest: f32,
}

/// A count of everything on the surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Census {
    pub years: f32,
    /// One entry for each species of the config, in its order.
    pub species: Vec<Standing>,
    /// Share of the rock with no lichen on it.
    pub bare: f32,
    /// Soil and nitrogen on an average cell of rock.
    pub soil: f32,
    pub nitrogen: f32,
}

/// A surface and the lichens on it.
#[derive(Clone)]
pub struct Community {
    pub config: Config,
    pub surface: Surface,
    /// Which thallus holds each cell: its index in `thalli` plus one, or 0 for
    /// bare rock.
    pub owner: Grid<u32>,
    /// What each cell of lichen has saved, in cells of lichen.
    pub reserve: Grid<f32>,
    /// What the lichens have made of the rock, and what their dead have left.
    pub soil: Grid<f32>,
    pub nitrogen: Grid<f32>,
    /// Every thallus there has been, the dead ones included.
    pub thalli: Vec<Thallus>,
    /// Days since the rock was bare.
    pub day: u32,
    /// Species of the lichen in each cell, plus one.
    kind: Grid<u8>,
}

impl Community {
    /// Bare rock.
    pub fn new(config: Config, surface: Surface) -> Self {
        assert!(config.species.len() < u8::MAX as usize, "too many species");
        let size = surface.size();
        Self {
            config,
            surface,
            owner: Grid::new(size, 0),
            reserve: Grid::new(size, 0.0),
            soil: Grid::new(size, 0.0),
            nitrogen: Grid::new(size, 0.0),
            thalli: Vec::new(),
            day: 0,
            kind: Grid::new(size, 0),
        }
    }

    pub fn size(&self) -> usize {
        self.surface.size()
    }

    pub fn years(&self) -> f32 {
        self.day as f32 / DAYS_IN_YEAR as f32
    }

    /// The species growing on a cell, as an index into the config's species.
    pub fn species_at(&self, x: usize, y: usize) -> Option<usize> {
        match self.kind.get(x, y) {
            Some(&kind) if kind > 0 => Some(kind as usize - 1),
            _ => None,
        }
    }

    /// Starts a thallus of a species on a cell, if that cell is bare rock.
    /// Returns its index in `thalli`.
    pub fn plant(&mut self, species: usize, x: usize, y: usize) -> Option<usize> {
        if species >= self.config.species.len() || self.surface.rock.get(x, y) != Some(&true) {
            return None;
        }
        let at = (x, y);
        if self.owner[at] != 0 {
            return None;
        }
        self.thalli.push(Thallus {
            species,
            x,
            y,
            born: self.day,
            cells: 1,
        });
        self.owner[at] = self.thalli.len() as u32;
        self.kind[at] = species as u8 + 1;
        self.reserve[at] = STARTER;
        Some(self.thalli.len() - 1)
    }

    /// Lives through one day.
    pub fn step<R: Rng>(&mut self, rng: &mut R) {
        let day = self.config.climate.day(self.day % DAYS_IN_YEAR, rng);
        self.day += 1;
        if day.is_wet() {
            let rates: Vec<Rates> = self
                .config
                .species
                .iter()
                .map(|species| Rates::new(species, &day))
                .collect();
            self.metabolise(&rates);
            self.share(&rates);
            self.grow(&rates, rng);
        }
        if self.day.is_multiple_of(MONTH) {
            self.disperse(rng);
            self.lose(rng);
        }
    }

    pub fn grow_years<R: Rng>(&mut self, years: f32, rng: &mut R) {
        for _ in 0..(years * DAYS_IN_YEAR as f32).round() as u32 {
            self.step(rng);
        }
    }

    /// Every awake cell earns and burns its day's carbon, and those that have
    /// run too far into debt die.
    fn metabolise(&mut self, rates: &[Rates]) {
        let exposure = self.surface.exposure.as_slice();
        let holding = self.surface.holding.as_slice();
        let pollution = self.surface.pollution.as_slice();
        let ammonia = self.surface.ammonia.as_slice();
        let mut starved = Vec::new();
        for at in 0..exposure.len() {
            let kind = self.kind.as_slice()[at];
            if kind == 0 || !rates[kind as usize - 1].active {
                continue;
            }
            let species = &self.config.species[kind as usize - 1];
            let air = (pollution[at], ammonia[at]);
            let day = rates[kind as usize - 1].carbon(exposure[at], holding[at], air.0, air.1);
            let saved = &mut self.reserve.as_mut_slice()[at];
            *saved = (*saved + day.net()).min(CAPACITY);
            if *saved < -ENDURANCE {
                starved.push(at);
            }
            self.soil.as_mut_slice()[at] += species.weathering * CARBON * day.wet_hours;
            if species.partner == Partner::Cyanobacterium {
                self.nitrogen.as_mut_slice()[at] += FIXED * day.gain;
            }
        }
        for at in starved {
            self.clear(at);
        }
    }

    /// Neighbouring cells of one thallus even out part of the difference in
    /// what they have saved. This is what feeds the edge from behind.
    pub(crate) fn share(&mut self, rates: &[Rates]) {
        let size = self.size();
        let owner = self.owner.as_slice();
        let kind = self.kind.as_slice();
        let reserve = self.reserve.as_mut_slice();
        for x in 0..size {
            for y in 0..size {
                let at = x * size + y;
                if owner[at] == 0 || !rates[kind[at] as usize - 1].active {
                    continue;
                }
                let sharing = self.config.species[kind[at] as usize - 1].sharing;
                let below = (y + 1 < size).then_some(at + 1);
                let beside = (x + 1 < size).then_some(at + size);
                for next in [below, beside].into_iter().flatten() {
                    if owner[next] == owner[at] {
                        let flow = sharing * (reserve[at] - reserve[next]);
                        reserve[at] -= flow;
                        reserve[next] += flow;
                    }
                }
            }
        }
    }

    /// Every cell that has saved the price of a cell tries the neighbour in
    /// the day's direction: bare rock it takes, a lichen of its own species
    /// it grows together with, another lichen it may push back. Only cells at
    /// the edge have such a neighbour.
    fn grow<R: Rng>(&mut self, rates: &[Rates], rng: &mut R) {
        let size = self.size() as isize;
        let (dx, dy, cost) = AROUND[rng.gen_range(0..AROUND.len())];
        for x in 0..size {
            for y in 0..size {
                let at = (x * size + y) as usize;
                let own = self.owner.as_slice()[at];
                if own == 0 || self.reserve.as_slice()[at] < cost {
                    continue;
                }
                let kind = self.kind.as_slice()[at];
                let (nx, ny) = (x + dx, y + dy);
                if !rates[kind as usize - 1].active || nx < 0 || ny < 0 || nx >= size || ny >= size
                {
                    continue;
                }
                let next = (nx * size + ny) as usize;
                let other = self.owner.as_slice()[next];
                if other == own || !self.surface.rock.as_slice()[next] {
                    continue;
                }
                if other != 0 {
                    let defender = self.kind.as_slice()[next];
                    let species = &self.config.species;
                    let chance =
                        species[kind as usize - 1].reach - species[defender as usize - 1].hold;
                    if defender == kind {
                        self.fuse(own, other);
                        continue;
                    }
                    // Lichens that cannot get the better of each other stop
                    // where they meet.
                    if chance <= 0.0 || self.reserve.as_slice()[at] < cost * (1.0 + PUSH) {
                        continue;
                    }
                    self.reserve.as_mut_slice()[at] -= cost * PUSH;
                    if rng.gen::<f32>() >= chance {
                        continue;
                    }
                    self.clear(next);
                }
                self.reserve.as_mut_slice()[at] -= cost;
                self.owner.as_mut_slice()[next] = own;
                self.kind.as_mut_slice()[next] = kind;
                self.reserve.as_mut_slice()[next] = 0.0;
                self.thalli[own as usize - 1].cells += 1;
            }
        }
    }

    /// Two thalli of one species that touch become one: the smaller is counted
    /// into the larger from then on.
    fn fuse(&mut self, a: u32, b: u32) {
        let cells = |thallus: u32| self.thalli[thallus as usize - 1].cells;
        let (keep, gone) = if cells(a) >= cells(b) { (a, b) } else { (b, a) };
        for owner in self.owner.iter_mut().filter(|owner| **owner == gone) {
            *owner = keep;
        }
        let joined = std::mem::take(&mut self.thalli[gone as usize - 1].cells);
        self.thalli[keep as usize - 1].cells += joined;
    }

    /// Grown thalli send out propagules, and a few arrive from elsewhere.
    fn disperse<R: Rng>(&mut self, rng: &mut R) {
        let size = self.size();
        for index in 0..self.thalli.len() {
            let thallus = &self.thalli[index];
            let species = &self.config.species[thallus.species];
            if thallus.cells < species.maturity.max(1) {
                continue;
            }
            let (kind, from, spread) = (
                thallus.species,
                (thallus.x as f32, thallus.y as f32),
                thallus.diameter() / 2.0 + SCATTER,
            );
            let far = species.propagule == Propagule::Spores;
            let each = if far { SPORES_FOR_A_FRAGMENT } else { 1.0 };
            let yearly = species.fecundity * each * thallus.cells as f32;
            let sent = poisson(yearly / MONTHS_IN_YEAR, rng);
            for _ in 0..sent {
                if far {
                    self.settle(kind, rng.gen_range(0..size), rng.gen_range(0..size), rng);
                } else {
                    // Fragments fall around the thallus, thickest at its edge.
                    let (turn, out) = (rng.gen::<f32>() * TAU, spread * rng.gen::<f32>().sqrt());
                    let (x, y) = (from.0 + out * turn.cos(), from.1 + out * turn.sin());
                    if x >= 0.0 && y >= 0.0 {
                        self.settle(kind, x as usize, y as usize, rng);
                    }
                }
            }
        }
        for kind in 0..self.config.species.len() {
            let rain = match self.config.species[kind].propagule {
                Propagule::Fragments => 1.0,
                Propagule::Spores => SPORES_FOR_A_FRAGMENT,
            };
            let arrivals = poisson(self.config.arrivals_per_year * rain / MONTHS_IN_YEAR, rng);
            for _ in 0..arrivals {
                self.settle(kind, rng.gen_range(0..size), rng.gen_range(0..size), rng);
            }
        }
    }

    /// A propagule lands. A fragment needs only bare rock; a spore also needs
    /// to find its partner there.
    fn settle<R: Rng>(&mut self, species: usize, x: usize, y: usize, rng: &mut R) -> Option<usize> {
        if self.config.species[species].propagule == Propagule::Spores
            && !self.partner_near(species, x, y)
            && rng.gen::<f32>() >= self.config.free_partner
        {
            return None;
        }
        self.plant(species, x, y)
    }

    /// Whether a lichen keeping the same kind of partner grows within reach.
    fn partner_near(&self, species: usize, x: usize, y: usize) -> bool {
        let wanted = self.config.species[species].partner;
        let reach = self.config.partner_radius;
        let last = self.size().saturating_sub(1);
        (x.saturating_sub(reach)..=(x + reach).min(last)).any(|nx| {
            (y.saturating_sub(reach)..=(y + reach).min(last)).any(|ny| {
                self.species_at(nx, ny)
                    .is_some_and(|near| self.config.species[near].partner == wanted)
            })
        })
    }

    /// Now and then a whole thallus is scraped off the rock.
    fn lose<R: Rng>(&mut self, rng: &mut R) {
        let chance = self.config.losses_per_year / MONTHS_IN_YEAR;
        if chance <= 0.0 {
            return;
        }
        let lost: Vec<bool> = self
            .thalli
            .iter()
            .map(|thallus| thallus.cells > 0 && rng.gen::<f32>() < chance)
            .collect();
        if !lost.contains(&true) {
            return;
        }
        for at in 0..self.owner.as_slice().len() {
            let own = self.owner.as_slice()[at];
            if own != 0 && lost[own as usize - 1] {
                self.clear(at);
            }
        }
    }

    /// A cell of lichen dies and leaves what it was as soil.
    fn clear(&mut self, at: usize) {
        let own = std::mem::take(&mut self.owner.as_mut_slice()[at]);
        if own == 0 {
            return;
        }
        self.thalli[own as usize - 1].cells -= 1;
        self.kind.as_mut_slice()[at] = 0;
        self.reserve.as_mut_slice()[at] = 0.0;
        self.soil.as_mut_slice()[at] += LITTER;
    }

    /// Drops the record of every thallus with no cells left, so that a garden
    /// left running does not carry all its dead for ever. It changes nothing
    /// that grows, but the thalli are numbered anew: an index kept from
    /// before, such as the one [`Community::plant`] returned, is no longer
    /// good.
    pub fn forget_dead(&mut self) {
        let mut renumbered = vec![0; self.thalli.len()];
        let mut living = 0;
        for (thallus, number) in self.thalli.iter().zip(&mut renumbered) {
            if thallus.cells > 0 {
                living += 1;
                *number = living;
            }
        }
        for owner in self.owner.iter_mut().filter(|owner| **owner != 0) {
            *owner = renumbered[*owner as usize - 1];
        }
        self.thalli.retain(|thallus| thallus.cells > 0);
    }

    pub fn census(&self) -> Census {
        let rock = self.surface.area().max(1) as f32;
        let mut species = vec![Standing::default(); self.config.species.len()];
        for thallus in self.thalli.iter().filter(|thallus| thallus.cells > 0) {
            let standing = &mut species[thallus.species];
            standing.cover += thallus.cells as f32 / rock;
            standing.thalli += 1;
            standing.largest = standing.largest.max(thallus.diameter());
            let age = (self.day - thallus.born) as f32 / DAYS_IN_YEAR as f32;
            standing.oldest = standing.oldest.max(age);
        }
        let covered: f32 = species.iter().map(|standing| standing.cover).sum();
        Census {
            years: self.years(),
            species,
            bare: (1.0 - covered).max(0.0),
            soil: self.soil.iter().sum::<f32>() / rock,
            nitrogen: self.nitrogen.iter().sum::<f32>() / rock,
        }
    }
}
