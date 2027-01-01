//! The rows of the Settings page: which settings, in which group, and how
//! each is read and changed. The pages Graphics and Advanced are the F10
//! menu's own lists (`enginehook_settings::menu::Tab::rows`), with its names,
//! values, help and reasons: a setting added there appears here by itself.

use std::borrow::Cow;

use enginehook_host::config::file::Folder;
use enginehook_settings::file::THREADS;
use enginehook_settings::first_start::Undecided;
use enginehook_settings::fixes::Fix;
use enginehook_settings::group::State;
use enginehook_settings::knobs::KNOBS;
use enginehook_settings::layout::{help_text, label_text, value_text};
use enginehook_settings::menu::{Action as Deed, Row, Tab};
use enginehook_settings::menu_view::{WARNING, action_text, refused_now, unsupported_count};
use enginehook_settings::model::{Field, InternalResolution, Settings};
use enginehook_settings::profiles::{self, Profile, RUNNING};
use enginehook_settings::untested;
use enginehook_settings::wide::WideOutput;

use enginehook_keys::bindings::{ACTIONS, About, Action, GAME_ACTIONS};

use super::app::App;
use super::pads::{CONTROLS, FULLSCREEN, INTRO, LIGHT, LOG, MOUSE_SPEED, PadOption, TEXTURES};
use super::page_prepare::processors;
use super::words;

/// Shown in place of the help of a row that needs NVIDIA's files.
const NO_FILES: &str = "Off: NVIDIA's files are missing. Choose NVIDIA DLSS as the upscaler, which gets them";

