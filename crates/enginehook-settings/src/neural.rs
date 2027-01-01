//! How strongly NVIDIA's neural rendering (DLSS 5) works: rows of the F10
//! menu under its switch, live. In percent, 100 is the model's own full strength;
//! the last three are for the open-source file alone, whose own numbers they start at.

/// One control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum NeuralKnob {
    Intensity,
    Structure,
    Tone,
    Colour,
    Scale,
    Style,
    Skin,
    Mask,
}

pub const NEURAL_KNOBS: usize = 8;

const fn fives<const N: usize>(from: u16) -> [u16; N] {
    let mut out = [0; N];
    let mut i = 0;
    while i < N {
        out[i] = from + 5 * i as u16;
        i += 1;
    }
    out
}
const TO_100: &[u16] = &fives::<21>(0);
/// Few: with each the model is made anew.
const SIZES: &[u16] = &[25, 33, 50, 67, 75, 85, 100];
/// The model was made with 0, 1 and 2; its file takes up to 10.
const STYLES: &[u16] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

impl NeuralKnob {
    pub const ALL: [NeuralKnob; NEURAL_KNOBS] = [NeuralKnob::Intensity, NeuralKnob::Structure, NeuralKnob::Tone, NeuralKnob::Colour, NeuralKnob::Scale, NeuralKnob::Style, NeuralKnob::Skin, NeuralKnob::Mask];

    /// What a file without its line has, and a row goes back to.
    pub const fn default(self) -> u16 {
        match self {
            NeuralKnob::Style => 2,
            NeuralKnob::Mask => 1,
            _ => 100,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            NeuralKnob::Intensity => "neural_intensity",
            NeuralKnob::Structure => "neural_structure",
            NeuralKnob::Tone => "neural_tone",
            NeuralKnob::Colour => "neural_colour",
            NeuralKnob::Scale => "neural_scale",
            NeuralKnob::Style => "neural_style",
            NeuralKnob::Skin => "neural_skin",
            NeuralKnob::Mask => "neural_mask",
        }
    }

    pub fn by_key(key: &str) -> Option<NeuralKnob> {
        NeuralKnob::ALL.into_iter().find(|knob| knob.key() == key)
    }

    pub const fn label(self) -> &'static str {
        match self {
            NeuralKnob::Intensity => "DLSS 5 strength",
            NeuralKnob::Structure => "DLSS 5 clarity",
            NeuralKnob::Tone => "DLSS 5 contrast",
            NeuralKnob::Colour => "DLSS 5 colours",
            NeuralKnob::Scale => "DLSS 5 working size",
            NeuralKnob::Style => "DLSS 5 style",
            NeuralKnob::Skin => "DLSS 5 skin detail",
            NeuralKnob::Mask => "DLSS 5 auto mask",
        }
    }

    /// At most [`crate::knobs::ABOUT_MAX`] characters.
    pub const fn about(self) -> &'static str {
        match self {
            NeuralKnob::Intensity => "How much of DLSS 5 you see. 100 % is NVIDIA's full look.",
            NeuralKnob::Structure => "Fine detail it adds. Lower it if the picture is too sharp.",
            NeuralKnob::Tone => "Light and dark it adds around things. Lower is softer.",
            NeuralKnob::Colour => "Below 100 % more of the game's own colours stay.",
            NeuralKnob::Scale => "Lower is faster and less fine. Each step takes a moment.",
            NeuralKnob::Style => "Open-source file only. 2 is its own; above 2 is untested.",
            NeuralKnob::Skin => "Open-source file only. Detail on skin, as part of clarity.",
            NeuralKnob::Mask => "Open-source file only. Treats skin apart from the rest.",
        }
    }

    pub const fn choices(self) -> &'static [u16] {
        match self {
            NeuralKnob::Scale => SIZES,
            NeuralKnob::Style => STYLES,
            NeuralKnob::Mask => &[0, 1],
            _ => TO_100,
        }
    }

    /// A whole number between the first choice and the last; the mask is on or off.
    pub fn parse(self, text: &str) -> Option<u16> {
        match (self, text.trim()) {
            (NeuralKnob::Mask, "on") => return Some(1),
            (NeuralKnob::Mask, "off") => return Some(0),
            _ => {}
        }
        let choices = self.choices();
        text.trim().trim_end_matches('%').trim().parse().ok().filter(|value| (choices[0]..=choices[choices.len() - 1]).contains(value))
    }

    pub fn shown(self, value: u16) -> &'static str {
        match self {
            NeuralKnob::Style => crate::cap::kept(value.to_string()),
            NeuralKnob::Mask => crate::words::switch(value != 0),
            _ => crate::cap::kept(format!("{value} %")),
        }
    }
}

