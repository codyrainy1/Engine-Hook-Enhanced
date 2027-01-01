//! What is written to a PlayStation pad: its output report over USB and over
//! Bluetooth. The layouts are the pads' own, as the Linux driver
//! (`drivers/hid/hid-playstation.c`) and SDL (`SDL_hidapi_ps5.c`) name them:
//! one block of settings, the same on both links, after a head that differs,
//! and over Bluetooth a CRC-32 at the end.

use crate::motors::Motors;
use crate::trigger::{Side, Trigger};
use super::Sony;
use super::trigger::encode;

/// What the pad is to do now. Two of these that are equal need no report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Out {
    pub motors: Motors,
    /// The light bar's red, green and blue; `None`: the pad's own light stays.
    pub light: Option<[u8; 3]>,
    /// The effect of each trigger, by [`Side`]. The trigger levels in `motors`
    /// go nowhere: the title's PS5 build gives a trigger effects alone.
    pub triggers: [Trigger; 2],
    /// The title's haptics are playing on the pad's audio endpoint, which
    /// takes over the grip actuators: send no rumble-emulation bits.
    pub haptics: bool,
    /// A DualSense on Bluetooth plays sound: through its own speaker, or back
    /// through its jack. `None`: nothing is said of it.
    pub speaker: Option<bool>,
}

/// The light a pad shows: the title's colour over the player's own, unless
/// the player wants no light written (`own` is `None`) or not the title's.
pub(super) fn shown(own: Option<[u8; 3]>, title: Option<[u8; 3]>, title_on: bool) -> Option<[u8; 3]> {
    own.map(|own| title.filter(|_| title_on).unwrap_or(own))
}

/// The least time between two reports that only change the light: 30 a
/// second. A light the title pulses changes at every one of its updates, and
/// each report takes its time on the way to the pad.
pub(super) const LIGHT_EVERY: std::time::Duration = std::time::Duration::from_millis(33);

/// Whether a report goes out now, `sent` being what the pad does and
/// `wanted` what it is to do. A light alone waits for its turn, and the
/// newest colour goes then; motors never wait, and take the newest colour
/// along. `since_light`: how long ago a report last changed the light.
pub(super) fn due(sent: &Out, wanted: &Out, since_light: Option<std::time::Duration>) -> bool {
    if wanted == sent {
        return false;
    }
    wanted.light == sent.light
        || Out { light: sent.light, ..*wanted } != *sent
        || since_light.is_none_or(|since| since >= LIGHT_EVERY)
}

/// The attempts at a report that did not go out. What failed is not taken as
/// done: it is tried again, first after 100 ms, then after twice as long each
/// time up to 3.2 s, because a write that times out holds up the pad's reader.
#[derive(Default)]
pub(super) struct Attempts(u32);

impl Attempts {
    pub fn went(&mut self, out: bool) {
        self.0 = if out { 0 } else { self.0.saturating_add(1) };
    }

    /// Whether the next report may go, `since` the last attempt.
    pub fn may(&self, since: Option<std::time::Duration>) -> bool {
        let wait = |failed: u32| std::time::Duration::from_millis(100 << (failed - 1).min(5));
        self.0 == 0 || since.is_none_or(|since| since >= wait(self.0))
    }
}

pub(super) fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = !0u32;
    for byte in parts.iter().flat_map(|p| p.iter()) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// A Bluetooth output report: the length the pad takes, CRC in bytes 74..78.
const BLUETOOTH: usize = 78;

