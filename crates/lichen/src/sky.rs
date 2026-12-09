//! The sky over a rock: when it rains, how long, and how often there is dew.
//!
//! The weather the mycelium grows under drifts slowly and rains seldom, which
//! suits something that lives in damp soil. A lichen lives by the single
//! shower, so it gets a sky of its own that deals out showers and dew by the
//! day. The seasons are the shared ones.

use std::f32::consts::TAU;

use mycorust_world::Season;
use rand::Rng;

const DAYS_IN_YEAR: f32 = 365.0;
/// The day of the year the rain peaks on when it leans towards winter.
const MIDWINTER: f32 = 15.0;
/// The day of the year the air is warmest on.
const WARMEST: f32 = 200.0;
/// The day of the year day and night are equal on, in spring.
const EQUINOX: f32 = 80.0;
/// Hours the longest day is longer than twelve.
const DAYLIGHT_SWING: f32 = 4.0;

/// The weather of a place, as averages over the year.
#[derive(Clone, Debug, PartialEq)]
pub struct Climate {
    pub showers_per_year: f32,
    /// How long one shower lasts, in hours.
    pub shower_hours: f32,
    /// Share of rainless nights that leave dew.
    pub dew_nights: f32,
    /// How long the dew lies, in hours.
    pub dew_hours: f32,
    /// Mean air temperature over the year, in °C.
    pub temperature: f32,
    /// How far midsummer is above the mean, in °C.
    pub swing: f32,
    /// Where in the year the rain falls: 1 puts it all around midwinter, -1
    /// all around midsummer, 0 spreads it evenly.
    pub winter_rain: f32,
}

impl Default for Climate {
    /// A mild, wet coast: a shower on two days in five, all year round.
    fn default() -> Self {
        Self {
            showers_per_year: 150.0,
            shower_hours: 3.0,
            dew_nights: 0.3,
            dew_hours: 3.0,
            temperature: 10.0,
            swing: 7.0,
            winter_rain: 0.0,
        }
    }
}

/// One day's weather.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub season: Season,
    pub showers: u32,
    /// How long each of the day's showers lasts, in hours.
    pub shower_hours: f32,
    /// Hours of dew at the end of the night, 0 on a night without.
    pub dew_hours: f32,
    /// Air temperature, in °C.
    pub temperature: f32,
    /// Hours of daylight.
    pub daylight: f32,
}

impl Day {
    /// Whether anything wets the rock today.
    pub fn is_wet(&self) -> bool {
        self.showers > 0 || self.dew_hours > 0.0
    }
}

impl Climate {
    /// Draws the weather of this many years, a day at a time.
    pub fn years<R: Rng>(&self, years: u32, rng: &mut R) -> Vec<Day> {
        (0..years * 365)
            .map(|date| self.day(date % 365, rng))
            .collect()
    }

    /// Draws the weather for one day of the year, counted from 1 January.
    pub fn day<R: Rng>(&self, day_of_year: u32, rng: &mut R) -> Day {
        let date = day_of_year as f32;
        let turn = |from: f32| (TAU * (date - from) / DAYS_IN_YEAR).cos();
        let rain = self.showers_per_year / DAYS_IN_YEAR
            * (1.0 + self.winter_rain.clamp(-1.0, 1.0) * turn(MIDWINTER));
        let showers = poisson(rain, rng);
        let dew = showers == 0 && rng.gen::<f32>() < self.dew_nights;
        Day {
            season: season(day_of_year),
            showers,
            shower_hours: self.shower_hours,
            dew_hours: if dew { self.dew_hours } else { 0.0 },
            temperature: self.temperature + self.swing * turn(WARMEST),
            daylight: 12.0 + DAYLIGHT_SWING * (TAU * (date - EQUINOX) / DAYS_IN_YEAR).sin(),
        }
    }
}

fn season(day_of_year: u32) -> Season {
    match day_of_year % 365 {
        59..=150 => Season::Spring,
        151..=242 => Season::Summer,
        243..=333 => Season::Autumn,
        _ => Season::Winter,
    }
}

/// How many times something that happens `mean` times on average happens this
/// once.
pub(crate) fn poisson<R: Rng>(mean: f32, rng: &mut R) -> u32 {
    if mean <= 0.0 {
        return 0;
    }
    let floor = (-(mean as f64)).exp();
    let mut product = rng.gen::<f64>();
    let mut count = 0;
    while product > floor {
        product *= rng.gen::<f64>();
        count += 1;
    }
    count
}
