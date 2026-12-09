//! The lichens: what they are and the numbers they live by.

/// The shape a lichen grows in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A crust, pressed so close to the rock it cannot be lifted off.
    Crustose,
    /// Leafy lobes lying on the rock.
    Foliose,
    /// A small shrub or beard, held to the rock at one point.
    Fruticose,
}

/// What the fungus keeps inside it to make its food.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Partner {
    /// A green alga. Damp air alone is enough to wake it.
    Alga,
    /// A cyanobacterium. It needs liquid water, and it fixes nitrogen.
    Cyanobacterium,
}

/// How a lichen gets to new rock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Propagule {
    /// Crumbs of the whole lichen, both partners together. They fall close by.
    Fragments,
    /// Spores of the fungus alone. They travel far and must find the partner
    /// where they land.
    Spores,
}

/// One kind of lichen. Rates are per hour, in thousandths of the carbon it
/// takes to build one cell, at 10 °C.
#[derive(Clone, Debug, PartialEq)]
pub struct Species {
    pub name: String,
    pub form: Form,
    pub partner: Partner,
    pub propagule: Propagule,
    /// Carbon made in an hour of daylight while damp, in full light and clean
    /// air.
    pub photosynthesis: f32,
    /// Carbon burnt in every wet hour, light or dark.
    pub respiration: f32,
    /// Carbon lost each time rain wets it from dry.
    pub rewetting: f32,
    /// Hours it stays wet after the rain stops, on ordinary rock at 10 °C.
    pub storage: f32,
    /// Share of its photosynthesis left while it is soaked through, when water
    /// fills the spaces the air should reach the partner by.
    pub soaked: f32,
    /// Share of a dewy night's hours it is awake for.
    pub dew: f32,
    /// Light at which its photosynthesis stops rising, on the scale of a
    /// surface's exposure.
    pub light_saturation: f32,
    /// Share of the difference in savings two neighbouring cells of one
    /// thallus even out in a wet day.
    pub sharing: f32,
    /// How well it grows over other lichens.
    pub reach: f32,
    /// How well it resists being grown over.
    pub hold: f32,
    /// Smoke at which its photosynthesis stops.
    pub tolerance: f32,
    /// What ammonia in the air does to its photosynthesis: the share it gains
    /// in air full of it, or loses if this is below 0. Lichens that gain are
    /// called nitrophytes, those that lose acidophytes.
    pub ammonia: f32,
    /// Cells a thallus needs before it sends anything out.
    pub maturity: u32,
    /// Fragments a mature thallus sends out per cell per year, or ten times
    /// as many spores.
    pub fecundity: f32,
    /// Soil it makes of the rock under it, per cell and wet hour, on the scale
    /// of the rates.
    pub weathering: f32,
}

impl Species {
    /// Four invented lichens, one for each way of living the engine tells
    /// apart. They are not real species.
    pub fn defaults() -> Vec<Species> {
        vec![
            Species::map_crust(),
            Species::sun_rosette(),
            Species::old_beard(),
            Species::rain_jelly(),
        ]
    }

    /// A slow crust that asks for little and stands sun, drought and dirty
    /// air of either kind.
    pub fn map_crust() -> Species {
        Species {
            name: "Map crust".into(),
            form: Form::Crustose,
            partner: Partner::Alga,
            propagule: Propagule::Spores,
            photosynthesis: 2.6,
            respiration: 0.2,
            rewetting: 0.6,
            storage: 2.0,
            soaked: 0.5,
            dew: 0.3,
            light_saturation: 0.9,
            sharing: 0.012,
            reach: 0.1,
            hold: 0.7,
            tolerance: 0.9,
            ammonia: 0.0,
            maturity: 12,
            fecundity: 0.001,
            weathering: 0.03,
        }
    }

    /// A leafy rosette: the quickest of the four on rock that holds water, the
    /// readiest to grow over a neighbour, and the one that ammonia feeds.
    pub fn sun_rosette() -> Species {
        Species {
            name: "Sun rosette".into(),
            form: Form::Foliose,
            partner: Partner::Alga,
            propagule: Propagule::Fragments,
            photosynthesis: 4.6,
            respiration: 0.42,
            rewetting: 12.5,
            storage: 8.0,
            soaked: 0.3,
            dew: 0.5,
            light_saturation: 0.6,
            sharing: 0.15,
            reach: 0.85,
            hold: 0.5,
            tolerance: 0.5,
            ammonia: 1.0,
            maturity: 40,
            fecundity: 0.01,
            weathering: 0.015,
        }
    }

    /// A beard that lives on dew more than on rain, on open rock, and dies in
    /// dirty air, smoke and ammonia alike.
    pub fn old_beard() -> Species {
        Species {
            name: "Old beard".into(),
            form: Form::Fruticose,
            partner: Partner::Alga,
            propagule: Propagule::Fragments,
            photosynthesis: 4.8,
            respiration: 0.4,
            rewetting: 7.5,
            storage: 3.0,
            soaked: 0.4,
            dew: 1.0,
            light_saturation: 0.7,
            sharing: 0.12,
            reach: 0.6,
            hold: 0.85,
            tolerance: 0.25,
            ammonia: -3.0,
            maturity: 30,
            fecundity: 0.015,
            weathering: 0.005,
        }
    }

    /// A jelly lichen with a cyanobacterium, at home in the shade: it swells
    /// in long rain, sleeps through dew, and leaves nitrogen behind. Dirty air
    /// of either kind kills it first.
    pub fn rain_jelly() -> Species {
        Species {
            name: "Rain jelly".into(),
            form: Form::Foliose,
            partner: Partner::Cyanobacterium,
            propagule: Propagule::Fragments,
            photosynthesis: 1.4,
            respiration: 0.2,
            rewetting: 6.0,
            storage: 12.0,
            soaked: 1.0,
            dew: 0.0,
            light_saturation: 0.2,
            sharing: 0.1,
            reach: 0.3,
            hold: 0.2,
            tolerance: 0.15,
            ammonia: -4.0,
            maturity: 30,
            fecundity: 0.015,
            weathering: 0.015,
        }
    }
}
