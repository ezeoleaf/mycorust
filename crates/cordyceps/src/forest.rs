//! A colony on a forest floor with the fungus in it, and the day they live
//! through.

use std::f32::consts::{PI, TAU};

use mycorust_world::Grid;
use rand::Rng;

use crate::cadaver::{Cadaver, Stage};
use crate::colony::{Ant, Colony, Infection, Task};
use crate::floor::Floor;
use crate::sky::{Climate, Day};
use crate::strain::Strain;

/// Steps in a day. An ant walks one cell in a step.
pub const STEPS_IN_DAY: u32 = 72;
/// The step of the day the sun is highest at, when a driven ant bites.
pub(crate) const NOON: u32 = STEPS_IN_DAY / 2;
const DAYS_IN_YEAR: u32 = 365;

/// Steps a forager stays in the nest between two trips, and steps she looks
/// for food before she gives up and goes home.
const REST: u32 = 24;
const PATIENCE: u32 = 160;
/// What draws a searching ant to a cell with no trail on it, on the scale of
/// the trail, and how much more the cell straight ahead draws her.
const SCENT: f32 = 0.02;
const AHEAD: f32 = 2.0;
/// What an ant with food adds to the trail on every cell she crosses, up to
/// 1, and the share of a trail that is left a day later.
const MARK: f32 = 0.3;
const TRAIL_KEEP: f32 = 0.6;

/// Food an ant eats in a day and food it takes to raise one, in loads.
const APPETITE: f32 = 0.05;
const BROOD: f32 = 2.0;
/// Days of food a nest starts with, and the most it stores.
const LARDER: f32 = 30.0;
/// Share of the workers a day without any food kills.
const HUNGER: f32 = 0.1;

/// Ways out of the nest, and how far from its middle they lie, in cells.
const DOORS: usize = 16;
const DOORSTEP: f32 = 3.0;

/// The eight ways an ant can face, in order round the compass.
const COMPASS: [(isize, isize); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// Humidity below which a stalk does not grow at all, and humidity at which
/// it grows as fast as it can.
const TOO_DRY: f32 = 0.75;
const DAMP_ENOUGH: f32 = 0.95;
/// How much damper the air is in the thickest undergrowth than in the
/// thinnest, and how much drier it gets with every metre above the ground.
const UNDERGROWTH: f32 = 0.3;
const DRIER_UP: f32 = 0.02;
/// Days of good growing weather a stalk needs, and days in a row without
/// any that kill it.
const STALK_DAYS: f32 = 14.0;
const PARCHED: u32 = 21;
/// Chance in a day that a dead ant is lost wherever she hangs, and the chance
/// on top of that on the ground, which falls to about a third with every
/// `GROUND` metres above it.
const LOSS: f32 = 0.004;
const GROUND_LOSS: f32 = 0.9;
const GROUND: f32 = 0.04;
/// Width of the squares the dead are counted in, in cells: another fungus
/// finds a dead ant the sooner the more of them hang in her square. And how
/// much less likely it is to take a ripe stalk than a growing one.
const BLOCK: usize = 8;
const RIPE: f32 = 0.1;
/// Days a dead ant hangs on after the fungus in her is dead.
const HUSK_DAYS: u32 = 365;

/// How far from the cell under a dead ant her spores fall, in cells: this far
/// from one on the ground, so much further for every metre she hangs above
/// it, and never further than the last.
const REACH: (f32, f32, f32) = (1.0, 6.0, 12.0);
/// Share of the spores on the ground that are left a day later, and the
/// amount below which none are.
const SPORE_KEEP: f32 = 0.7;
const TRACE: f32 = 1e-5;

/// The colony, the fungus that reaches it and the sky over both.
#[derive(Clone, Debug)]
pub struct Config {
    /// The fungus that arrives from elsewhere.
    pub strain: Strain,
    pub climate: Climate,
    /// Ants the colony starts with.
    pub founders: u32,
    /// The most workers the queen's eggs give in a day, and the ants the
    /// nest has room for.
    pub laying: f32,
    pub capacity: u32,
    /// Days a worker lives in the nest, and days a forager lasts outside it.
    pub nest_days: f32,
    pub forager_days: f32,
    /// Share of the colony that forages.
    pub foragers: f32,
    /// Foragers that catch a spore somewhere off the floor in a year.
    pub arrivals_per_year: f32,
    /// Chance in a day that another fungus takes a dead ant with a growing
    /// stalk that hangs alone.
    pub hyperparasites: f32,
    /// The other dead ants within a couple of metres that double that
    /// chance.
    pub crowd: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            strain: Strain::default(),
            climate: Climate::default(),
            founders: 300,
            laying: 6.0,
            capacity: 500,
            nest_days: 250.0,
            forager_days: 60.0,
            foragers: 0.2,
            arrivals_per_year: 2.0,
            hyperparasites: 0.01,
            crowd: 1.0,
        }
    }
}

