//! The air under the trees: whether it rains today, and how damp it is.
//!
//! A stalk grows out of a dead ant only in air that is close to saturated, so
//! this sky deals out one thing by the day, and that is humidity.

use std::f32::consts::TAU;

use rand::Rng;

const DAYS_IN_YEAR: f32 = 365.0;
/// The day of the year the wet season peaks on.
const WETTEST: f32 = 200.0;
/// How much damper the air is on a day with rain.
const RAIN: f32 = 0.2;

/// The weather of a forest, as averages over the year.
#[derive(Clone, Debug, PartialEq)]
pub struct Climate {
    /// Days with rain in a year.
    pub rainy_days: f32,
    /// How damp the air near the ground is at noon on a day without rain,
    /// from 0 to 1.
    pub humidity: f32,
    /// Where in the year the rain falls: 0 spreads it evenly, 1 leaves the
    /// middle of the dry season without any.
    pub wet_season: f32,
}

impl Default for Climate {
    /// A rainforest: rain on more than half the days, and a dry season that is
    /// only less wet.
    fn default() -> Self {
        Self {
            rainy_days: 200.0,
            humidity: 0.72,
            wet_season: 0.5,
        }
    }
}

/// One day's weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub rain: bool,
    /// How damp the air near the ground is, from 0 to 1.
    pub humidity: f32,
}

impl Climate {
    /// Draws the weather for one day of the year, counted from 1 January.
    pub fn day<R: Rng>(&self, day_of_year: u32, rng: &mut R) -> Day {
        let turn = (TAU * (day_of_year as f32 - WETTEST) / DAYS_IN_YEAR).cos();
        let chance =
            self.rainy_days / DAYS_IN_YEAR * (1.0 + self.wet_season.clamp(0.0, 1.0) * turn);
        let rain = rng.gen::<f32>() < chance;
        let humidity = self.humidity + if rain { RAIN } else { 0.0 };
        Day {
            rain,
            humidity: humidity.clamp(0.0, 1.0),
        }
    }
}