/// Every control's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralLook([u16; NEURAL_KNOBS]);

impl Default for NeuralLook {
    fn default() -> Self {
        NeuralLook(NeuralKnob::ALL.map(NeuralKnob::default))
    }
}

impl NeuralLook {
    pub const fn get(&self, knob: NeuralKnob) -> u16 {
        self.0[knob as usize]
    }

    pub const fn set(&mut self, knob: NeuralKnob, value: u16) {
        self.0[knob as usize] = value;
    }

    /// In the order of [`NeuralKnob::ALL`].
    pub const fn values(&self) -> [u16; NEURAL_KNOBS] {
        self.0
    }

    /// One choice forward or back; a number of the file's own goes to its next
    /// neighbour in that direction. The ends meet, as in every row.
    pub fn step(&mut self, knob: NeuralKnob, forward: bool) {
        let (choices, now) = (knob.choices(), self.get(knob));
        let next = if forward {
            choices.iter().copied().find(|v| *v > now).unwrap_or(choices[0])
        } else {
            choices.iter().copied().rfind(|v| *v < now).unwrap_or(choices[choices.len() - 1])
        };
        self.set(knob, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Tab;
    use crate::model::{Applies, Field, Settings};
    use crate::{file, layout};

    #[test]
    fn every_choice_is_written_and_read_back() {
        for (at, knob) in NeuralKnob::ALL.into_iter().enumerate() {
            assert_eq!(knob as usize, at);
            assert!(knob.choices().is_sorted() && knob.choices().contains(&knob.default()), "{knob:?}");
            assert!(knob.about().len() <= crate::knobs::ABOUT_MAX && knob.about().is_ascii(), "{knob:?}");
            assert_eq!(Field::Neural(knob).applies(), Applies::Now);
            assert_eq!(Tab::of(Field::Neural(knob)), Tab::Display);
            for &value in knob.choices() {
                let mut settings = Settings::default();
                settings.neural_look.set(knob, value);
                assert_eq!(file::parse(&file::render(&settings)).expect("parsed"), settings, "{knob:?} {value}");
                let percent = !matches!(knob, NeuralKnob::Style | NeuralKnob::Mask);
                assert!(!percent || layout::value_text(&settings, Field::Neural(knob)) == format!("{value} %"));
            }
        }
    }

    #[test]
    fn a_row_steps_by_five_and_goes_back_to_full() {
        let mut settings = Settings::default();
        let clarity = Field::Neural(NeuralKnob::Structure);
        settings.step(clarity, false);
        assert_eq!(settings.neural_look.get(NeuralKnob::Structure), 95);
        settings.neural_look.set(NeuralKnob::Structure, 42);
        settings.step(clarity, true);
        assert_eq!(settings.neural_look.get(NeuralKnob::Structure), 45);
        settings.reset(clarity);
        assert_eq!(settings, Settings::default());
        let read = file::parse("neural_structure = 42%").expect("parsed");
        assert_eq!(read.neural_look.get(NeuralKnob::Structure), 42);
        let own = Settings::default().neural_look;
        assert_eq!([NeuralKnob::Style, NeuralKnob::Skin, NeuralKnob::Mask].map(|knob| own.get(knob)), [2, 100, 1], "the open-source file's own numbers");
        assert_eq!(file::parse("neural_mask = off").expect("parsed").neural_look.get(NeuralKnob::Mask), 0);
        for bad in ["neural_style = 11", "neural_mask = 2", "neural_structure = 101", "neural_scale = 10", "neural_tone = x"] {
            assert!(file::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_rows_wait_for_the_switch() {
        use crate::menu_view::refused_now;
        let mut settings = Settings::default();
        assert!(refused_now(&settings, Field::Neural(NeuralKnob::Tone)).is_some());
        settings.neural_rendering = true;
        assert_eq!(refused_now(&settings, Field::Neural(NeuralKnob::Tone)), refused_now(&settings, Field::NeuralRendering));
    }
}