/// One row.
#[derive(Clone, Copy)]
pub(super) enum Item {
    Setting(Field),
    /// The output size of the player's own (`wide_output`), typed or stepped.
    OwnSize,
    Threads,
    Fix(Fix),
    Pad(&'static PadOption),
    /// The keys of an action.
    Key(Action),
    /// "Skip intro": a launch option, in the same file as the pads'.
    SkipIntro,
    Folder(Folder),
    OldShaders,
    /// The name of what follows.
    Heading(&'static str),
    /// A button of the F10 menu's lists.
    Deed(Deed),
}

pub(super) struct Group {
    pub name: &'static str,
    /// One line under the name.
    pub note: Cow<'static, str>,
    /// The note is a warning.
    pub warns: bool,
    pub items: Vec<Item>,
}

/// The rows of a page the F10 menu has too.
fn of_the_menu(tab: Tab, unsupported: bool) -> Vec<Item> {
    let rows = tab.rows(unsupported).into_iter();
    rows.filter_map(|row| match row {
        // The page's note says it; the achievements have a page of their own.
        Row::Warning | Row::Achievement(_) => None,
        Row::Heading(group) => Some(Item::Heading(group.label())),
        Row::Set(field) => Some(Item::Setting(field)),
        Row::Button(deed) => Some(Item::Deed(deed)),
    })
    .collect()
}

/// Every group; `unsupported`: with the settings the title does nothing with.
pub(super) fn groups(unsupported: bool) -> Vec<Group> {
    use enginehook_settings::neural::NeuralKnob;
    use Field::{Fsr4Model, Internal, Language, OverlayScale, PerfOverlay, Present, RenderScale, Subtitles};
    let group = |name, note: &'static str, items| Group { name, note: note.into(), warns: false, items };
    let set = |fields: &[Field]| fields.iter().map(|&f| Item::Setting(f)).collect::<Vec<_>>();
    let mut display = set(&[Field::FpsCap, Present, Internal, Field::Upscaler, RenderScale, Fsr4Model, Field::DlssModel, Field::RayReconstruction, Field::MaxRayTracing, Field::FrameGeneration, Field::FrameMaker, Field::SharpHud, Field::NeuralRendering, Field::Neural(NeuralKnob::Intensity), Field::Neural(NeuralKnob::Structure), Field::Neural(NeuralKnob::Tone), Field::Neural(NeuralKnob::Colour), Field::Neural(NeuralKnob::Scale), Field::Neural(NeuralKnob::Style), Field::Neural(NeuralKnob::Skin), Field::Neural(NeuralKnob::Mask), Field::FineHair, Field::Reflex, Field::AntiLag]);
    display.insert(3, Item::OwnSize);
    display.push(Item::Pad(&FULLSCREEN));
    let mut game = set(&[Language, Subtitles, Field::FirstPerson, Field::FirstPersonFov, Field::ThirdPersonFov, Field::SpeedLimiter, PerfOverlay, Field::OverlayCorner, Field::CounterSize, OverlayScale, Field::InterfaceLanguage]);
    game.push(Item::SkipIntro);
    game.push(Item::Pad(&LOG));
    game.push(Item::Pad(&LIGHT));
    let mut controls: Vec<Item> = CONTROLS.iter().map(Item::Pad).collect();
    controls.splice(0..0, set(&[Field::Rumble, Field::TriggerRumble]));
    let keys = |actions: &[About]| actions.iter().map(|a| Item::Key(a.action)).collect::<Vec<_>>();
    let mut all_keys = keys(GAME_ACTIONS);
    all_keys.push(Item::Heading("EngineHook's own"));
    all_keys.extend(keys(&ACTIONS[GAME_ACTIONS.len()..]));
    vec![
        group("Display", "The picture and how it reaches the screen", display),
        Group { note: untested::heading().into(), warns: true, ..group("Graphics", "", of_the_menu(Tab::Graphics, false)) },
        Group { warns: true, ..group("Advanced", WARNING, of_the_menu(Tab::Advanced, unsupported)) },
        group("HDR", "Needs HDR on in Windows. Washed out? Set Tone mapper to RenoDX and raise Black depth", of_the_menu(Tab::Hdr, false)),
        group("Game", "Language and subtitles win over what a save remembers", game),
        group("Controls", "Used when started from this window. The two rumble rows can be changed with F10 too", controls),
        group("Keys", "Choose a row, then press the new key or mouse button. It replaces the first one", all_keys),
        group("Preparation", "The work done before the game starts", vec![Item::Pad(&TEXTURES), Item::Threads, Item::OldShaders]),
        group("Fixes", "Corrections of faults of the game itself", Fix::ALL.into_iter().map(Item::Fix).collect()),
        group("Folders", "Changing a folder moves and deletes nothing: copy your files yourself", vec![Item::Folder(Folder::Data), Item::Folder(Folder::GameData)]),
    ]
}

/// The place of the group that has `field`, and its row there.
pub(super) fn place_of(field: Field) -> Option<(usize, usize)> {
    groups(true).iter().enumerate().find_map(|(g, group)| {
        let row = group.items.iter().position(|item| matches!(item, Item::Setting(f) if *f == field))?;
        Some((g, row))
    })
}

/// The settings of every group that have all words of `find` in their name,
/// help, topic, group, place in the game's own menu or file key; those with
/// the first word in the name lead.
pub(super) fn found(app: &App, find: &str) -> Group {
    let words: Vec<String> = find.split_whitespace().map(str::to_lowercase).collect();
    let mut items: Vec<(bool, Item)> = Vec::new();
    for group in groups(true) {
        let mut topic = "";
        for item in group.items {
            match item {
                Item::Heading(name) => topic = name,
                Item::Deed(_) => {}
                _ => {
                    let label = item.label().to_lowercase();
                    let table = if let Item::Setting(Field::Title(i)) = item { Some(&KNOBS[i]) } else { None };
                    let (key, section) = table.map_or(("", ""), |k| (k.key, k.section().map_or("", |s| s.label())));
                    let all = format!("{label} {} {topic} {} {section} {key} {}", item.help(app), group.name, item.guide().unwrap_or("")).to_lowercase();
                    if words.iter().all(|word| all.contains(word)) {
                        items.push((!words.first().is_some_and(|word| label.contains(word)), item));
                    }
                }
            }
        }
    }
    items.sort_by_key(|(later, _)| *later);
    let note = match items.len() {
        0 => "No setting has these words".into(),
        1 => "1 setting".into(),
        n => format!("{n} settings").into(),
    };
    Group { name: "Found", note, warns: false, items: items.into_iter().map(|(_, item)| item).collect() }
}

/// The numbers of threads offered on a PC with `most` processors.
fn threads(most: u16, now: Option<u16>) -> Vec<Option<u16>> {
    let steps = [1, 2, 4, 6, 8, 12, 16, 24, 32, 48, 64];
    let mut all: Vec<u16> = steps.into_iter().filter(|&n| n < most).chain([most]).chain(now).collect();
    all.sort_unstable();
    all.dedup();
    std::iter::once(None).chain(all.into_iter().map(Some)).collect()
}

fn on_off(on: bool) -> String {
    if on { "On" } else { "Off" }.to_owned()
}

/// The resolutions of the list: up to 4K on every monitor, and 5K on one that
/// has it. A larger one that is in
/// force (a file from another PC) stays until the player picks another; none
/// is while the row is open.
fn resolutions(monitor: Option<(u32, u32)>, now: Option<InternalResolution>) -> Vec<InternalResolution> {
    let offered = InternalResolution::offered(monitor);
    InternalResolution::ALL.into_iter().filter(|v| offered.contains(v) || Some(*v) == now).collect()
}

/// The ultrawide sizes after them: those that fit a main monitor wider than
/// 16:9, and the one in force, which the player may have written by hand.
fn wide_sizes(monitor: Option<(u32, u32)>, now: WideOutput) -> Vec<WideOutput> {
    let mut sizes = WideOutput::offered(monitor);
    if !sizes.contains(&now) {
        sizes.push(now);
    }
    sizes.retain(|v| v.size().is_some());
    sizes
}

/// The settings once with each value of `field` that the list offers: those
/// the title can draw (5120x2880 only with an upscaler). A row of the picture
/// starts with the game's own choice.
fn offered(settings: &Settings, field: Field, monitor: Option<(u32, u32)>) -> Vec<Settings> {
    let mut all = settings.choices(field);
    if field == Field::Internal {
        let sizes = resolutions(monitor, (!settings.undecided.has(field)).then_some(settings.internal));
        all.retain(|s| sizes.contains(&s.internal));
        all.iter_mut().for_each(|s| s.wide = WideOutput::Off);
    }
    all.retain(Settings::drawable);
    if field == Field::Internal {
        all.extend(wide_sizes(monitor, settings.wide).into_iter().map(|wide| settings.with_wide(wide)));
    }
    if Undecided::covers(field) {
        let mut open = settings.clone();
        if field == Field::Internal {
            open.wide = WideOutput::Off;
        }
        open.leave_to_first_start(field);
        all.insert(0, open);
    }
    all
}

/// Why a row of NVIDIA's does nothing yet: its files are not beside the
/// program. The game finds out itself; without this the launcher would show
/// "On" for what cannot run. The rows that get the files when they are chosen
/// ([`super::downloads::needed`]) are open.
fn without_files(field: Field) -> Option<&'static str> {
    use Field::{DlssModel, FineHair, NeuralRendering, Reflex};
    if !matches!(field, DlssModel | FineHair | Field::SharpHud | NeuralRendering | Field::Neural(_) | Reflex) {
        return None;
    }
    // (The tests' program has none beside it.)
    (!cfg!(test) && enginehook_d3d12::gpu_build::is_nvidia() && enginehook_d3d12::streamline::files_missing(false)).then_some(NO_FILES)
}

/// The settings once with each output size of the player's own that the list
/// offers: those the title can draw, and the one in force.
fn own_sizes(settings: &Settings, monitor: Option<(u32, u32)>) -> Vec<Settings> {
    let with = |wide: WideOutput| Settings { wide, ..settings.clone() };
    let offered = settings.wide.own_choices(monitor).into_iter().map(with);
    offered.filter(|s| s.drawable() || s.wide == settings.wide).collect()
}

/// The help of the player's own size.
fn own_size_help(settings: &Settings, monitor: Option<(u32, u32)>) -> String {
    let larger = settings.wide.size().zip(monitor).is_some_and(|((w, h), (mw, mh))| w > mw || h > mh);
    let larger = if larger { ". Larger than the monitor: sharper and slower" } else { "" };
    let monitor = monitor.map_or_else(String::new, |(w, h)| format!(". Your main monitor: {w} x {h}"));
    format!("In place of the output resolution, at the next start: any even size, such as 3840x1920. Press the row to type one{larger}{monitor}")
}

/// The value of `field` in words.
fn shown(settings: &Settings, field: Field) -> &'static str {
    if settings.undecided.has(field) { words::the_game_chooses() } else { value_text(settings, field) }
}