/// What has happened since the forest began.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Ants that caught the fungus.
    pub infections: u32,
    /// Ants it killed on a leaf, on the ground and in the nest. Those in the
    /// nest are carried out by their nestmates, and nothing grows from them.
    pub bitten: u32,
    pub on_ground: u32,
    pub at_home: u32,
    /// Dead ants whose stalk got ripe.
    pub fruited: u32,
    /// Dead ants taken by another fungus, dried out and lost while the
    /// fungus in them was alive.
    pub taken: u32,
    pub dried: u32,
    pub lost: u32,
}

/// A count of the colony and its dead.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Census {
    pub days: u32,
    /// Workers in the nest and foragers outside it.
    pub workers: u32,
    pub foragers: u32,
    /// Foragers with the fungus in them.
    pub infected: u32,
    /// Dead ants with a stalk growing and with a ripe one.
    pub growing: u32,
    pub fruiting: u32,
    /// Dead ants still hanging with nothing alive in them.
    pub husks: u32,
    /// Mean bite height of the fungus alive in ants and on leaves, in metres;
    /// 0 when there is none.
    pub height: f32,
}

/// A forest floor, the colony on it and the fungus in the colony.
#[derive(Clone)]
pub struct Forest {
    pub config: Config,
    pub floor: Floor,
    pub colony: Colony,
    /// The trails: how strongly each cell smells of ants that came by with
    /// food, from 0 to 1.
    pub trail: Grid<f32>,
    /// Spores on the ground, as the chance an ant crossing the cell runs of
    /// catching one.
    pub spores: Grid<f32>,
    /// Every dead ant still hanging.
    pub cadavers: Vec<Cadaver>,
    /// Days since the forest began, and the step of the day.
    pub day: u32,
    pub step: u32,
    pub today: Day,
    pub tally: Tally,
    /// The strain of the spores on each cell.
    kind: Grid<Strain>,
}

/// How good the air is for a stalk, from 0 to 1.
fn growing(humidity: f32) -> f32 {
    ((humidity - TOO_DRY) / (DAMP_ENOUGH - TOO_DRY)).clamp(0.0, 1.0)
}

/// A whole number that is `amount` on average.
fn whole<R: Rng>(amount: f32, rng: &mut R) -> u32 {
    let amount = amount.max(0.0);
    amount as u32 + u32::from(rng.gen::<f32>() < amount.fract())
}

impl Forest {
    /// A colony with food for a month and no fungus in it yet.
    pub fn new(config: Config, floor: Floor) -> Self {
        let size = floor.size();
        let colony = Colony {
            workers: config.founders,
            stores: config.founders as f32 * APPETITE * LARDER,
            ants: Vec::new(),
        };
        let today = Day {
            rain: false,
            humidity: config.climate.humidity,
        };
        Self {
            kind: Grid::new(size, config.strain),
            config,
            floor,
            colony,
            trail: Grid::new(size, 0.0),
            spores: Grid::new(size, 0.0),
            cadavers: Vec::new(),
            day: 0,
            step: 0,
            today,
            tally: Tally::default(),
        }
    }

