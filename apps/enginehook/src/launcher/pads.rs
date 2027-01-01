//! The options that are not in `enginehook-settings.ini`: controllers, mouse,
//! the window mode at the start and the intro skip. The host reads each once, from its environment;
//! the launcher keeps them as `NAME=value` lines in `enginehook-settings.txt`
//! in the data folder (the file `enginehook pads` reads too) and gives them
//! to the game it starts. A variable set outside wins, as everywhere.
//!
//! Every option stands in the file with its words and values, made from the
//! tables here ([`PadFile::completed`]). One that is not set is a comment: it
//! follows the host's default, also when an update changes that.

use std::path::Path;

use anyhow::{Context, Result};
use enginehook_keys::bindings::Action;

/// One value of an option: its name in the window, and in the file (`None`:
/// the host's own default, no line).
type Choice = (&'static str, Option<&'static str>);

pub(super) struct PadOption {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub choices: &'static [Choice],
    /// Used only with [`KEYBOARD`] on.
    pub with_keyboard: bool,
    /// The key that changes the same in the game: the help names the player's.
    pub in_game: Option<Action>,
    /// What only the file says: which other values there are.
    pub more: &'static str,
}

const fn option(key: &'static str, label: &'static str, help: &'static str, choices: &'static [Choice]) -> PadOption {
    PadOption { key, label, help, choices, with_keyboard: false, in_game: None, more: "" }
}

/// Read by `lifecycle::fullscreen` when the title makes its window.
pub(super) const FULLSCREEN: PadOption = PadOption {
    in_game: Some(Action::FullScreen),
    ..option(
        "ENGINEHOOK_FULLSCREEN",
        "Window mode",
        "How the game starts. Borderless full screen covers the whole screen and lets you change to other programs at once",
        &[("Window", Some("0")), ("Borderless full screen", None)],
    )
};

/// Read by `enginehook_adapter::dstorage::on_demand::decide`.
pub(super) const TEXTURES: PadOption = option(
    enginehook_adapter::dstorage::on_demand::CHOICE,
    "Game files",
    "The DirectStorage cache. Full copy, recommended: the game's files are ready before you play, so the \
     processor has the least work in game. It takes 190 GB and a long first start. Save space: a shorter first \
     start, but files are unpacked while you play. That is more work for the processor, and textures can get \
     sharp later when you drive fast. 32 GB unpacks less twice than 8. Automatic: the full copy if you have it \
     already, otherwise 8 GB. Works from the next start. Nothing is deleted",
    &[("Automatic", None), ("Full copy, 190 GB", Some("all")), ("Save space, 8 GB", Some("8")), ("Save space, 32 GB", Some("32"))],
);

/// How much the game writes into its log: levels by category, read by
/// `enginehook_host::logging`. A stop, a crash and a hang are written with each.
pub(super) const LOG: PadOption = option(
    "ENGINEHOOK_LOG",
    "Telemetry log",
    "What the game writes into its log on this PC. Nothing is sent. Basic: without speed and memory figures. \
     Off: warnings and errors alone. Choose Full before you report a problem. Works from the next start",
    &[("Off", Some("warn")), ("Basic", Some("info,perf=warn")), ("Full", None)],
);

/// Read by `enginehook_adapter::light_halves`.
pub(super) const LIGHT: PadOption = option(
    "ENGINEHOOK_LIGHT_HALVES",
    "Lighting on two threads (test)",
    "New and hardly tested. The longest piece of work the processor has in a frame is shared by two threads. \
     Can give more FPS where the processor is the limit. If shadows, reflections or glass look wrong, or the \
     game crashes, turn it off. Does nothing with Ray Reconstruction. Works from the next start",
    &[("Off", None), ("On", Some("1"))],
);

/// The options of this file that are on other pages than Controls.
const ELSEWHERE: [&PadOption; 4] = [&FULLSCREEN, &TEXTURES, &LOG, &LIGHT];

/// Read by `gameinput::controls` and `mouse_config`.
const KEYBOARD: PadOption = option(
    "ENGINEHOOK_MNK",
    "Keyboard and mouse",
    "Used together with controllers, no choice needed. The keys are under Keys",
    &[("Off", Some("0")), ("On", None)],
);

/// Has two keys in the game, one for each way.
pub(super) const MOUSE_SPEED: &str = "ENGINEHOOK_MOUSE_SENS";