/// The DualSense's flags: which parts of the block the pad is to take.
mod dualsense {
    /// The two grip motors, as plain rumble.
    pub const RUMBLE: u8 = 0x03;
    pub const RIGHT_TRIGGER: u8 = 0x04;
    pub const LEFT_TRIGGER: u8 = 0x08;
    /// Where the block has the grip motors (right, then left) and the 11
    /// bytes of each trigger's effect.
    pub const MOTORS: usize = 2;
    pub const RIGHT_EFFECT: usize = 10;
    pub const LEFT_EFFECT: usize = 21;
    /// The second flags, and in them: the light bar is set, the player's
    /// lights are set.
    pub const FLAGS_1: usize = 1;
    pub const LIGHT_BAR: u8 = 0x04;
    pub const PLAYER_LIGHTS: u8 = 0x10;
    /// The third flags, and in them: the light's start is set. The start
    /// "fade out" ends the blue glow a pad shows by itself on Bluetooth,
    /// which would lie over the colour; the Linux driver sends it once too,
    /// in a report before the first colour.
    pub const FLAGS_2: usize = 38;
    pub const LIGHT_START: u8 = 0x02;
    pub const START: usize = 41;
    pub const FADE_OUT: u8 = 0x02;
    /// The five small lights under the touchpad, one bit each. The console
    /// centres the player's number on them: the first player is the middle one
    /// (the Linux driver's note on the PlayStation 5; SDL does the same).
    pub const PLAYERS: usize = 43;
    pub const FIRST_PLAYER: u8 = 0x04;
    pub const COLOUR: usize = 44;
    /// The sound: that its path is set (first flags), the speaker's loudness
    /// and its preamplifier, and where the block has them.
    pub const SOUND_PATH: u8 = 0x80;
    pub const SPEAKER_LOUDNESS: u8 = 0x20;
    pub const LOUDNESS: usize = 5;
    pub const PATH: usize = 7;
    pub const TO_SPEAKER: u8 = 3 << 4;
    /// In the second flags.
    pub const PREAMP_SET: u8 = 0x80;
    pub const PREAMP: usize = 37;
    /// The least the block is long: up to the light's blue.
    pub const BLOCK: usize = 47;
}

/// The DualShock 4's block: the flag for its light, and where the colour is.
mod dualshock4 {
    pub const LIGHT_BAR: u8 = 0x02;
    pub const COLOUR: usize = 5;
}

/// An empty output report of `pad` with its head, and where its block starts.
/// `length` is what the pad's descriptor says a report is long.
fn head(pad: Sony, bluetooth: bool, length: usize) -> (Vec<u8>, usize) {
    let (head, least): (&[u8], usize) = match (pad, bluetooth) {
        (Sony::DualSense, false) => (&[0x02], 1 + dualsense::BLOCK),
        (Sony::DualSense, true) => (&[0x31, 0x00, 0x10], BLUETOOTH),
        (Sony::DualShock4, false) => (&[0x05], 32),
        (Sony::DualShock4, true) => (&[0x11, 0xC0, 0x00], BLUETOOTH),
    };
    let mut r = vec![0u8; if bluetooth { BLUETOOTH } else { length.max(least) }];
    r[..head.len()].copy_from_slice(head);
    (r, head.len())
}

/// The report with its CRC, where the link wants one, and its full length.
fn sealed(mut r: Vec<u8>, bluetooth: bool, length: usize) -> Vec<u8> {
    if bluetooth {
        let crc = crc32(&[&[0xA2], &r[..BLUETOOTH - 4]]);
        r[BLUETOOTH - 4..].copy_from_slice(&crc.to_le_bytes());
        r.resize(length.max(BLUETOOTH), 0);
    }
    r
}

/// The report that goes before the first colour, alone, where the pad needs
/// one: the DualSense's own glow ends.
pub(super) fn light_start(pad: Sony, bluetooth: bool, length: usize) -> Option<Vec<u8>> {
    if pad != Sony::DualSense {
        return None;
    }
    let (mut r, block) = head(pad, bluetooth, length);
    r[block + dualsense::FLAGS_2] = dualsense::LIGHT_START;
    r[block + dualsense::START] = dualsense::FADE_OUT;
    Some(sealed(r, bluetooth, length))
}