    pub fn size(&self) -> usize {
        self.floor.size()
    }

    pub fn years(&self) -> f32 {
        self.day as f32 / DAYS_IN_YEAR as f32
    }

    /// How damp the air is today at a height above a cell, from 0 to 1.
    pub fn humidity(&self, x: usize, y: usize, height: f32) -> f32 {
        let undergrowth = UNDERGROWTH * (self.floor.damp[(x, y)] - 0.5);
        (self.today.humidity + undergrowth - DRIER_UP * height).clamp(0.0, 1.0)
    }

    /// The cell outside the nest with the strongest trail on it; the nest's
    /// own cell if there is no trail yet.
    pub fn busiest(&self) -> (usize, usize) {
        let size = self.size();
        let cells = (0..size).flat_map(|x| (0..size).map(move |y| (x, y)));
        cells
            .filter(|at| !self.floor.at_nest(at.0, at.1) && self.trail[*at] > 0.0)
            .max_by(|a, b| self.trail[*a].total_cmp(&self.trail[*b]))
            .unwrap_or(self.floor.nest_cell())
    }

    /// Hangs a dead ant with a ripe stalk over a cell, as if the strain that
    /// arrives from elsewhere had killed her there some weeks ago. Returns
    /// whether the cell is on the floor.
    pub fn hang(&mut self, x: usize, y: usize) -> bool {
        if x >= self.size() || y >= self.size() {
            return false;
        }
        let strain = self.config.strain;
        let mut cadaver = Cadaver::new(x, y, strain.height, strain, self.day);
        cadaver.stage = Stage::Fruiting;
        self.cadavers.push(cadaver);
        true
    }

    /// Hangs up to `count` such dead ants a step to the side of the busiest
    /// trails, at least `apart` cells from each other: where a garden that
    /// opens on a forest finds the fungus. Returns how many hang.
    pub fn hang_by_trails<R: Rng>(&mut self, count: usize, apart: f32, rng: &mut R) -> usize {
        let size = self.size();
        let mut trodden: Vec<(usize, usize)> = (0..size)
            .flat_map(|x| (0..size).map(move |y| (x, y)))
            .filter(|at| self.trail[*at] > 0.0 && !self.floor.at_nest(at.0, at.1))
            .collect();
        trodden.sort_by(|a, b| self.trail[*b].total_cmp(&self.trail[*a]));

        let mut hung: Vec<(usize, usize)> = Vec::new();
        for at in trodden {
            if hung.len() == count {
                break;
            }
            let far = |other: &(usize, usize)| {
                (at.0 as f32 - other.0 as f32).hypot(at.1 as f32 - other.1 as f32) >= apart
            };
            if hung.iter().all(far) {
                let last = size as isize - 1;
                let x = (at.0 as isize + rng.gen_range(-1..=1)).clamp(0, last);
                let y = (at.1 as isize + rng.gen_range(-1..=1)).clamp(0, last);
                self.hang(x as usize, y as usize);
                hung.push(at);
            }
        }
        hung.len()
    }

    /// Gives the fungus to a forager that has none, as a spore from elsewhere
    /// would. Returns whether there was one to give it to.
    pub fn infect<R: Rng>(&mut self, rng: &mut R) -> bool {
        let healthy: Vec<usize> = (0..self.colony.ants.len())
            .filter(|ant| self.colony.ants[*ant].infection.is_none())
            .collect();
        if healthy.is_empty() {
            return false;
        }
        let ant = healthy[rng.gen_range(0..healthy.len())];
        self.colony.ants[ant].infection = Some(self.infection(self.config.strain, rng));
        self.tally.infections += 1;
        true
    }