/// The Controls page, in order.
pub(super) const CONTROLS: &[PadOption] = &[
    // Read by `run::prompts`; the launcher's own hints go by it too
    // ([`PadFile::shapes`]).
    option(
        "ENGINEHOOK_PROMPTS",
        "Button pictures",
        "Those of the controller you used last, or always one kind. Keys show while you play with the keyboard",
        &[
            ("Controller in use", None),
            ("Xbox", Some("xbox-keys")),
            ("PlayStation", Some("playstation")),
            ("By connected controller", Some("auto")),
        ],
    ),
    // Read by `enginehook_pads::settings::sony`.
    option(
        "ENGINEHOOK_DUALSENSE",
        "PlayStation controllers",
        "Read directly. Automatic leaves them out when an Xbox controller may be one that a program translates",
        &[("Automatic", None), ("Always", Some("1")), ("Off", Some("0"))],
    ),
    // Read by `enginehook_pads::settings::generic`.
    option(
        "ENGINEHOOK_GENERIC_PADS",
        "Other controllers",
        "USB and Bluetooth ones that are neither Xbox nor PlayStation",
        &[("Off", Some("0")), ("On", None)],
    ),
    // Read by `enginehook_pads::settings::motors`.
    option(
        "ENGINEHOOK_PAD_VIBRATION",
        "Controller vibration",
        "The motors in the grips, and those in the triggers of Xbox controllers",
        &[("Off", Some("0")), ("On", None)],
    ),
    // Read by `enginehook_pads::settings::trigger_effects`.
    option(
        "ENGINEHOOK_PAD_TRIGGER_EFFECTS",
        "Adaptive triggers",
        "DualSense only: the triggers push back and shake. Off leaves them free",
        &[("Off", Some("0")), ("On", None)],
    ),
    // Read by `enginehook_pads::settings::trigger_strength`.
    option(
        "ENGINEHOOK_PAD_TRIGGER_STRENGTH",
        "Trigger strength",
        "How hard a DualSense's adaptive triggers push against you. Ported from Tequila",
        &[("Game's own", None), ("Medium", Some("medium")), ("Weak", Some("weak")), ("Off", Some("off"))],
    ),
    // Read by `enginehook_pads::settings::trigger_boost`.
    option(
        "ENGINEHOOK_PAD_TRIGGER_BOOST",
        "Trigger boost",
        "Extra push above the game's own trigger effect on a DualSense. Strong keeps the game's own effect",
        &[("Off", None), ("Few steps", Some("3")), ("Half way", Some("5")), ("Full", Some("max"))],
    ),
    KEYBOARD,
    // Read by `gameinput::mouse_config`.
    PadOption {
        with_keyboard: true,
        more: "Or any number from 0.00005 to 0.05; 0.0015 is Normal",
        ..option(
            MOUSE_SPEED,
            "Mouse speed",
            "How fast the camera follows the mouse",
            &[
                ("Very slow", Some("0.0005")),
                ("Slow", Some("0.001")),
                ("Normal", None),
                ("Fast", Some("0.0025")),
                ("Very fast", Some("0.004")),
            ],
        )
    },
    PadOption {
        with_keyboard: true,
        ..option(
            "ENGINEHOOK_MOUSE_INVERT_Y",
            "Invert the mouse",
            "Moving the mouse up looks down",
            &[("Off", None), ("On", Some("1"))],
        )
    },
    // Read by `mousehook::auto_center`.
    PadOption {
        with_keyboard: true,
        in_game: Some(Action::VehicleCamera),
        ..option(
            "ENGINEHOOK_VEHICLE_AUTO_CENTER",
            "Vehicle camera turns back",
            "Behind the vehicle by itself",
            &[("When the mouse rests", None), ("Always", Some("1")), ("Never", Some("0"))],
        )
    },
];

/// The launcher's own line for "Skip intro". Not a variable: the game gets
/// it as an argument of its title ([`PadFile::title_args`]).
pub(super) const SKIP_INTRO: &str = "skip_intro";
pub(super) const INTRO: PadOption = option(
    SKIP_INTRO,
    "Skip intro",
    "Goes past the opening video. Only for a start from this window",
    &[("Off", None), ("On", Some("1"))],
);

