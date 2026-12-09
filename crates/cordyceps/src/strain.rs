//! The fungus: what one strain of it does with an ant.

/// One strain of the fungus. A forager that catches a spore carries the
/// strain of the dead ant the spore fell from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strain {
    /// Days from the spore to the death of the ant, give or take a quarter.
    pub incubation: f32,
    /// Share of its ants it drives off to climb and bite before they die. The
    /// others die wherever they are: in the nest, or on the ground.
    pub drives: f32,
    /// Steps a driven ant walks about for before noon, when she bites.
    pub stray: u32,
    /// How high above the ground she bites, in metres.
    pub height: f32,
    /// Days a ripe stalk sheds spores for.
    pub sheds: u32,
    /// Spores it sheds in a damp night, as the chance of catching one that
    /// an ant would run crossing a single cell with all of them on it.
    pub spores: f32,
}

impl Default for Strain {
    /// Three weeks in the ant, a morning's walk away from the others, a leaf
    /// a hand's width above the ground, and a few spores a night for eight
    /// months.
    fn default() -> Self {
        Self {
            incubation: 20.0,
            drives: 1.0,
            stray: 12,
            height: 0.25,
            sheds: 240,
            spores: 0.01,
        }
    }
}