/// The names of the choices of `field`; a preset's says how far it was tried.
fn named(field: Field, choices: &[Settings]) -> Vec<String> {
    let names = choices.iter().map(|s| shown(s, field));
    if !matches!(field, Field::Profile | Field::Preset) {
        return names.map(str::to_owned).collect();
    }
    names.zip(untested::tried(field)).map(|(name, tried)| format!("{name} ({})", tried.label())).collect()
}

/// The help of the resolution, with the size the list goes by.
fn resolution_help(settings: &Settings, monitor: Option<(u32, u32)>) -> String {
    let larger = monitor.is_some_and(|(mw, mh)| settings.wide.size().is_none() && (settings.internal.size().0 > mw || settings.internal.size().1 > mh));
    let about = format!("{}{}", help_text(settings, Field::Internal), if larger { ". Larger than the monitor: sharper and slower" } else { "" });
    match monitor {
        Some((w, h)) if WideOutput::offered(monitor).len() > 1 => format!("{about}. Your main monitor: {w} x {h}. Ultrawide sizes are last in the list"),
        Some((w, h)) => format!("{about}. Your main monitor: {w} x {h}"),
        None => about,
    }
}

/// The value the title ships for member `index`, when its preset or its row
/// names it and the value has a name.
fn own_text(index: usize) -> Option<&'static str> {
    let bits = KNOBS[index].own.or_else(|| profiles::shipped(index))?;
    let label = KNOBS[index].kind.label_of_bits(bits)?;
    Some(label.strip_suffix(" (default)").unwrap_or(label))
}

/// `help`, and what the key in force of `action` does; without a key only `help`.
fn with_key(app: &App, help: &str, action: Action, says: impl Fn(&str) -> String) -> String {
    app.keys.first(action, &app.printed).map_or_else(|| help.to_owned(), |key| format!("{help}. {}", says(&key)))
}

/// The help of the mouse's speed, which has a key for each way.
fn mouse_help(app: &App, help: &str) -> String {
    let key = |action| app.keys.first(action, &app.printed);
    match (key(Action::MouseSlower), key(Action::MouseFaster)) {
        (Some(slower), Some(faster)) => format!("{help}. {slower} and {faster} change it in game"),
        (Some(one), None) | (None, Some(one)) => format!("{help}. {one} changes it in game"),
        (None, None) => help.to_owned(),
    }
}