/// Options without a row: only in the file ([`crate::play::is_pad_setting`]).
const BY_HAND: &[PadOption] = &[
    // Read by `enginehook_pads::settings::buttons`.
    PadOption {
        more: "The numbers of the buttons for A, B, X, Y, LB, RB, LT, RT, View, Menu, LS, RS. The command `enginehook pads` shows them",
        ..option(
            "ENGINEHOOK_PAD_BUTTONS",
            "Button numbers",
            "For another controller whose buttons are mixed up",
            &[("The controller's usual ones", None), ("The order of Nintendo's", Some("1,2,3,4,5,6,7,8,9,10,11,12"))],
        )
    },
    // Read by `enginehook_pads::settings::light`.
    PadOption {
        more: "Or any colour as six digits, two each for red, green and blue, from 00 to ff",
        ..option(
            "ENGINEHOOK_PAD_LIGHT",
            "Light bar",
            "PlayStation controllers: the colour while the game gives none",
            &[("Blue, as on the console", None), ("Orange", Some("ff8000")), ("The controller's own", Some("0"))],
        )
    },
    // Read by `enginehook_pads::settings::title_light`.
    option(
        "ENGINEHOOK_PAD_TITLE_LIGHT",
        "The game's lights",
        "PlayStation controllers: the light bar shows the game's colours, such as the police's",
        &[("Off", Some("0")), ("On", None)],
    ),
    // Read by `enginehook_pads::settings::touchpad`.
    option(
        "ENGINEHOOK_PAD_TOUCHPAD",
        "Touchpad",
        "PlayStation controllers: off leaves the touchpad to its click alone",
        &[("Off", Some("0")), ("On", None)],
    ),
    // Read by `enginehook_pads::settings::motors`.
    option(
        "ENGINEHOOK_PAD_TRIGGER_MOTORS",
        "Vibration in the triggers",
        "Xbox controllers: off stops the motors in the triggers and leaves those in the grips",
        &[("Off", Some("0")), ("On", None)],
    ),
];

/// Of no use to play.
const FOR_TESTS: &[PadOption] = &[
    // Read by `enginehook_pads::settings::reports_log`.
    option(
        "ENGINEHOOK_PAD_LOG",
        "Controller log",
        "Writes into the log what a Stadia controller sends",
        &[("Off", None), ("On", Some("1"))],
    ),
];

/// Every option of the file, under its heading.
const GROUPS: [(&str, &[PadOption]); 5] = [
    ("Start of the game", &[FULLSCREEN, INTRO]),
    ("Controllers and mouse", CONTROLS),
    ("Controllers, only in this file", BY_HAND),
    ("Log", &[LOG]),
    ("For developers and testers", FOR_TESTS),
];

const HEAD: &str = "\
# EngineHook options: the start of the game, controllers and mouse
#
# The game reads them when it starts. The launcher changes the lines of its own page and leaves
# the others, also your notes. The picture and the graphics are in enginehook-settings.ini, the
# keys in enginehook-keys.ini.
#
# A line with # in front does nothing: it is an example. Take the # away to use it, or put
# another of the values there. To go back to the default, put the # back or delete the line.
# Of a name that stands here twice the last line counts.
";

fn all() -> impl Iterator<Item = &'static PadOption> {
    GROUPS.into_iter().flat_map(|(_, options)| options)
}

/// Whether `line` is an example of `key`: its name right behind the `#`.
fn is_example(line: &str, key: &str) -> bool {
    line.trim().strip_prefix('#').and_then(|line| line.split_once('=')).is_some_and(|(k, _)| k == key)
}

impl PadOption {
    /// What stands in the file for it while it is not set.
    fn words(&self) -> String {
        let values: Vec<(&str, &str)> = self.choices.iter().filter_map(|&(name, value)| Some((value?, name))).collect();
        let list: Vec<&str> = values.iter().map(|(value, _)| *value).collect();
        let mut text = format!("\n# {}: {}\n# Values: {}\n", self.label, self.help.replace("from this window", "from the launcher").replace("under Keys", "in enginehook-keys.ini"), list.join(" / "));
        for (value, name) in &values {
            text += &format!("#   {value}: {name}\n");
        }
        if !self.more.is_empty() {
            text += &format!("# {}\n", self.more);
        }
        if self.with_keyboard {
            text += "# Only with keyboard and mouse on\n";
        }
        if let Some(default) = self.choices.iter().find(|choice| choice.1.is_none()) {
            text += &format!("# Default, without a line: {}\n", default.0);
        }
        for (value, _) in values.iter().take(2) {
            text += &format!("#{}={value}\n", self.key);
        }
        text
    }
}