/// The output report that makes `pad` do `out`. The DualShock 4 takes no
/// trigger effect: its grip motors do what they did, the rest goes nowhere.
pub(super) fn report(pad: Sony, bluetooth: bool, length: usize, out: &Out) -> Vec<u8> {
    let Motors { low, high, .. } = out.motors;
    let (low, high) = ((low >> 8) as u8, (high >> 8) as u8);
    let (mut r, block) = head(pad, bluetooth, length);
    let b = &mut r[block..];
    match pad {
        Sony::DualSense => {
            // With the haptics player driving the actuators, the title's grip
            // motors are mixed into its haptic stream as a hum instead. Leave
            // the rumble-emulation bits and bytes clear; trigger effects and
            // the light bar still go out normally. An off trigger is said to be
            // off: a pad that is told nothing keeps the effect it had, and the
            // resistance of a weapon stayed behind.
            let mut flags = if out.haptics { 0 } else { dualsense::RUMBLE };
            if !out.haptics {
                b[dualsense::MOTORS] = high;
                b[dualsense::MOTORS + 1] = low;
            }
            let effect = |side: Side| encode(out.triggers[side as usize]);
            flags |= dualsense::RIGHT_TRIGGER | dualsense::LEFT_TRIGGER;
            b[dualsense::RIGHT_EFFECT..][..11].copy_from_slice(&effect(Side::Right));
            b[dualsense::LEFT_EFFECT..][..11].copy_from_slice(&effect(Side::Left));
            if let Some(speaker) = out.speaker.filter(|_| bluetooth) {
                flags |= dualsense::SOUND_PATH;
                if speaker {
                    flags |= dualsense::SPEAKER_LOUDNESS;
                    b[dualsense::LOUDNESS] = 0x64;
                    b[dualsense::PATH] = dualsense::TO_SPEAKER;
                    b[dualsense::FLAGS_1] |= dualsense::PREAMP_SET;
                    b[dualsense::PREAMP] = 0x02;
                }
            }
            b[0] = flags;
            if let Some(colour) = out.light {
                b[dualsense::FLAGS_1] |= dualsense::LIGHT_BAR | dualsense::PLAYER_LIGHTS;
                b[dualsense::PLAYERS] = dualsense::FIRST_PLAYER;
                b[dualsense::COLOUR..][..3].copy_from_slice(&colour);
            }
        }
        Sony::DualShock4 => {
            b[0] = 0x01;
            b[3] = high;
            b[4] = low;
            if let Some(colour) = out.light {
                b[0] |= dualshock4::LIGHT_BAR;
                b[dualshock4::COLOUR..][..3].copy_from_slice(&colour);
            }
        }
    }
    sealed(r, bluetooth, length)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grips(low: u16, high: u16) -> Out {
        Out { motors: Motors { low, high, ..Motors::OFF }, ..Out::default() }
    }

    #[test]
    fn the_crc_is_ieee_crc_32() {
        assert_eq!(crc32(&[b"1234", b"56789"]), 0xCBF4_3926);
    }

    #[test]
    fn reports_put_the_grip_motors_where_the_pads_read_them() {
        let r = report(Sony::DualSense, false, 48, &grips(0xFF00, 0x8000));
        assert_eq!(r.len(), 48);
        assert_eq!(&r[..5], &[0x02, 0x0F, 0x00, 0x80, 0xFF]);
        let r = report(Sony::DualShock4, false, 32, &grips(0x1000, 0x2000));
        assert_eq!(r.len(), 32);
        assert_eq!(&r[..6], &[0x05, 0x01, 0x00, 0x00, 0x20, 0x10]);
        for pad in [Sony::DualSense, Sony::DualShock4] {
            for length in [78, 547] {
                let r = report(pad, true, length, &grips(0xFFFF, 0));
                assert_eq!(r.len(), length);
                let crc = crc32(&[&[0xA2], &r[..74]]);
                assert_eq!(&r[74..78], &crc.to_le_bytes());
                assert!(r[78..].iter().all(|&b| b == 0));
            }
        }
        let r = report(Sony::DualSense, true, 547, &grips(0xFFFF, 0));
        assert_eq!(&r[..7], &[0x31, 0x00, 0x10, 0x0F, 0x00, 0x00, 0xFF]);
        let r = report(Sony::DualShock4, true, 547, &grips(0xFFFF, 0));
        assert_eq!(&r[..8], &[0x11, 0xC0, 0x00, 0x01, 0x00, 0x00, 0x00, 0xFF]);
    }

    #[test]
    fn the_speaker_is_opened_and_given_back_over_bluetooth_alone() {
        let out = |speaker| Out { haptics: true, speaker, light: Some([1, 2, 3]), ..Out::default() };
        let r = report(Sony::DualSense, true, 78, &out(Some(true)));
        assert_eq!((r[3], r[4], r[3 + 5], r[3 + 7], r[3 + 37]), (0xAC, 0x94, 0x64, 0x30, 0x02));
        assert_eq!(&r[74..78], &crc32(&[&[0xA2], &r[..74]]).to_le_bytes());
        let r = report(Sony::DualSense, true, 78, &out(Some(false)));
        assert_eq!((r[3], r[4], r[3 + 7]), (0x8C, 0x14, 0x00), "back to the jack");
        let r = report(Sony::DualSense, true, 78, &out(None));
        assert_eq!((r[3], r[4]), (0x0C, 0x14));
        let r = report(Sony::DualSense, false, 48, &out(Some(true)));
        assert_eq!((r[1], r[2]), (0x0C, 0x14), "the cable has an audio device of its own");
    }

    #[test]
    fn the_triggers_do_the_ordered_effects_alone_and_never_wait() {
        let weapon = Trigger::Weapon { start: 2, end: 6, strength: 8 };
        let motors = Motors { left: u16::MAX, right: u16::MAX, ..Motors::OFF };
        let out = Out { motors, triggers: [Trigger::Off, weapon], ..Out::default() };
        for (bluetooth, block) in [(false, 1), (true, 3)] {
            let r = report(Sony::DualSense, bluetooth, 78, &out);
            assert_eq!(r[block + 10..][..11], encode(weapon), "right");
            assert_eq!(r[block + 21..][..11], encode(Trigger::Off), "left: a motor level is no effect");
            assert_eq!(r[block] & 0x0C, 0x0C, "and the pad is told to take them");
        }
        let lit = Out { light: Some([1, 2, 3]), ..Out::default() };
        let pulled = Out { light: Some([3, 2, 1]), triggers: [weapon, Trigger::Off], ..Out::default() };
        assert!(due(&lit, &pulled, Some(std::time::Duration::ZERO)));
        assert_eq!(report(Sony::DualShock4, false, 32, &out), report(Sony::DualShock4, false, 32, &Out::default()));
    }

    #[test]
    fn a_report_that_failed_is_tried_again_at_growing_distances() {
        let ms = std::time::Duration::from_millis;
        let mut attempts = Attempts::default();
        assert!(attempts.may(None) && attempts.may(Some(ms(0))), "nothing failed: no wait");
        attempts.went(false);
        assert!(!attempts.may(Some(ms(99))) && attempts.may(Some(ms(100))));
        attempts.went(false);
        assert!(!attempts.may(Some(ms(199))) && attempts.may(Some(ms(200))));
        for _ in 0..40 {
            attempts.went(false);
        }
        assert!(!attempts.may(Some(ms(3199))) && attempts.may(Some(ms(3200))));
        attempts.went(true);
        assert!(attempts.may(Some(ms(0))));
    }

    #[test]
    fn the_titles_colour_lies_over_the_players_own_where_the_player_lets_it() {
        let (own, title) = (Some([0, 0, 0x80]), Some([0xFF, 0, 0]));
        assert_eq!(shown(own, title, true), title);
        assert_eq!(shown(own, None, true), own, "the title gave the light back");
        assert_eq!(shown(own, title, false), own, "the title's lights are off");
        assert_eq!(shown(None, title, true), None, "the light bar is never touched");
    }

    #[test]
    fn a_light_alone_waits_its_turn_and_motors_never_wait() {
        use std::time::Duration;
        let light = |colour| Out { light: Some(colour), ..Out::default() };
        let (red, blue) = (light([0xFF, 0, 0]), light([0, 0, 0xFF]));
        assert!(!due(&red, &red, None), "nothing changed");
        assert!(due(&red, &blue, None), "the first light");
        assert!(!due(&red, &blue, Some(Duration::from_millis(5))));
        assert!(!due(&red, &blue, Some(LIGHT_EVERY - Duration::from_millis(1))));
        assert!(due(&red, &blue, Some(LIGHT_EVERY)));
        let shaking = Out { motors: Motors { low: 9, ..Motors::OFF }, ..blue };
        assert!(due(&red, &shaking, Some(Duration::ZERO)), "a motor takes the newest colour along");
        assert!(due(&red, &Out { motors: shaking.motors, ..red }, Some(Duration::ZERO)));
    }

    #[test]
    fn the_light_bar_and_the_players_light_lie_where_each_pad_reads_them() {
        let out = Out { light: Some([0x11, 0x22, 0x33]), ..Out::default() };
        for (bluetooth, block) in [(false, 1), (true, 3)] {
            let r = report(Sony::DualSense, bluetooth, 78, &out);
            assert_eq!((r[block + 1], &r[block + 44..block + 47]), (0x14, &[0x11, 0x22, 0x33][..]));
            assert_eq!(r[block + 43], 0x04, "the middle one of five");
            assert_eq!((r[block + 38], r[block + 41]), (0, 0));
            let r = report(Sony::DualShock4, bluetooth, 78, &out);
            assert_eq!((r[block], &r[block + 5..block + 8]), (0x03, &[0x11, 0x22, 0x33][..]));
        }
        // No light chosen: the pad is not told about its lights at all.
        let plain = report(Sony::DualSense, false, 48, &Out::default());
        assert_eq!((plain[2], plain[39], plain[42], &plain[44..48]), (0, 0, 0, &[0, 0, 0, 0][..]));
        assert_eq!(report(Sony::DualShock4, false, 32, &Out::default())[1], 0x01);
    }

    #[test]
    fn the_dualsenses_own_glow_ends_in_a_report_that_does_nothing_else() {
        for (bluetooth, block) in [(false, 1), (true, 3)] {
            let r = light_start(Sony::DualSense, bluetooth, 78).unwrap();
            assert_eq!((r[block + 38], r[block + 41]), (0x02, 0x02));
            let end = if bluetooth { 74 } else { 78 };
            assert_eq!(r[block..end].iter().filter(|&&b| b != 0).count(), 2);
            if bluetooth {
                assert_eq!(r[74..78], crc32(&[&[0xA2], &r[..74]]).to_le_bytes());
            }
            assert_eq!(light_start(Sony::DualShock4, bluetooth, 78), None);
        }
    }

    #[test]
    fn haptic_streaming_clears_rumble_bits_but_keeps_triggers_and_light() {
        let weapon = Trigger::Weapon { start: 2, end: 6, strength: 8 };
        let out = Out {
            motors: Motors { low: 0xFF00, high: 0x8000, left: u16::MAX, right: u16::MAX },
            light: Some([0x11, 0x22, 0x33]),
            triggers: [Trigger::Off, weapon],
            haptics: true,
            speaker: None,
        };
        for (bluetooth, block) in [(false, 1), (true, 3)] {
            let r = report(Sony::DualSense, bluetooth, 78, &out);
            assert_eq!(r[block], dualsense::RIGHT_TRIGGER | dualsense::LEFT_TRIGGER, "no rumble bits; both triggers are said");
            assert_eq!((r[block + 2], r[block + 3]), (0, 0), "grip motor bytes stay clear");
            assert_eq!(r[block + 10..][..11], encode(weapon), "right trigger effect kept");
            assert_eq!(r[block + 21..][..11], encode(Trigger::Off), "the left one is let go, and its motor rests");
            assert_eq!(r[block + 1], dualsense::LIGHT_BAR | dualsense::PLAYER_LIGHTS, "light bar still set");
            assert_eq!(&r[block + 44..block + 47], &[0x11, 0x22, 0x33]);
        }
        let quiet = report(Sony::DualSense, false, 48, &Out { haptics: true, ..Out::default() });
        assert_eq!(quiet[1], dualsense::RIGHT_TRIGGER | dualsense::LEFT_TRIGGER, "both triggers let go, nothing else");
        assert_eq!((&quiet[11..22], &quiet[22..33]), (&encode(Trigger::Off)[..], &encode(Trigger::Off)[..]));
        let before = Out { haptics: true, ..Out::default() };
        let after = Out { haptics: false, ..Out::default() };
        assert!(due(&before, &after, Some(std::time::Duration::ZERO)), "leaving haptics mode goes out at once");
    }
}
