//! What one day does to one cell of lichen.
//!
//! A lichen earns carbon only while it is wet and lit, burns it whenever it is
//! wet, and pays once more every time rain wakes it from dry. Whether a day
//! leaves it richer or poorer depends on how the wet hours fall, which is why
//! the same yearly rain can feed a lichen or starve it.

use crate::sky::Day;
use crate::species::{Partner, Species};

/// Cells of lichen one unit of a species' rates builds.
pub(crate) const CARBON: f32 = 1e-3;
/// The air temperature the species' rates are given at, in °C.
const REFERENCE: f32 = 10.0;
/// The temperature photosynthesis is fastest at, and how far from it it
/// stops, in °C.
const BEST: f32 = 12.0;
const RANGE: f32 = 20.0;
/// Respiration doubles for every this many °C.
const DOUBLING: f32 = 10.0;
/// How fast rock with no exposure at all still dries, next to the 1 that
/// full exposure adds.
const STILL_AIR: f32 = 0.4;
/// How much water rock with nothing to hold it by still keeps, next to the 1
/// that the best hollow adds.
const BARE_FACE: f32 = 0.5;
/// Share of the dew hours that fall after sunrise.
const DEW_IN_LIGHT: f32 = 0.5;
/// Hours of a lichen's water storage that an hour of rain fills. A thick
/// lichen holds more and takes longer to fill, so a short shower leaves it
/// half dry.
const FILLING: f32 = 8.0;
const HOURS: f32 = 24.0;

/// One cell's day, in cells of lichen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Carbon {
    pub gain: f32,
    pub loss: f32,
    /// Hours the cell was awake for.
    pub wet_hours: f32,
}

impl Carbon {
    pub fn net(&self) -> f32 {
        self.gain - self.loss
    }
}

/// A species' rates on one day, with the weather worked in.
pub(crate) struct Rates {
    fix: f32,
    burn: f32,
    rewet: f32,
    storage: f32,
    soaked: f32,
    light_saturation: f32,
    tolerance: f32,
    ammonia: f32,
    dryness: f32,
    lit: f32,
    showers: f32,
    shower_hours: f32,
    dew_hours: f32,
    /// Whether the day wakes this species at all.
    pub active: bool,
}

impl Rates {
    pub fn new(species: &Species, day: &Day) -> Self {
        let warmth = day.temperature - REFERENCE;
        let off_best = (day.temperature - BEST) / RANGE;
        let dew_hours = match species.partner {
            Partner::Alga => day.dew_hours * species.dew,
            Partner::Cyanobacterium => 0.0,
        };
        let filled = 1.0 - (-day.shower_hours * FILLING / species.storage.max(1e-3)).exp();
        Self {
            fix: species.photosynthesis * CARBON * (1.0 - off_best * off_best).max(0.0),
            burn: species.respiration * CARBON * 2f32.powf(warmth / DOUBLING),
            rewet: species.rewetting * CARBON,
            storage: species.storage * filled,
            soaked: species.soaked,
            light_saturation: species.light_saturation,
            tolerance: species.tolerance,
            ammonia: species.ammonia,
            dryness: (1.0 + warmth / RANGE).clamp(0.25, 2.5),
            lit: day.daylight / HOURS,
            showers: day.showers as f32,
            shower_hours: day.shower_hours,
            dew_hours,
            active: day.showers > 0 || dew_hours > 0.0,
        }
    }

    /// The day of a cell on rock this exposed and this good at holding water,
    /// in air with this much smoke and ammonia.
    pub fn carbon(&self, exposure: f32, holding: f32, pollution: f32, ammonia: f32) -> Carbon {
        let evaporation = (STILL_AIR + exposure) * self.dryness;
        let shelter = (BARE_FACE + holding) / evaporation;
        // Showers close together run into one another: the lichen never dries
        // between them, and a day has only so many hours.
        let wanted = self.showers * (self.shower_hours + self.storage * shelter);
        let merged = if wanted > HOURS { HOURS / wanted } else { 1.0 };
        let rain_wet = wanted * merged;
        let soaked = self.showers * self.shower_hours * merged;
        let damp = rain_wet - soaked;
        // Dew lies longest where rain does: out of the sun and the wind.
        let dew_wet = (self.dew_hours * shelter).min(HOURS) * (1.0 - rain_wet / HOURS);

        let light = (exposure / self.light_saturation).min(1.0);
        let clean = (1.0 - pollution / self.tolerance).max(0.0);
        let fed = (1.0 + self.ammonia * ammonia).max(0.0);
        let working = self.lit * (damp + self.soaked * soaked) + DEW_IN_LIGHT * dew_wet;
        let wet_hours = rain_wet + dew_wet;
        Carbon {
            gain: self.fix * light * clean * fed * working,
            loss: self.burn * wet_hours + self.rewet * self.showers * merged,
            wet_hours,
        }
    }
}

/// What a day does to one cell of a species on rock this exposed and this
/// good at holding water, in air with this much smoke and ammonia, each from
/// 0 to 1.
pub fn carbon(
    species: &Species,
    day: &Day,
    exposure: f32,
    holding: f32,
    pollution: f32,
    ammonia: f32,
) -> Carbon {
    Rates::new(species, day).carbon(exposure, holding, pollution, ammonia)
}

/// What an average year of the given days does to such a cell.
pub fn yearly(
    species: &Species,
    sky: &[Day],
    exposure: f32,
    holding: f32,
    pollution: f32,
    ammonia: f32,
) -> Carbon {
    let mut year = Carbon::default();
    for day in sky {
        let cell = carbon(species, day, exposure, holding, pollution, ammonia);
        year.gain += cell.gain;
        year.loss += cell.loss;
        year.wet_hours += cell.wet_hours;
    }
    let years = (sky.len() as f32 / 365.0).max(f32::MIN_POSITIVE);
    Carbon {
        gain: year.gain / years,
        loss: year.loss / years,
        wet_hours: year.wet_hours / years,
    }
}