    /// Lives through so many days.
    pub fn live_days<R: Rng>(&mut self, days: u32, rng: &mut R) {
        for _ in 0..days * STEPS_IN_DAY {
            self.step(rng);
        }
    }

    /// One step: every forager outside the nest walks one cell.
    pub fn step<R: Rng>(&mut self, rng: &mut R) {
        if self.step == 0 {
            self.dawn(rng);
        }
        let mut next = 0;
        while next < self.colony.ants.len() {
            let mut ant = self.colony.ants[next];
            if self.walk(&mut ant, rng) {
                self.colony.ants[next] = ant;
                next += 1;
            } else {
                self.colony.ants.swap_remove(next);
            }
        }
        self.step += 1;
        if self.step == STEPS_IN_DAY {
            self.step = 0;
            self.day += 1;
        }
    }

    pub fn census(&self) -> Census {
        let ants = &self.colony.ants;
        let carried: Vec<f32> = ants
            .iter()
            .filter_map(|ant| ant.infection.map(|infection| infection.strain.height))
            .collect();
        let alive = self.cadavers.iter().filter(|cadaver| cadaver.stage.alive());
        let heights: Vec<f32> = alive
            .map(|cadaver| cadaver.strain.height)
            .chain(carried.iter().copied())
            .collect();
        let count = |stage: Stage| self.cadavers.iter().filter(|c| c.stage == stage).count() as u32;
        let (growing, fruiting) = (count(Stage::Growing), count(Stage::Fruiting));
        Census {
            days: self.day,
            workers: self.colony.workers,
            foragers: ants.len() as u32,
            infected: carried.len() as u32,
            growing,
            fruiting,
            husks: self.cadavers.len() as u32 - growing - fruiting,
            height: heights.iter().sum::<f32>() / heights.len().max(1) as f32,
        }
    }

    /// The start of a day: its weather, what the night did to the trails,
    /// the spores and the dead, and the day's births and deaths in the nest.
    fn dawn<R: Rng>(&mut self, rng: &mut R) {
        self.today = self.config.climate.day(self.day % DAYS_IN_YEAR, rng);
        for scent in self.trail.iter_mut() {
            *scent *= TRAIL_KEEP;
        }
        for spores in self.spores.iter_mut() {
            *spores = if *spores < TRACE {
                0.0
            } else {
                *spores * SPORE_KEEP
            };
        }
        self.colony_day(rng);
        self.cadavers_day(rng);
        if rng.gen::<f32>() < self.config.arrivals_per_year / DAYS_IN_YEAR as f32 {
            self.infect(rng);
        }
    }

    /// The colony eats, raises brood, loses its old and sends out foragers.
    fn colony_day<R: Rng>(&mut self, rng: &mut R) {
        let Self { config, colony, .. } = self;
        let needed = colony.size() as f32 * APPETITE;
        colony.stores -= needed;
        if colony.stores < 0.0 {
            // The share of the day's food that was missing
            let short = (-colony.stores / needed.max(f32::MIN_POSITIVE)).min(1.0);
            let starved = whole(colony.workers as f32 * HUNGER * short, rng);
            colony.workers -= starved.min(colony.workers);
            colony.stores = 0.0;
        } else {
            let room = config.capacity.saturating_sub(colony.size()) as f32;
            let raised = config.laying.min(room).min(colony.stores / BROOD);
            colony.stores -= raised * BROOD;
            colony.workers += whole(raised, rng);
        }
        colony.stores = colony.stores.min(colony.size() as f32 * APPETITE * LARDER);

        let old = whole(colony.workers as f32 / config.nest_days.max(1.0), rng);
        colony.workers -= old.min(colony.workers);
        let lasts = 1.0 / config.forager_days.max(1.0);
        colony.ants.retain(|_| rng.gen::<f32>() >= lasts);

        let wanted = (colony.size() as f32 * config.foragers).round() as usize;
        while colony.ants.len() < wanted && colony.workers > 0 {
            let (x, y) = self.floor.nest_cell();
            colony.workers -= 1;
            colony.ants.push(Ant {
                x,
                y,
                task: Task::Resting,
                loaded: false,
                infection: None,
                heading: 0,
                // Not all of them leave at once
                since: rng.gen_range(0..REST),
                from: (x, y),
            });
        }
    }

