//! How strongly the model works: the rows of the F10 menu, asked for with each
//! picture. Full strength is NVIDIA's own.

/// The menu's numbers in percent, in the order of the settings' `NeuralKnob`:
/// all of it, structure, tone, colour, and the size it works at; then, for a file
/// of its own, its style, the skin's part of the structure, and its mask.
pub type Look = [u16; 8];
/// Full strength, and the open-source file's own numbers.
pub const FULL: Look = [100, 100, 100, 100, 100, 2, 100, 1];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub neural_intensity: f32,
    pub neural_tone: f32,
    pub neural_structure: f32,
    /// How much of its change in colour counts.
    pub neural_colour: f32,
    /// The part of the picture's size the model works at.
    pub neural_scale: f32,
    pub neural_style: f32,
    /// The structure of skin; below nought it follows `neural_structure`.
    pub neural_skin: f32,
    pub neural_mask: bool,
}

impl From<Look> for Options {
    fn from([intensity, structure, tone, colour, scale, style, skin, mask]: Look) -> Self {
        let part = |percent: u16, least: u16| f32::from(percent.clamp(least, 100)) / 100.0;
        Options {
            neural_intensity: part(intensity, 0),
            neural_tone: part(tone, 0),
            neural_structure: part(structure, 0),
            neural_colour: part(colour, 0),
            neural_scale: part(scale, 25),
            neural_style: f32::from(style.min(10)),
            neural_skin: if skin >= 100 { -1.0 } else { part(skin, 0) * part(structure, 0) },
            neural_mask: mask != 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percents_are_parts_and_stay_in_bounds() {
        let full = Options { neural_intensity: 1.0, neural_tone: 1.0, neural_structure: 1.0, neural_colour: 1.0, neural_scale: 1.0, neural_style: 2.0, neural_skin: -1.0, neural_mask: true };
        assert_eq!(Options::from(FULL), full);
        assert_eq!(Options::from([900, 900, 900, 900, 900, 2, 900, 1]), full);
        let low = Options { neural_intensity: 0.5, neural_structure: 0.25, neural_tone: 0.75, neural_colour: 0.0, neural_scale: 0.25, neural_style: 10.0, neural_skin: 0.125, neural_mask: false };
        assert_eq!(Options::from([50, 25, 75, 0, 0, 99, 50, 0]), low);
    }
}