impl Item {
    pub fn label(self) -> &'static str {
        match self {
            Item::Setting(field) => label_text(field),
            Item::OwnSize => "Custom resolution",
            Item::Threads => THREADS.0,
            Item::Fix(fix) => fix.label(),
            Item::Pad(option) => option.label,
            Item::Key(action) => action.about().label,
            Item::SkipIntro => INTRO.label,
            Item::Folder(Folder::Game) => "Game folder",
            Item::Folder(Folder::Data) => "Data folder",
            Item::Folder(Folder::GameData) => "Game data folder",
            Item::OldShaders => "Translated shaders",
            Item::Heading(name) => name,
            Item::Deed(deed) => action_text(deed, false).0,
        }
    }

    /// The help under the name: a line, or a few for a warning.
    pub fn help(self, app: &App) -> String {
        let settings = app.settings_or_default();
        match self {
            Item::Setting(field) if settings.undecided.has(field) && field != Field::LowVideoMemory => words::the_game_chooses_help().to_owned(),
            Item::Setting(Field::Internal) => resolution_help(settings, app.monitor),
            Item::Setting(field @ Field::PerfOverlay) => {
                with_key(app, &help_text(settings, field), Action::PerformanceDisplay, |key| format!("{key} changes it in game"))
            }
            Item::Setting(field) => help_text(settings, field),
            Item::OwnSize => own_size_help(settings, app.monitor),
            Item::Threads => THREADS.1.to_owned(),
            Item::Fix(fix) => fix.about().join(" "),
            // It has two keys from the start: both are named.
            Item::Pad(option) if option.key == FULLSCREEN.key => match app.keys.first(Action::FullScreen, &app.printed) {
                Some(_) => format!("{}. In game: {}", option.help, app.keys.shown(Action::FullScreen, &app.printed)),
                None => option.help.to_owned(),
            },
            Item::Pad(option) => match option.in_game {
                Some(action) => with_key(app, option.help, action, |key| format!("{key} changes it in game")),
                None if option.key == MOUSE_SPEED => mouse_help(app, option.help),
                None => option.help.to_owned(),
            },
            Item::Key(action) => app.keys.help(action),
            Item::SkipIntro => INTRO.help.to_owned(),
            Item::Folder(Folder::Data) => "Settings, saves, logs and, unless named below, the game data".to_owned(),
            Item::Folder(_) => "Shaders and prepared game data, up to 190 GB when all of it is converted. A fast drive is best".to_owned(),
            Item::OldShaders => app.shaders.text(),
            Item::Heading(_) => String::new(),
            Item::Deed(Deed::Unsupported) => format!("{} settings. {}", unsupported_count(), action_text(Deed::Unsupported, false).1),
            Item::Deed(deed) => action_text(deed, false).1.to_owned(),
        }
    }

    /// What the settings table says of the row.
    pub fn state(self) -> State {
        if let Item::Setting(Field::Title(index)) = self { KNOBS[index].state } else { State::Works }
    }

    /// A second line under the help: the risk of a row, why it cannot be
    /// changed here, or what the card has to do with its value.
    /// `true`: a risk.
    pub fn reason(self, app: &App) -> Option<(bool, String)> {
        if matches!(self, Item::Setting(Field::LowVideoMemory)) {
            // Nothing is said until the card was looked at.
            let memory = app.pc.as_ref()?.card_memory;
            return Some((false, words::low_memory_card(app.settings_or_default(), memory)));
        }
        let Item::Setting(Field::Title(index)) = self else { return None };
        let knob = &KNOBS[index];
        let risk = knob.risk.map(|why| (true, format!("Risk: {why}")));
        knob.state.why().map(|why| (false, why.to_owned())).or(risk)
    }

    /// Whether the row is not at its default.
    pub fn changed(self, app: &App) -> bool {
        match self {
            Item::Setting(field) if field.of_the_title() => app.settings_or_default().changed(field),
            Item::Key(action) => app.keys.changed(action),
            Item::Folder(_) | Item::OldShaders | Item::Heading(_) | Item::Deed(_) => false,
            _ => self.default_choice(app).is_some_and(|default| self.current(app) != Some(default)),
        }
    }

    /// Whether the row carries the mark "Experimental", whatever it holds.
    pub fn experimental(self) -> bool {
        matches!(self, Item::Setting(field) if untested::marked(field))
    }

    /// Whether it holds something that nobody tested.
    pub fn off_tested(self, app: &App) -> bool {
        matches!(self, Item::Setting(field) if app.settings_or_default().off_tested(field))
    }

    /// Why the row cannot be used now.
    pub fn locked(self, app: &App) -> Option<String> {
        match self {
            Item::Pad(option) => {
                if crate::play::set_outside(option.key).is_some() {
                    return Some(format!("Set by the environment variable {}", option.key));
                }
                (option.with_keyboard && !app.pads.keyboard_on()).then(|| "Only with keyboard and mouse on".to_owned())
            }
            // The program's own keys work without keyboard and mouse in play.
            Item::Key(action) => (!action.is_own() && !app.pads.keyboard_on()).then(|| "Only with keyboard and mouse on".to_owned()),
            Item::Folder(folder) => app.folder_locked(folder),
            Item::Setting(field) if let Some(why) = without_files(field) => Some(why.to_owned()),
            Item::Setting(field) if let Some(why) = refused_now(&app.settings_or_default(), field) => Some(why.to_owned()),
            Item::Setting(Field::Title(index)) if let Some(why) = app.settings_or_default().idle(index) => Some(why.get().to_owned()),
            // Its reason has a line of its own.
            Item::Setting(Field::Title(_)) if matches!(self.state(), State::NoEffect(_) | State::Locked(_)) => Some(self.help(app)),
            _ => None,
        }
    }

    /// The names of the values, in order.
    pub fn choices(self, app: &App) -> Vec<String> {
        let settings = app.settings_or_default();
        match self {
            Item::Setting(field) => named(field, &offered(settings, field, app.monitor)),
            Item::OwnSize => own_sizes(settings, app.monitor).iter().map(|s| s.wide.label().to_owned()).collect(),
            Item::Threads => {
                let name = |n: &Option<u16>| n.map_or_else(|| "Auto".to_owned(), |n| n.to_string());
                threads(processors(), settings.conversion_threads).iter().map(name).collect()
            }
            Item::Fix(_) | Item::SkipIntro => vec![on_off(false), on_off(true)],
            Item::Pad(option) => option.choices.iter().map(|c| c.0.to_owned()).collect(),
            Item::Key(_) | Item::Folder(_) | Item::OldShaders | Item::Heading(_) | Item::Deed(_) => Vec::new(),
        }
    }

    /// The last entry of the open list, which is no value: it opens a guide.
    /// DLSS and XeSS are not in the program; it says why, and how to add them.
    pub fn guide(self) -> Option<&'static str> {
        matches!(self, Item::Setting(Field::Upscaler)).then(words::upscaler_guide_entry)
    }

    /// What the open list shows: the values, then the guide.
    pub fn entries(self, app: &App) -> Vec<String> {
        self.choices(app).into_iter().chain(self.guide().map(str::to_owned)).collect()
    }

    /// Which of [`Item::choices`] holds (none: a mixed preset, a value
    /// written by hand).
    pub fn current(self, app: &App) -> Option<usize> {
        let settings = app.settings_or_default();
        match self {
            // Its name can be older than the rows, and "Custom" is none of them.
            Item::Setting(Field::Profile) => settings.profile().and_then(|now| Profile::OFFERED.iter().position(|p| *p == now)),
            Item::Setting(field) => offered(settings, field, app.monitor).iter().position(|s| s == settings),
            Item::OwnSize => own_sizes(settings, app.monitor).iter().position(|s| s == settings),
            Item::Threads => threads(processors(), settings.conversion_threads).iter().position(|n| *n == settings.conversion_threads),
            Item::Fix(fix) => Some(usize::from(settings.fixes.on(fix))),
            Item::Pad(option) => {
                let value = Item::pad_value(option, app);
                let known = option.choices.iter().position(|c| c.1 == value.as_deref());
                // An older file names what is now the default of a switch, or has the
                // word of 31 December for Xbox pictures.
                let old = |name, now| (value.as_deref() == Some(name)).then(|| option.choices.iter().position(|c| c.0 == now))?;
                known.or_else(|| old("1", "On")).or_else(|| old("xbox-pad", "Xbox"))
            }
            Item::SkipIntro => Some(usize::from(app.pads.skip_intro())),
            Item::Key(_) | Item::Folder(_) | Item::OldShaders | Item::Heading(_) | Item::Deed(_) => None,
        }
    }

    fn pad_value(option: &PadOption, app: &App) -> Option<String> {
        crate::play::set_outside(option.key).or_else(|| app.pads.get(option.key)).filter(|v| !v.is_empty())
    }

    /// The value as the row shows it.
    pub fn value(self, app: &App) -> String {
        match self {
            Item::Setting(Field::Title(index)) if app.settings_or_default().title[index].is_none() => {
                let lowered = app.settings_or_default().asked(index).and_then(|level| KNOBS[index].kind.label(level));
                lowered.or_else(|| own_text(index)).map_or_else(|| "Default".to_owned(), |own| format!("Default: {own}"))
            }
            Item::Setting(Field::Profile | Field::Preset) if let Some(at) = self.current(app) => self.choices(app).swap_remove(at),
            Item::Setting(field) => shown(app.settings_or_default(), field).to_owned(),
            Item::Folder(folder) => app.config.as_ref().map(|c| c.folder(folder).display().to_string()).unwrap_or_default(),
            Item::Key(action) => app.keys.shown(action, &app.printed),
            _ => match (self.current(app), self) {
                (Some(at), _) => self.choices(app).swap_remove(at),
                (None, Item::Pad(option)) => Item::pad_value(option, app).unwrap_or_default(),
                (None, _) => String::new(),
            },
        }
    }

    /// On or off, for a row that is only that.
    pub fn switch(self, app: &App) -> Option<bool> {
        (self.choices(app) == ["Off", "On"]).then(|| self.current(app) == Some(1))
    }

    /// The settings with choice `at` taken (`None`: not one of the file's).
    pub fn chosen(self, app: &App, at: usize) -> Option<Settings> {
        let settings = app.settings_or_default();
        let mut next = settings.clone();
        match self {
            Item::Setting(field) => return offered(settings, field, app.monitor).get(at).cloned(),
            Item::OwnSize => return own_sizes(settings, app.monitor).get(at).cloned(),
            Item::Threads => next.conversion_threads = *threads(processors(), settings.conversion_threads).get(at)?,
            Item::Fix(fix) => next.fixes.set(fix, at == 1),
            Item::Pad(_) | Item::Key(_) | Item::SkipIntro | Item::Folder(_) | Item::OldShaders | Item::Heading(_) | Item::Deed(_) => return None,
        }
        Some(next)
    }

    /// The default's place among the choices.
    pub fn default_choice(self, app: &App) -> Option<usize> {
        let (now, default) = (app.settings_or_default(), &app.defaults);
        match self {
            Item::Setting(Field::Profile) => Profile::OFFERED.iter().position(|p| *p == RUNNING),
            // The first of the list.
            Item::Setting(field) if default.undecided.has(field) => Some(0),
            Item::Setting(field) => {
                // The cap's list also has the number in use, which moves the others.
                if field == Field::FpsCap {
                    return now.choices(field).iter().position(|s| s.fps_cap == default.fps_cap);
                }
                // The lists have one order whatever the other settings are.
                let at = default.choices(field).iter().position(|s| s == default)?;
                let mut wanted = now.choices(field).into_iter().nth(at)?;
                if field == Field::Internal {
                    wanted.wide = WideOutput::Off;
                }
                offered(now, field, app.monitor).iter().position(|s| *s == wanted)
            }
            // Off leads the list.
            Item::OwnSize => Some(0),
            Item::Threads => threads(processors(), now.conversion_threads).iter().position(|n| *n == default.conversion_threads),
            Item::Fix(fix) => Some(usize::from(default.fixes.on(fix))),
            Item::Pad(option) => option.choices.iter().position(|c| c.1.is_none()),
            Item::SkipIntro => Some(0),
            Item::Key(_) | Item::Folder(_) | Item::OldShaders | Item::Heading(_) | Item::Deed(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thread_list_ends_at_the_processors_and_keeps_a_number_written_by_hand() {
        assert_eq!(threads(8, None), [None, Some(1), Some(2), Some(4), Some(6), Some(8)]);
        assert_eq!(threads(4, Some(10)), [None, Some(1), Some(2), Some(4), Some(10)]);
    }

    #[test]
    fn the_monitor_decides_how_far_the_resolutions_go() {
        let all = InternalResolution::ALL;
        let small = InternalResolution::P1440;
        assert_eq!(resolutions(None, Some(small)), all[..3], "an unknown monitor");
        assert_eq!(resolutions(Some((5120, 2880)), Some(small)), all);
        for monitor in [(1366, 768), (1920, 1080), (2560, 1440), (3440, 1440)] {
            assert_eq!(resolutions(Some(monitor), Some(small)), all[..3], "4K on {monitor:?} too");
        }
    }

    #[test]
    fn the_5k_output_is_listed_only_with_an_upscaler_and_keeps_it_on() {
        use enginehook_settings::model::Upscaler;
        let mut app = App::for_test();
        app.monitor = Some((5120, 2880));
        let at = |upscaler, internal| Settings { upscaler, internal, render_scale: 50, ..Settings::default() };
        let names = |app: &App, field| Item::Setting(field).choices(app);
        let five = InternalResolution::P2880.label().to_owned();
        app.settings = Ok(at(Upscaler::Native, InternalResolution::P2160));
        assert!(!names(&app, Field::Internal).contains(&five));
        app.settings = Ok(at(Upscaler::Temporal, InternalResolution::P2160));
        assert!(names(&app, Field::Internal).contains(&five));
        app.settings = Ok(at(Upscaler::Temporal, InternalResolution::P2880));
        assert!(!names(&app, Field::Upscaler).contains(&Upscaler::Native.label().to_owned()));
        assert_eq!(names(&app, Field::RenderScale).len(), 5, "the game's choice and four scales");
        assert!(Item::Setting(Field::Internal).current(&app).is_some());
    }

    #[test]
    fn an_ultrawide_monitor_has_its_sizes_in_the_list() {
        use enginehook_settings::model::Upscaler;
        let item = Item::Setting(Field::Internal);
        let mut app = App::for_test();
        app.settings = Ok(Settings { upscaler: Upscaler::Dlss, render_scale: 100, ..Settings::default() });
        app.monitor = Some((2560, 1440));
        assert!(!item.choices(&app).contains(&"3440 x 1440".to_owned()), "16:9 has none");
        app.monitor = Some((5120, 1440));
        let names = item.choices(&app);
        assert_eq!(names.last().map(String::as_str), Some("5120 x 1440"));
        assert!(item.help(&app).contains("5120 x 1440. Ultrawide"));
        for (at, name) in names.iter().enumerate().skip(1) {
            let chosen = item.chosen(&app, at).unwrap();
            assert!(chosen.drawable(), "{name}");
            app.settings = Ok(chosen);
            assert_eq!((item.current(&app), item.value(&app)), (Some(at), name.clone()));
            assert_eq!(item.choices(&app), names, "the same list whichever holds");
            // Back to where it was: a size that needs an upscaler may have lowered the scale.
            app.settings = Ok(Settings { upscaler: Upscaler::Dlss, render_scale: 100, ..Settings::default() });
        }
        // 5120 wide at 100 % is more than the title lights: it goes to 77 %, still DLSS.
        let five = item.chosen(&app, names.len() - 1).unwrap();
        assert_eq!((five.upscaler, five.render_scale, five.output_size()), (Upscaler::Dlss, 77, (5120, 1440)));
        app.settings = Ok(five);
        let back = item.chosen(&app, item.default_choice(&app).unwrap()).unwrap();
        assert_eq!(back.wide, WideOutput::Off);
    }

    #[test]
    fn a_larger_resolution_of_another_pc_stays_until_another_is_picked() {
        let item = Item::Setting(Field::Internal);
        let mut app = App::for_test();
        app.monitor = Some((1920, 1080));
        let five = Settings { internal: InternalResolution::P2880, upscaler: enginehook_settings::model::Upscaler::Temporal, render_scale: 50, ..Settings::default() };
        app.settings = Ok(five);
        let names = item.choices(&app);
        assert_eq!(item.current(&app).map(|at| names[at].as_str()), Some(InternalResolution::P2880.label()));
        app.settings = Ok(item.chosen(&app, item.default_choice(&app).unwrap()).unwrap());
        assert!(app.settings_or_default().undecided.has(Field::Internal));
        assert_eq!(item.value(&app), words::the_game_chooses());
        assert_eq!(item.choices(&app).len(), names.len() - 1);
        app.settings = Ok(item.chosen(&app, 1).unwrap());
        assert!(item.help(&app).ends_with("1920 x 1080"));
    }

    #[test]
    fn a_size_of_the_players_own_takes_the_place_of_the_output_resolution() {
        let mut app = App::for_test();
        app.monitor = Some((3840, 2160));
        let own = Item::OwnSize;
        assert_eq!((own.value(&app).as_str(), own.changed(&app)), (WideOutput::Off.label(), false));
        assert!(own.choices(&app).contains(&"3840 x 1920".to_owned()));
        app.settings.as_mut().unwrap().wide = WideOutput::parse("3000x1200").unwrap();
        assert_eq!((own.value(&app).as_str(), own.changed(&app)), ("3000 x 1200", true));
        app.settings = Ok(own.chosen(&app, own.default_choice(&app).unwrap()).unwrap());
        assert_eq!(app.settings_or_default().wide, WideOutput::Off);
        // 5120 wide is listed only where an upscaler renders less.
        use enginehook_settings::model::Upscaler;
        app.monitor = Some((5120, 1440));
        let listed = |app: &App| own.choices(app).contains(&"5120 x 1440".to_owned());
        app.settings = Ok(Settings { upscaler: Upscaler::Native, ..Settings::default() });
        assert!(!listed(&app));
        app.settings = Ok(Settings { upscaler: Upscaler::Temporal, render_scale: 67, ..Settings::default() });
        assert!(listed(&app));
    }

    #[test]
    fn low_video_memory_says_what_the_card_has_to_do_with_it() {
        const GIB: u64 = 1 << 30;
        let item = Item::Setting(Field::LowVideoMemory);
        let mut app = App::for_test();
        app.pc = None;
        assert_eq!(item.reason(&app), None, "the card was not looked at yet");
        let mut says = |choice: Option<bool>, memory: Option<u64>| {
            app.pc = Some(crate::launcher::pc::Pc { card_memory: memory, ..Default::default() });
            let mut settings = Settings::default();
            if let Some(on) = choice {
                settings = settings.choices(Field::LowVideoMemory).swap_remove(usize::from(on));
            }
            app.settings = Ok(settings);
            // The help says what it does in every state, also before the first start.
            assert_eq!(item.help(&app), help_text(app.settings_or_default(), Field::LowVideoMemory));
            let (risk, why) = item.reason(&app).unwrap();
            assert!(!risk);
            why
        };
        // An 8 GB card tells a little less than 8 GiB.
        let small = Some(8_176 << 20);
        assert_eq!(says(Some(true), small), "On: this card has 8 GB.");
        assert_eq!(says(Some(false), Some(16 * GIB)), "Off: this card has 16 GB.");
        assert!(says(Some(false), small).contains("8 GB or less it is on at the first start, unless"));
        assert!(says(Some(true), Some(12 * GIB)).starts_with("This card has 12 GB. With more than 8 GB"));
        assert!(says(None, small).starts_with("The next start of the game"));
        assert!(says(None, None).contains("could not be read"));
    }

    #[test]
    fn a_lowered_row_shows_the_level_it_has_and_the_players_own_stays() {
        let mirrors = Item::Setting(Field::Title(enginehook_settings::knobs::by_key("planar_reflections").unwrap()));
        let Item::Setting(Field::Title(index)) = mirrors else { unreachable!() };
        let mut app = App::for_test();
        for (on, chosen, want) in [(false, None, "Default: High"), (true, None, "Default: Low"), (true, Some(1), "Medium")] {
            let mut settings = Settings { low_video_memory: on, ..Settings::default() };
            settings.title[index] = chosen;
            app.settings = Ok(settings);
            assert_eq!(mirrors.value(&app), want);
        }
    }

    #[test]
    fn every_row_has_a_name_help_and_a_default_among_its_choices() {
        let app = App::for_test();
        for group in groups(true) {
            assert!(!group.items.is_empty() && !group.note.is_empty());
            for item in group.items {
                if matches!(item, Item::Heading(_)) {
                    continue;
                }
                assert!(!item.label().is_empty() && !item.help(&app).is_empty(), "{}", item.label());
                let shown_only = !item.state().adjustable() || matches!(item, Item::Setting(Field::Profile));
                if !shown_only && !matches!(item, Item::Key(_) | Item::Folder(_) | Item::OldShaders | Item::Deed(_)) {
                    let at = item.default_choice(&app).unwrap();
                    assert!(at < item.choices(&app).len(), "{}", item.label());
                }
            }
        }
    }

    #[test]
    fn a_file_from_when_the_keyboard_had_to_be_turned_on_still_says_on() {
        let mut app = App::for_test();
        let item = CONTROLS.iter().find(|o| o.key == "ENGINEHOOK_MNK").map(Item::Pad).unwrap();
        for (written, on) in [(None, true), (Some("1"), true), (Some("0"), false)] {
            app.pads.set("ENGINEHOOK_MNK", written);
            assert_eq!(item.switch(&app), Some(on), "{written:?}");
            assert_eq!(Item::Key(Action::A).locked(&app).is_none(), on);
        }
    }

    /// `xbox-pad` was our word for the letters, before the program we stand on had one.
    #[test]
    fn a_file_with_our_earlier_word_for_the_letters_still_has_them() {
        let mut app = App::for_test();
        let item = CONTROLS.iter().find(|o| o.key == "ENGINEHOOK_PROMPTS").map(Item::Pad).unwrap();
        for (written, name) in [(None, "Controller in use"), (Some("playstation"), "PlayStation"), (Some("xbox-keys"), "Xbox"), (Some("xbox-pad"), "Xbox")] {
            app.pads.set("ENGINEHOOK_PROMPTS", written);
            assert_eq!(item.current(&app).map(|at| item.choices(&app).swap_remove(at)).as_deref(), Some(name), "{written:?}");
        }
    }

    /// Both interfaces draw the settings table: a row of it is in each once.
    #[test]
    fn every_setting_of_the_table_and_every_menu_row_is_here_once() {
        let fields: Vec<Field> = (groups(true).iter().flat_map(|g| &g.items))
            .filter_map(|i| if let Item::Setting(field) = i { Some(*field) } else { None })
            .collect();
        let count = |field| fields.iter().filter(|f| **f == field).count();
        for (index, knob) in KNOBS.iter().enumerate() {
            assert_eq!(count(Field::Title(index)), 1, "{}", knob.key);
        }
        for tab in Tab::ALL {
            for row in tab.rows(true) {
                if let Row::Set(field) = row {
                    assert_eq!(count(field), 1, "{field:?}");
                    assert!(place_of(field).is_some());
                }
            }
        }
    }

    #[test]
    fn a_search_finds_names_help_and_topics() {
        let app = App::for_test();
        let names = |find: &str| found(&app, find).items.iter().map(|i| i.label()).collect::<Vec<_>>();
        assert_eq!(names("local light")[0], "Local light shadows");
        assert!(names("SHADOW").len() > 5 && names("shadow lamp").len() < names("shadow").len());
        assert!(names("light and shadows").contains(&"Volumetrics lighting"), "by its topic");
        assert!(names("frame cap").contains(&"Frame cap"), "the port's own too");
        assert!(names("no such words").is_empty());
        let every = groups(true).iter().flat_map(|g| &g.items).filter(|i| !matches!(i, Item::Heading(_) | Item::Deed(_))).count();
        assert_eq!(names("").len(), every);
    }
}