    /// A night and a day in the life of the dead: they are lost, taken by
    /// another fungus, dry out, grow a stalk or shed spores.
    fn cadavers_day<R: Rng>(&mut self, rng: &mut R) {
        let blocks = self.size().div_ceil(BLOCK);
        let block = |cadaver: &Cadaver| (cadaver.x / BLOCK) * blocks + cadaver.y / BLOCK;
        let mut crowd = vec![0u32; blocks * blocks];
        for cadaver in &self.cadavers {
            crowd[block(cadaver)] += 1;
        }
        let day = self.day;
        for index in 0..self.cadavers.len() {
            let mut cadaver = self.cadavers[index];
            if !cadaver.stage.alive() {
                continue;
            }
            let lost = LOSS + GROUND_LOSS * (-cadaver.height / GROUND).exp();
            let others = (crowd[block(&cadaver)] - 1) as f32;
            let near = others / self.config.crowd.max(f32::MIN_POSITIVE);
            let ripe = if cadaver.stage == Stage::Fruiting {
                RIPE
            } else {
                1.0
            };
            let taken = self.config.hyperparasites * (1.0 + near) * ripe;
            let chance = rng.gen::<f32>();
            if chance < lost {
                cadaver.becomes(Stage::Lost, day);
                self.tally.lost += 1;
            } else if chance < lost + taken {
                cadaver.becomes(Stage::Taken, day);
                self.tally.taken += 1;
            } else {
                let weather = growing(self.humidity(cadaver.x, cadaver.y, cadaver.height));
                if cadaver.stage == Stage::Fruiting {
                    if weather > 0.0 {
                        self.shed(&cadaver, weather, rng);
                    }
                    if day - cadaver.since >= cadaver.strain.sheds {
                        cadaver.becomes(Stage::Spent, day);
                    }
                } else if weather > 0.0 {
                    cadaver.parched = 0;
                    cadaver.grown += weather;
                    if cadaver.grown >= STALK_DAYS {
                        cadaver.becomes(Stage::Fruiting, day);
                        self.tally.fruited += 1;
                    }
                } else {
                    cadaver.parched += 1;
                    if cadaver.parched > PARCHED {
                        cadaver.becomes(Stage::Dried, day);
                        self.tally.dried += 1;
                    }
                }
            }
            self.cadavers[index] = cadaver;
        }
        self.cadavers.retain(|cadaver| {
            cadaver.stage != Stage::Lost
                && (cadaver.stage.alive() || day - cadaver.since < HUSK_DAYS)
        });
    }

    /// The spores of one night fall on the ground below a ripe stalk, more of
    /// them the better the weather: on a wider patch the higher it hangs, and
    /// the thinner for it.
    fn shed<R: Rng>(&mut self, cadaver: &Cadaver, weather: f32, rng: &mut R) {
        let reach = (REACH.0 + REACH.1 * cadaver.height).min(REACH.2);
        let fallen = cadaver.strain.spores * weather / (PI * reach * reach);
        let size = self.size() as isize;
        let span = reach.ceil() as isize;
        for dx in -span..=span {
            for dy in -span..=span {
                let (x, y) = (cadaver.x as isize + dx, cadaver.y as isize + dy);
                let outside = x < 0 || y < 0 || x >= size || y >= size;
                if outside || (dx * dx + dy * dy) as f32 > reach * reach {
                    continue;
                }
                let at = (x as usize, y as usize);
                let lying = self.spores[at] + fallen;
                // The cell keeps the strain of one of the spores lying on it,
                // any of them as likely as another
                if self.kind[at] != cadaver.strain && rng.gen::<f32>() * lying < fallen {
                    self.kind[at] = cadaver.strain;
                }
                self.spores[at] = lying;
            }
        }
    }