/// The file's text, kept whole: lines of other options stay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PadFile(String);

impl PadFile {
    /// A missing file is empty.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(PadFile(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(PadFile::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let folder = path.parent().context("the options file's folder")?;
        std::fs::create_dir_all(folder)
            .and_then(|()| enginehook_contract::durable::save(path, &self.0))
            .with_context(|| format!("writing {}", path.display()))
    }

    /// Gives the file at `path` every option it does not name yet, or makes it. One
    /// that has all is not written.
    pub fn complete(path: &Path) -> Result<()> {
        let file = PadFile::load(path)?;
        let whole = file.completed();
        if whole != file { whole.save(path) } else { Ok(()) }
    }

    /// The file with every option it does not name yet. What is in it stays: a
    /// file with comments as it is, and the lines of one without any, which only
    /// the launcher wrote, go to their places.
    pub fn completed(&self) -> PadFile {
        let plain = !self.0.contains('#');
        let mut file = PadFile(if plain { String::new() } else { self.0.clone() });
        if !self.0.lines().any(|line| HEAD.starts_with(line) && line.len() > 1) {
            file.0 = if file.0.is_empty() { HEAD.to_owned() } else { format!("{HEAD}\n{}", file.0) };
        }
        for (name, options) in GROUPS {
            let missing: Vec<&PadOption> = options.iter().filter(|o| !file.0.lines().any(|line| is_example(line, o.key))).collect();
            if !missing.is_empty() {
                file.0 += &format!("\n# ==== {name} ====\n");
            }
            missing.iter().for_each(|option| file.0 += &option.words());
        }
        if plain {
            let mut other = Vec::new();
            for line in self.0.lines() {
                match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
                    Some((key, value)) if all().any(|option| option.key == key) => file.set(key, Some(value)),
                    _ => other.push(line),
                }
            }
            if other.iter().any(|line| !line.trim().is_empty()) {
                file.0 += "\n# Other lines, kept as they were\n";
                other.iter().for_each(|line| file.0.extend([line, "\n"]));
            }
        }
        file
    }

    /// The value in the file; the last line of a repeated name counts.
    pub fn get(&self, key: &str) -> Option<String> {
        crate::play::parse_menu(&self.0).into_iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The line of `key` with `value`, in the place of the old one, else under
    /// its examples; `None`: no line, which is the default.
    pub fn set(&mut self, key: &str, value: Option<&str>) {
        let is_it = |line: &str| line.split_once('=').is_some_and(|(k, _)| k.trim() == key);
        let mut line = value.map(|v| format!("{key}={v}"));
        let set = self.0.lines().any(is_it);
        let example = if set { None } else { self.0.lines().enumerate().filter(|(_, line)| is_example(line, key)).last().map(|(at, _)| at) };
        let mut lines: Vec<String> = Vec::new();
        for (at, old) in self.0.lines().enumerate() {
            if is_it(old) {
                lines.extend(line.take());
                continue;
            }
            lines.push(old.to_owned());
            if Some(at) == example {
                lines.extend(line.take());
            }
        }
        lines.extend(line);
        self.0 = lines.iter().map(|l| format!("{l}\n")).collect();
    }

    /// What the game is started with: the window's options and the pad
    /// settings a player wrote by hand, without those the environment has.
    pub fn for_the_game(&self) -> Vec<(String, String)> {
        let ours = |k: &str| ELSEWHERE.into_iter().chain(CONTROLS).any(|o| o.key == k);
        let mut out: Vec<(String, String)> = Vec::new();
        for (key, value) in crate::play::parse_menu(&self.0).into_iter().rev() {
            let wanted = ours(&key) || crate::play::is_pad_setting(&key);
            if wanted && crate::play::set_outside(&key).is_none() && !out.iter().any(|(k, _)| *k == key) {
                out.push((key, value));
            }
        }
        out
    }

    pub fn skip_intro(&self) -> bool {
        let last = self.0.lines().rev().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == SKIP_INTRO);
        last.is_some_and(|(_, v)| v.trim() == "1")
    }

    /// The title's own arguments the player's choices ask for.
    pub fn title_args(&self) -> &'static [&'static str] {
        if self.skip_intro() { &[enginehook_hle::modules::xgame::SKIP_INTRO] } else { &[] }
    }

    /// The buttons of every pad are shown with PlayStation's shapes, or with
    /// letters; `None`: each pad's own.
    pub fn shapes(&self) -> Option<bool> {
        match self.get("ENGINEHOOK_PROMPTS")?.to_ascii_lowercase().as_str() {
            "playstation" => Some(true),
            "xbox" | "xbox-keys" | "xbox-pad" => Some(false),
            _ => None,
        }
    }

    pub fn keyboard_on(&self) -> bool {
        crate::play::set_outside(KEYBOARD.key).or_else(|| self.get(KEYBOARD.key)).is_none_or(|v| v != "0")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_row_reaches_the_game_and_leaves_out_what_its_words_say() {
        use enginehook_contract::category::{CATEGORIES, Category, ERROR, INFO, Levels, WARN};
        let levels = |name: &str| {
            let value = LOG.choices.iter().find(|choice| choice.0 == name).unwrap().1;
            let mut file = PadFile::default().completed();
            assert!(file.for_the_game().is_empty(), "Full is the game's own");
            file.set(LOG.key, value);
            assert_eq!(file.for_the_game(), value.map(|v| (LOG.key.to_owned(), v.to_owned())).into_iter().collect::<Vec<_>>());
            let (levels, bad) = Levels::parse(value.unwrap_or_default(), INFO);
            assert!(bad.is_empty(), "{bad:?}");
            levels
        };
        assert!(CATEGORIES.iter().all(|&c| levels("Full").of(c) == INFO));
        assert!(CATEGORIES.iter().all(|&c| levels("Basic").of(c) == if c == Category::Perf { WARN } else { INFO }));
        assert!(CATEGORIES.iter().all(|&c| levels("Off").of(c) == WARN));
        assert!([Category::Stop, Category::Crash, Category::Hang].iter().all(|&c| levels("Off").of(c) >= ERROR));
    }

    #[test]
    fn one_option_changes_and_the_other_lines_stay() {
        let mut file = PadFile("# mine\nENGINEHOOK_PAD_BUTTONS=1 2 3\nENGINEHOOK_DUALSENSE=1\nENGINEHOOK_DUALSENSE=0\n".into());
        assert_eq!(file.get("ENGINEHOOK_DUALSENSE").as_deref(), Some("0"));
        file.set("ENGINEHOOK_DUALSENSE", Some("1"));
        assert_eq!(file.0, "# mine\nENGINEHOOK_PAD_BUTTONS=1 2 3\nENGINEHOOK_DUALSENSE=1\n");
        file.set("ENGINEHOOK_DUALSENSE", None);
        file.set("ENGINEHOOK_PROMPTS", Some("auto"));
        assert_eq!(file.0, "# mine\nENGINEHOOK_PAD_BUTTONS=1 2 3\nENGINEHOOK_PROMPTS=auto\n");
    }

    #[test]
    fn the_game_gets_the_known_options_only() {
        let file = PadFile("ENGINEHOOK_PAD_BUTTONS=1\nENGINEHOOK_MNK=1\nENGINEHOOK_CAPTURE=1\nother=2\n".into());
        let mut given = file.for_the_game();
        given.sort();
        let pair = |k: &str| (k.to_owned(), "1".to_owned());
        assert_eq!(given, [pair("ENGINEHOOK_MNK"), pair("ENGINEHOOK_PAD_BUTTONS")]);
    }

    #[test]
    fn the_hints_show_the_pads_own_buttons_unless_one_kind_is_chosen() {
        let prompts = CONTROLS.iter().find(|o| o.key == "ENGINEHOOK_PROMPTS").unwrap();
        let shown = |name: &str| {
            let mut file = PadFile::default();
            file.set(prompts.key, prompts.choices.iter().find(|c| c.0 == name).unwrap().1);
            file.shapes()
        };
        assert_eq!((shown("Controller in use"), shown("By connected controller")), (None, None));
        assert_eq!((shown("Xbox"), shown("PlayStation")), (Some(false), Some(true)));
        assert_eq!(PadFile("ENGINEHOOK_PROMPTS=xbox\n".into()).shapes(), Some(false), "written by hand");
    }

    #[test]
    fn vibration_and_triggers_turned_off_reach_the_game() {
        let mut file = PadFile::default();
        for key in ["ENGINEHOOK_PAD_VIBRATION", "ENGINEHOOK_PAD_TRIGGER_EFFECTS"] {
            let option = CONTROLS.iter().find(|o| o.key == key).unwrap();
            let off = option.choices.iter().find(|c| c.0 == "Off").unwrap().1;
            file.set(key, off);
            assert!(file.for_the_game().contains(&(key.to_owned(), "0".to_owned())));
        }
    }

    #[test]
    fn the_file_is_made_with_its_folder_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data").join("options.txt");
        let mut file = PadFile::load(&path).unwrap();
        assert!(file.keyboard_on(), "on unless the player says no");
        file.set(KEYBOARD.key, Some("0"));
        file.save(&path).unwrap();
        assert!(!PadFile::load(&path).unwrap().keyboard_on());
    }

    #[test]
    fn every_option_has_one_default_and_a_help_line() {
        for o in all() {
            assert_eq!(o.choices.iter().filter(|c| c.1.is_none()).count(), 1, "{}", o.key);
            assert!(!o.help.is_empty() && (o.key.starts_with("ENGINEHOOK_") || o.key == SKIP_INTRO));
        }
    }

    /// What the controllers' readers know and the launcher hands on stands in the file.
    #[test]
    fn every_option_of_the_controllers_is_in_the_tables() {
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/enginehook-pads/src/settings.rs");
        let source = std::fs::read_to_string(source).unwrap();
        let names = source.split(|c: char| !c.is_ascii_uppercase() && c != '_').filter(|name| crate::play::is_pad_setting(name));
        // The limiter has its row among the settings, here as in F10.
        let names = names.filter(|name| *name != "ENGINEHOOK_PAD_SPEED_LIMITER");
        let mut seen = 0;
        for name in names {
            assert!(all().any(|option| option.key == name), "{name} has no words");
            seen += 1;
        }
        assert!(seen > 10, "{seen}");
    }

    /// The value of the live line of `key`, of any name.
    fn value_of<'a>(file: &'a PadFile, key: &str) -> Option<&'a str> {
        file.0.lines().filter_map(|line| line.split_once('=')).find(|(k, _)| *k == key).map(|(_, value)| value)
    }

    #[test]
    fn a_new_file_names_every_option_and_sets_none() {
        let file = PadFile::default().completed();
        assert_eq!(file.completed(), file, "once");
        assert!(file.for_the_game().is_empty() && file.keyboard_on());
        for option in all() {
            assert_eq!(value_of(&file, option.key), None, "{}", option.key);
            let examples: Vec<&str> = file.0.lines().filter(|line| is_example(line, option.key)).collect();
            assert!((1..=2).contains(&examples.len()), "{}: {examples:?}", option.key);
            // An example without its mark is that option.
            let used = PadFile(file.0.replace(examples[0], &examples[0][1..]));
            let value = value_of(&used, option.key).unwrap();
            assert!(option.choices.iter().any(|choice| choice.1 == Some(value)), "{} = {value}", option.key);
        }
        // Set, it stands under its examples; back at the default the file is as it was.
        let mut other = file.clone();
        other.set(MOUSE_SPEED, Some("0.003"));
        let lines: Vec<&str> = other.0.lines().collect();
        let at = lines.iter().position(|line| line.starts_with(MOUSE_SPEED)).unwrap();
        assert!(is_example(lines[at - 1], MOUSE_SPEED), "{}", lines[at - 1]);
        other.set(MOUSE_SPEED, None);
        assert_eq!(other, file);
    }

    #[test]
    fn an_older_file_keeps_its_values_its_notes_and_other_lines() {
        let old = PadFile("ENGINEHOOK_DUALSENSE=1\nother=2\nskip_intro=1\n".into());
        let now = old.completed();
        assert_eq!(["ENGINEHOOK_DUALSENSE", SKIP_INTRO, "other"].map(|key| value_of(&now, key)), [Some("1"), Some("1"), Some("2")]);
        assert!(now.skip_intro());
        assert_eq!((now.for_the_game(), now.completed()), (old.for_the_game(), now));
        let noted = PadFile("# mine\nENGINEHOOK_PAD_LIGHT=0\n".into());
        let now = noted.completed();
        assert!(now.0.contains("\n# mine\nENGINEHOOK_PAD_LIGHT=0\n") && now.0.starts_with(HEAD));
        assert_eq!((now.for_the_game(), now.completed()), (noted.for_the_game(), now));
    }
}