    /// The fungus as it starts in one more ant.
    fn infection<R: Rng>(&self, strain: Strain, rng: &mut R) -> Infection {
        let days = strain.incubation * rng.gen_range(0.75..1.25);
        Infection {
            strain,
            ends: self.day + (days.round() as u32).max(1),
            driven: rng.gen::<f32>() < strain.drives,
        }
    }

    /// One step of one forager. Returns whether she is still alive.
    fn walk<R: Rng>(&mut self, ant: &mut Ant, rng: &mut R) -> bool {
        ant.since += 1;
        if let Some(infection) = ant.infection.filter(|infection| infection.ends <= self.day) {
            // Her last day
            if !infection.driven || ant.task == Task::Straying {
                if self.step >= NOON {
                    self.dies(ant, infection, rng);
                    return false;
                }
            } else if self.step + infection.strain.stray >= NOON {
                ant.task = Task::Straying;
                ant.loaded = false;
                ant.heading = rng.gen_range(0..8);
            }
        }
        match ant.task {
            Task::Resting => {
                if ant.since >= REST {
                    self.set_out(ant, rng);
                }
            }
            Task::Searching => {
                self.follow(ant, rng);
                self.exposed(ant, rng);
                let found = self.floor.food_at(ant.x, ant.y);
                if found || ant.since > PATIENCE {
                    (ant.task, ant.loaded, ant.since) = (Task::Returning, found, 0);
                    ant.from = (ant.x, ant.y);
                }
            }
            Task::Returning => {
                self.head_home(ant);
                if ant.loaded {
                    let scent = &mut self.trail[(ant.x, ant.y)];
                    *scent = (*scent + MARK).min(1.0);
                }
                self.exposed(ant, rng);
                if self.floor.at_nest(ant.x, ant.y) {
                    self.colony.stores += f32::from(u8::from(ant.loaded));
                    (ant.x, ant.y) = self.floor.nest_cell();
                    (ant.task, ant.loaded, ant.since) = (Task::Resting, false, 0);
                }
            }
            Task::Straying => {
                // A drunkard's walk: any of the three ways ahead
                let turn = [7, 0, 1][rng.gen_range(0..3)];
                self.forward(ant, turn);
            }
        }
        true
    }

    /// The fungus kills an ant where she is.
    fn dies<R: Rng>(&mut self, ant: &Ant, infection: Infection, rng: &mut R) {
        if ant.task == Task::Resting {
            self.tally.at_home += 1;
            return;
        }
        let height = if infection.driven {
            self.tally.bitten += 1;
            infection.strain.height * rng.gen_range(0.8..1.2)
        } else {
            self.tally.on_ground += 1;
            0.0
        };
        let cadaver = Cadaver::new(ant.x, ant.y, height, infection.strain, self.day);
        self.cadavers.push(cadaver);
    }

    /// A rested forager leaves the nest, along a trail if one starts there.
    fn set_out<R: Rng>(&self, ant: &mut Ant, rng: &mut R) {
        let (nest_x, nest_y) = self.floor.nest_cell();
        let size = self.size() as isize;
        // The cells in a ring just clear of the nest, and the way out of it
        // through each
        let doors: Vec<(u8, usize, usize, f32)> = (0..DOORS)
            .filter_map(|door| {
                let angle = TAU * door as f32 / DOORS as f32;
                let x = nest_x as isize + (DOORSTEP * angle.cos()).round() as isize;
                let y = nest_y as isize + (DOORSTEP * angle.sin()).round() as isize;
                let inside = x >= 0 && y >= 0 && x < size && y < size;
                let at = (x as usize, y as usize);
                let heading = (door * 8 + DOORS / 2) / DOORS % 8;
                inside.then(|| (heading as u8, at.0, at.1, SCENT + self.trail[at]))
            })
            .collect();
        let mut pick = rng.gen::<f32>() * doors.iter().map(|door| door.3).sum::<f32>();
        for (heading, x, y, pull) in doors {
            (ant.x, ant.y, ant.heading) = (x, y, heading);
            if pick < pull {
                break;
            }
            pick -= pull;
        }
        (ant.task, ant.since) = (Task::Searching, 0);
    }

    /// A searching ant takes one of the three cells ahead of her, the likelier
    /// the stronger the trail on it.
    fn follow<R: Rng>(&self, ant: &mut Ant, rng: &mut R) {
        let pulls = [7u8, 0, 1].map(|turn| {
            let pull = self
                .ahead(ant, turn)
                .map_or(0.0, |at| SCENT + self.trail[at]);
            (turn, if turn == 0 { pull * AHEAD } else { pull })
        });
        let mut pick = rng.gen::<f32>() * pulls.iter().map(|pull| pull.1).sum::<f32>();
        let mut way = 4;
        for (turn, pull) in pulls {
            if pull > 0.0 {
                way = turn;
                if pick < pull {
                    break;
                }
                pick -= pull;
            }
        }
        self.forward(ant, way);
    }

    /// The cell an ant comes to if she turns by so many eighths and walks on,
    /// or `None` past the edge of the floor.
    fn ahead(&self, ant: &Ant, turn: u8) -> Option<(usize, usize)> {
        let (dx, dy) = COMPASS[((ant.heading + turn) % 8) as usize];
        let (x, y) = (ant.x as isize + dx, ant.y as isize + dy);
        let size = self.size() as isize;
        (x >= 0 && y >= 0 && x < size && y < size).then_some((x as usize, y as usize))
    }

    /// Turns an ant and walks her one cell on. At the edge of the floor she
    /// turns round and stays where she is.
    fn forward(&self, ant: &mut Ant, turn: u8) {
        match self.ahead(ant, turn) {
            Some((x, y)) => {
                (ant.x, ant.y) = (x, y);
                ant.heading = (ant.heading + turn) % 8;
            }
            None => ant.heading = (ant.heading + 4) % 8,
        }
    }

    /// One cell towards the nest, along the straight line from where she
    /// turned for home, so that ants from one place all walk one trail.
    fn head_home(&self, ant: &mut Ant) {
        let (nest_x, nest_y) = self.floor.nest_cell();
        let (dx, dy) = (
            nest_x as isize - ant.x as isize,
            nest_y as isize - ant.y as isize,
        );
        if dx == 0 && dy == 0 {
            return;
        }
        let along = if dx.abs() >= dy.abs() {
            (dx.signum(), 0)
        } else {
            (0, dy.signum())
        };
        // How far off the line a step would leave her
        let line = (
            nest_x as isize - ant.from.0 as isize,
            nest_y as isize - ant.from.1 as isize,
        );
        let off = |step: (isize, isize)| {
            let x = ant.x as isize + step.0 - ant.from.0 as isize;
            let y = ant.y as isize + step.1 - ant.from.1 as isize;
            (line.0 * y - line.1 * x).abs()
        };
        let slanted = (dx.signum(), dy.signum());
        let step = if off(slanted) < off(along) {
            slanted
        } else {
            along
        };
        ant.x = (ant.x as isize + step.0) as usize;
        ant.y = (ant.y as isize + step.1) as usize;
    }

    /// An ant with no fungus in her may catch a spore from the cell she is
    /// on.
    fn exposed<R: Rng>(&mut self, ant: &mut Ant, rng: &mut R) {
        let at = (ant.x, ant.y);
        let spores = self.spores[at];
        if spores <= 0.0 || ant.infection.is_some() {
            return;
        }
        if rng.gen::<f32>() < 1.0 - (-spores).exp() {
            ant.infection = Some(self.infection(self.kind[at], rng));
            self.tally.infections += 1;
        }
    }
}
