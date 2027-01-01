//! The one shared settings state, reached from four threads:
//!
//! - the title client's message thread: [`key`] for every key down;
//!   [`pointer`] and its neighbours for the mouse, [`pad`] from the input poll,
//!   while the menu is open;
//! - the present thread: [`visible`] (one atomic load per present) and, only
//!   while something shows, [`counter`], [`opening`] and [`revision`];
//! - the menu's worker: [`scene`], when the revision changed;
//! - the title's settings-update thread (seam `policy/title-settings`):
//!   [`title_request_waiting`] (one atomic load per update) and, only then
//!   or while the Graphics tab shows, [`take_title_request`],
//!   [`note_title_own`], [`title_request_held`] and [`publish_title_levels`];
//! - the title's render thread (seam `upscale/choice`): [`upscaler_waiting`]
//!   (one atomic load per frame) and, only then, [`take_upscaler_choice`],
//!   [`upscaler_held`], [`upscaler_refused`] and [`upscaler_taken`].
//!
//! The lock is taken only on a key, while something shows, or while a title
//! request waits; a closed menu with the overlay off costs two relaxed loads
//! per frame.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32, Ordering};
use std::time::Instant;

use enginehook_keys::bindings::Action;
use enginehook_text::m;

use crate::achievements::Standings;
use crate::distances::Distances;
use crate::file::{self, FileError, Read, Unknown};
use crate::first_start::Found;
use crate::hdr::HDR_KNOBS;
use crate::neural::NEURAL_KNOBS;
use crate::speed::{SPEED_KNOBS, SpeedKnob};
use crate::input::{self, Key};
use crate::knobs::{self, KNOB_COUNT, KNOBS, Store, TitleRequest};
use crate::menu::{Effect, Menu, Tab};
use crate::model::{Field, FpsCap, Language, PerfOverlay, PresentMode, Settings, Upscaler};
use crate::upscaling::Live;

pub mod title_menu;
mod pointer;
pub mod shortcuts;
pub use pointer::{opening, pad, pointer, press, release, revision, scene, wheel};

/// Menu open or performance overlay on.
static VISIBLE: AtomicBool = AtomicBool::new(false);
/// The detailed performance panel is on: the backend draws it.
static PANEL: AtomicBool = AtomicBool::new(false);
/// What the counter is, for the worker that draws it: the level in the low
/// byte ([`PerfOverlay::ALL`]), then the corner, then the size.
static COUNTER: AtomicU32 = AtomicU32::new(0);
/// The menu shows the title's settings: the update reads the live levels.
static WANTS_LEVELS: AtomicBool = AtomicBool::new(false);
/// The menu shows the achievements: its picture reads them.
static SHOWS_ACHIEVEMENTS: AtomicBool = AtomicBool::new(false);
static ACHIEVEMENTS: OnceLock<fn() -> Option<Standings>> = OnceLock::new();
/// The menu is open: every polled key belongs to the menu.
static MENU_OPEN: AtomicBool = AtomicBool::new(false);
/// The present mode is v-sync (one relaxed load per present).
static PRESENT_VSYNC: AtomicBool = AtomicBool::new(false);
/// The frame cap, as [`FpsCap::word`] (one relaxed load per frame).
static FPS_CAP: AtomicU32 = AtomicU32::new(FpsCap::Uncapped.word());
/// Frames to generate to each of the title's (one relaxed load per present).
static GENERATED: AtomicU8 = AtomicU8::new(0);
static SHARP_HUD: AtomicBool = AtomicBool::new(true);
/// NVIDIA Reflex: 0 off, 1 on, 2 with boost (one relaxed load per frame).
static REFLEX: AtomicU8 = AtomicU8::new(0);
/// Ray Reconstruction: 0 off, else one more than its model's number.
static RAYS: AtomicU8 = AtomicU8::new(0);
/// NVIDIA's neural rendering is wanted (a relaxed load or two per frame).
static NEURAL_RENDERING: AtomicBool = AtomicBool::new(false);
/// The RenoDX controls, by [`crate::hdr::HdrKnob`] (relaxed loads per HDR present).
static HDR_LOOK: [AtomicU16; HDR_KNOBS] = [const { AtomicU16::new(0) }; HDR_KNOBS];
/// How strongly DLSS 5 works, by [`crate::neural::NeuralKnob`], in percent.
static NEURAL_LOOK: [AtomicU16; NEURAL_KNOBS] = [const { AtomicU16::new(100) }; NEURAL_KNOBS];
/// The numbers of [`crate::speed`], their bits; [`UNREAD`] until a file was read.
static SPEED: [AtomicU32; SPEED_KNOBS] = [const { AtomicU32::new(UNREAD) }; SPEED_KNOBS];
const UNREAD: u32 = u32::MAX;
/// The first person view may be used (one relaxed load per view update).
static FIRST_PERSON: AtomicBool = AtomicBool::new(false);
/// The degrees the first person view sees across, 0 the title's own (one
/// relaxed load per frame).
static FIRST_PERSON_FOV: AtomicU8 = AtomicU8::new(0);
static THIRD_PERSON_FOV: AtomicU8 = AtomicU8::new(0);
/// The texture detail in percent of the title's own (one relaxed load per
/// frame).
static TEXTURE_DETAIL: AtomicU8 = AtomicU8::new(100);
/// The distances of grass, ground and surroundings, as [`Distances::code`] (one
/// relaxed load per frame).
static DISTANCES: AtomicU8 = AtomicU8::new(0);
/// The strength of the title's own sharpening, as `f32` bits; [`LEFT`]: the
/// title's (one relaxed load per settings update).
static SHARPNESS: AtomicU32 = AtomicU32::new(LEFT);
/// The strength of FSR 4's sharpening, likewise (one relaxed load per dispatch).
static FSR_SHARPNESS: AtomicU32 = AtomicU32::new(LEFT);
/// No choice, in a word of `f32` bits (no number).
const LEFT: u32 = u32::MAX;
/// A title request waits for the title's settings update.
static REQUEST_WAITING: AtomicBool = AtomicBool::new(false);
/// Another picture choice (output, upscaler) waits for the title's render thread.
static UPSCALER_WAITING: AtomicBool = AtomicBool::new(false);
/// Who records the frames ([`on_frame_log_key`]).
static FRAME_LOG: OnceLock<fn()> = OnceLock::new();
/// Who changes the title's window ([`on_window_mode`]).
static WINDOW_MODE: OnceLock<fn()> = OnceLock::new();
/// The title's window covers the whole screen ([`window_covers`]).
static FULL_SCREEN: AtomicBool = AtomicBool::new(false);

static HUB: Mutex<Option<Hub>> = Mutex::new(None);

struct Hub {
    settings: Settings,
    /// The settings the log was last told ([`tell_changes`]).
    told: Settings,
    menu: Menu,
    path: Option<PathBuf>,
    /// The file was refused (it is not written over until the user changes
    /// something) or has a line that is not used: the menu says so.
    status: Option<String>,
    live: Option<[u32; KNOB_COUNT]>,
    request: Option<TitleRequest>,
    /// The title's own values, read once before this run's first request
    /// reached the title (`None` until then).
    own: Option<[u32; KNOB_COUNT]>,
    /// Members this run asked the title for: given back to the title, they
    /// are asked at their [`Hub::own`] value.
    asked: [bool; KNOB_COUNT],
    /// Called at the menu's first opening ([`at_first_opening`]).
    first_opening: Option<Box<dyn FnOnce() + Send>>,
    /// Why a waiting request is held (the seam's gate), shown in the menu.
    held: Option<&'static str>,
    /// The file's lines that are not used, until [`take_unused`].
    unused: (Vec<FileError>, Vec<Unknown>),
    /// The file is there and cannot be read: only the player's own save replaces it.
    unreadable: bool,
    /// What the first start had to say, on the status line for this run.
    note: Option<enginehook_text::Text>,
    /// The upscaler choice of the running title (`None` before
    /// [`upscaler_runs`]).
    upscaler: Option<Live>,
    /// The mouse and the pad in the menu.
    hands: pointer::Hands,
}

impl Hub {
    fn new(settings: Settings, path: Option<PathBuf>, status: Option<String>) -> Hub {
        Hub {
            told: settings.clone(),
            settings,
            menu: Menu::default(),
            path,
            status,
            live: None,
            request: None,
            own: None,
            asked: [false; KNOB_COUNT],
            first_opening: None,
            held: None,
            unused: Default::default(),
            unreadable: false,
            note: None,
            upscaler: None,
            hands: pointer::Hands::default(),
        }
    }

    fn publish_flags(&self) {
        let visible = self.menu.open || self.settings.perf_overlay != PerfOverlay::Off;
        VISIBLE.store(visible, Ordering::Release);
        // One atomic store once the language was read; a change redraws the menu.
        enginehook_text::set_language(self.settings.interface_language);
        let level = PerfOverlay::ALL.iter().position(|level| *level == self.settings.perf_overlay).unwrap_or(0) as u32;
        let (corner, size) = (self.settings.overlay_corner.index(), self.settings.counter_size.index());
        COUNTER.store(level | u32::from(corner) << 8 | u32::from(size) << 16, Ordering::Release);
        PANEL.store(self.settings.perf_overlay == PerfOverlay::Full, Ordering::Release);
        pointer::publish(self.menu.open);
        PRESENT_VSYNC.store(self.settings.present == PresentMode::Vsync, Ordering::Release);
        FPS_CAP.store(self.settings.fps_cap.word(), Ordering::Release);
        // Without the depth and motion an upscaler is handed none can be made.
        let generated = if self.settings.upscaler.uses_render_scale() { self.settings.frame_generation.generated() } else { 0 };
        GENERATED.store(generated as u8, Ordering::Release);
        SHARP_HUD.store(self.settings.sharp_hud, Ordering::Release);
        REFLEX.store(self.settings.reflex.number() as u8, Ordering::Release);
        RAYS.store(self.settings.rays().map_or(0, |model| model as u8 + 1), Ordering::Release);
        SPEED_LIMITER.store(self.settings.speed_limiter, Ordering::Release);
        RUMBLE.store(self.settings.rumble, Ordering::Release);
        TRIGGER_RUMBLE.store(self.settings.trigger_rumble.percent(), Ordering::Release);
        NEURAL_RENDERING.store(self.settings.neural_rendering, Ordering::Release);
        for (at, value) in NEURAL_LOOK.iter().zip(self.settings.neural_look.values()) {
            at.store(value, Ordering::Relaxed);
        }
        for (at, value) in HDR_LOOK.iter().zip(self.settings.hdr_look.values()) {
            at.store(value, Ordering::Relaxed);
        }
        FIRST_PERSON.store(self.settings.first_person, Ordering::Release);
        let fov = if self.settings.first_person { self.settings.first_person_fov.degrees() } else { 0 };
        FIRST_PERSON_FOV.store(fov, Ordering::Release);
        THIRD_PERSON_FOV.store(self.settings.third_person_fov.degrees(), Ordering::Release);
        TEXTURE_DETAIL.store(self.settings.texture_detail.percent(), Ordering::Release);
        for knob in SpeedKnob::ALL {
            SPEED[knob as usize].store(self.settings.speed.value(knob).to_bits(), Ordering::Release);
        }
        DISTANCES.store(self.settings.distances.code(), Ordering::Release);
        SHARPNESS.store(self.settings.sharpness().map_or(LEFT, f32::to_bits), Ordering::Release);
        FSR_SHARPNESS.store(self.settings.fsr_sharpness().map_or(LEFT, f32::to_bits), Ordering::Release);
        WANTS_LEVELS.store(self.menu.open && self.menu.tab.has_groups(), Ordering::Release);
        SHOWS_ACHIEVEMENTS.store(self.menu.open && self.menu.tab == Tab::Achievements, Ordering::Release);
    }

    fn publish_upscaler(&self) {
        UPSCALER_WAITING.store(self.upscaler.as_ref().is_some_and(Live::waits), Ordering::Release);
    }

    /// Puts title member `index` back to the title's own when the card cannot do
    /// what was chosen; answers why. Choosing the value the title ships asks
    /// nothing of the card.
    fn refuse_unavailable(&mut self, index: usize) -> Option<&'static str> {
        let why = self.menu.limits.unavailable[index]?;
        let knob = &KNOBS[index];
        self.settings.title[index].take_if(|choice| knob.kind.bits(*choice) != knob.own).map(|_| why)
    }

    /// Queues every title level the settings set (the title's `settings.xml`
    /// cannot hold these enum members, so they are asked again each run),
    /// and the title's own value of every member this run asked and the
    /// user gave back. Replaces a request still waiting, also by nothing: a
    /// level the user gave back to the title is never asked by an older
    /// request. Answers whether a request waits.
    fn queue_title_levels(&mut self) -> bool {
        let asked = self.settings.asked_levels();
        let mut restore = [None; KNOB_COUNT];
        for (i, slot) in restore.iter_mut().enumerate() {
            if asked[i].is_some() {
                self.asked[i] = true;
            } else if self.asked[i] {
                // The shipped value first: the one read can be an earlier
                // choice of ours that the title kept in its own file.
                *slot = self.own.map(|own| crate::profiles::shipped(i).unwrap_or(own[i]));
            }
        }
        let request = TitleRequest::with_restore(&asked, &restore);
        let waiting = !request.is_empty();
        self.request = waiting.then_some(request);
        if !waiting {
            self.held = None;
        }
        REQUEST_WAITING.store(waiting, Ordering::Release);
        waiting
    }
}

fn with<R>(f: impl FnOnce(&mut Hub) -> R) -> Option<R> {
    let mut hub = HUB.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    hub.as_mut().map(f)
}

/// Loads the file at `path`, with a line for every setting of this build
/// ([`file::bring_up_to_date`]) (a missing file is the defaults; a refused one
/// is the defaults with the reason shown in the menu) and makes the hub.
/// Returns the settings and the refusal, for the boot's own log. A second
/// call keeps the first hub.
pub fn init(path: PathBuf) -> (Settings, Option<FileError>) {
    // Only a file known to be absent: one that cannot be looked at is refused below.
    let absent = matches!(path.try_exists(), Ok(false));
    match file::bring_up_to_date(&path) {
        Ok(true) => tracing::info!("the settings file lacked settings of this version: it has every one now, and the values are as before"),
        Ok(false) => {}
        Err(error) => tracing::warn!(%error, "the settings file could not be brought up to date"),
    }
    let (read, error) = match file::load_all(&path) {
        Ok(read) => (read, None),
        Err(error) => (Read::default(), Some(error)),
    };
    let mut settings = read.settings.clone();
    if absent {
        settings = Settings::before_first_start();
    }
    // The file's language is known only now: the line is in it from the start.
    enginehook_text::set_language(settings.interface_language);
    let status = (error.as_ref().map(|e| m::f10_status_file_unused(file::FILE_NAME, &e.to_string())))
        .or_else(|| read.first_unused().map(|line| m::f10_status_line_unused(file::FILE_NAME, &line)));
    let mut hub = HUB.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if hub.is_none() {
        let mut fresh = Hub::new(settings.clone(), Some(path), status);
        fresh.unused = (read.wrong, read.unknown);
        fresh.unreadable = error.is_some();
        fresh.queue_title_levels();
        fresh.publish_flags();
        *hub = Some(fresh);
    }
    (settings, error)
}

/// The lines of the file read at [`init`] that are not used, the wrong ones and
/// those this build does not know, once, for the boot's own log.
pub fn take_unused() -> (Vec<FileError>, Vec<Unknown>) {
    with(|hub| std::mem::take(&mut hub.unused)).unwrap_or_default()
}

/// Whether [`first_start`] has something to decide: no settings file was there
/// at [`init`], or the launcher wrote one before the game had asked the card.
pub fn first_start_due() -> bool {
    with(|hub| hub.settings.undecided.any()).unwrap_or(false)
}

/// Decides what the first start has to ([`Settings::decide`]), once, and writes
/// it to the file. `None` when it is not due: a file with every row chosen is
/// never touched.
/// With a failed write, and beside a file that cannot be read, the choice holds
/// for this run and the next start decides again.
pub fn first_start(monitor: Option<(u32, u32)>, found: Option<Found>) -> Option<(Settings, Option<FileError>)> {
    first_start_on(monitor, found, None)
}

/// [`first_start`] for a card of `memory` bytes ([`Settings::fit`]).
pub fn first_start_on(monitor: Option<(u32, u32)>, found: Option<Found>, memory: Option<u64>) -> Option<(Settings, Option<FileError>)> {
    with(|hub| {
        let due = hub.settings.undecided;
        if !due.any() {
            return None;
        }
        hub.settings.decide(monitor, found);
        hub.settings.fit(due, memory);
        hub.queue_title_levels();
        hub.told = hub.settings.clone();
        // Of no use to a player who chose the upscaler.
        hub.note = found.and_then(Found::note).filter(|_| due.has(Field::Upscaler));
        let error = hub.path.as_ref().filter(|_| !hub.unreadable).and_then(|path| file::save(path, &hub.settings).err());
        // What was wrong in the file still is, and nobody saw it yet.
        hub.status = error.as_ref().map(|e| m::f10_status_not_saved(&e.to_string())).or(hub.status.take());
        hub.publish_flags();
        Some((hub.settings.clone(), error))
    })
    .flatten()
}

/// No frame cap and no v-sync for this run: the benchmark's, before the seams
/// read the settings. Not written to the file, and no change by the user.
pub fn lift_frame_limits() {
    with(|hub| {
        for settings in [&mut hub.settings, &mut hub.told] {
            (settings.fps_cap, settings.present) = (FpsCap::Uncapped, PresentMode::TearingVrr);
        }
        hub.publish_flags();
    });
}

/// The player chose another number of conversion threads on the page of the
/// preparation in another window, which writes the file itself: a later save of
/// these settings keeps it.
pub fn conversion_threads(chosen: Option<u16>) {
    with(|hub| {
        for settings in [&mut hub.settings, &mut hub.told] {
            settings.conversion_threads = chosen;
        }
    });
}

/// [`conversion_threads`], chosen in this process: written to the file too.
pub fn save_conversion_threads(chosen: Option<u16>) {
    conversion_threads(chosen);
    with(save);
}

/// The settings as they are now (defaults before [`init`]).
pub fn settings() -> Settings {
    with(|hub| hub.settings.clone()).unwrap_or_default()
}

/// The language chosen ([`Language::Auto`] before [`init`]).
pub fn language() -> Language {
    with(|hub| hub.settings.language).unwrap_or(Language::Auto)
}

/// The language the title runs in: the choice, or for [`Language::Auto`]
/// the Windows display language mapped to one the title ships. The one
/// resolution both the HLE locale answer and the profile override use.
pub fn resolved_language() -> Language {
    language().resolve(crate::locale::windows_display_locale())
}

/// Whether the title's subtitles are on (the default before [`init`]).
pub fn subtitles() -> bool {
    with(|hub| hub.settings.subtitles).unwrap_or_else(|| Settings::default().subtitles)
}

/// The card cannot do title member `index` (`why` in words, `name` the
/// refusal): the row takes no value in the menu, and a file that asked for
/// more than the title's shipped value goes back to the title's own, saying
/// so. Answers whether the file asked. Call it before [`start_stores`] is read.
pub fn title_unavailable(index: usize, why: &'static str, name: &'static str) -> bool {
    with(|hub| {
        hub.menu.limits.unavailable[index] = Some(why);
        let asked = hub.refuse_unavailable(index).is_some();
        if asked {
            save(hub);
            let unsaved = hub.status.take().map_or_else(String::new, |status| format!("; {status}"));
            hub.status = Some(format!("{}{unsaved}", m::f10_status_not_applied(why, name)));
        }
        asked
    })
    .unwrap_or(false)
}

/// Why this PC's graphics card cannot do title member `index`; `None`: it can.
pub fn unavailable(index: usize) -> Option<&'static str> {
    with(|hub| hub.menu.limits.unavailable.get(index).copied().flatten()).flatten()
}

/// This PC's graphics card has no FSR 4: from here the menu does not take it.
/// The settings stay as they are.
pub fn fsr4_unavailable() {
    with(|hub| {
        hub.menu.limits.no_fsr4 = true;
        pointer::touch();
    });
}

/// `asked` is called once, when the menu opens for the first time in this run:
/// for what only the menu needs to know. On the message thread, under the hub's
/// lock: it starts its work elsewhere and calls nothing of the hub itself.
pub fn at_first_opening(asked: impl FnOnce() + Send + 'static) {
    with(|hub| hub.first_opening = Some(Box::new(asked)));
}

/// Whether the menu offers FSR 4: nothing has said that the card has none.
pub fn offers_fsr4() -> bool {
    with(|hub| !hub.menu.limits.no_fsr4).unwrap_or(true)
}

/// What the seam `policy/profile-override` writes for the members the title
/// reads once at its init ([`knobs::start_stores`]).
pub fn start_stores() -> Vec<Store> {
    knobs::start_stores(&settings().asked_levels(), crate::profiles::shipped)
}

/// What the seam `policy/profile-override` writes once, into the title's first
/// apply: every member the title can be asked in play too, at the player's choice.
pub fn asked_stores() -> Vec<Store> {
    TitleRequest::with_restore(&settings().asked_levels(), &[None; KNOB_COUNT]).stores
}

/// Whether the user chose v-sync: the present lane's per-present read.
#[inline]
pub fn present_vsync() -> bool {
    PRESENT_VSYNC.load(Ordering::Relaxed)
}

/// Nanoseconds from one frame to the next under the cap chosen now, on the
/// monitor the window is on now; `None`: no cap. The limiter's per-frame read.
#[inline]
pub fn frame_period_ns() -> Option<i64> {
    let present = if present_vsync() { PresentMode::Vsync } else { PresentMode::TearingVrr };
    let cap = FpsCap::of_word(FPS_CAP.load(Ordering::Relaxed));
    let period = cap.period_ns(present, enginehook_contract::monitor::rate())?;
    // The automatic cap is the monitor's: the generated frames count in it. A
    // number is the game's own frames.
    let shown = if cap == FpsCap::Auto && crate::nvidia::missing().generation.is_none() { 1 + i64::from(generated_frames()) } else { 1 };
    Some(period * shown)
}

/// Frames to generate to each of the title's, 0 for none; also 0 in a start that
/// began without them ([`crate::nvidia::Missing::generation_later`]).
#[inline]
pub fn generated_frames() -> u32 {
    if crate::nvidia::missing().generation_later { 0 } else { u32::from(GENERATED.load(Ordering::Relaxed)) }
}

/// The number of a row of [`crate::speed`] as it is now: one relaxed load.
#[inline]
pub fn speed(knob: SpeedKnob) -> f32 {
    match SPEED[knob as usize].load(Ordering::Relaxed) {
        UNREAD => knob.choices()[0].2,
        bits => f32::from_bits(bits),
    }
}

/// Whether the generated frames are told where the interface is.
#[inline]
pub fn sharp_hud() -> bool {
    SHARP_HUD.load(Ordering::Relaxed)
}

/// NVIDIA Reflex: 0 off, 1 on, 2 on with boost.
#[inline]
pub fn reflex() -> u32 {
    u32::from(REFLEX.load(Ordering::Relaxed))
}

/// Ray Reconstruction: `None` off, else its model's number, 0 by the size.
#[inline]
pub fn ray_reconstruction() -> Option<u32> {
    RAYS.load(Ordering::Relaxed).checked_sub(1).map(u32::from)
}

/// The RenoDX controls as they are now, in the order of
/// [`crate::hdr::HdrKnob::ALL`]: the present lane's read, once an HDR present.
pub fn hdr_look() -> [u16; HDR_KNOBS] {
    std::array::from_fn(|at| HDR_LOOK[at].load(Ordering::Relaxed))
}

/// How NVIDIA's neural rendering works, in the order of
/// [`crate::neural::NeuralKnob::ALL`] (eight relaxed loads a frame).
pub fn neural_look() -> [u16; NEURAL_KNOBS] {
    std::array::from_fn(|at| NEURAL_LOOK[at].load(Ordering::Relaxed))
}

/// Whether NVIDIA's neural rendering is wanted now.
#[inline]
pub fn neural_rendering() -> bool {
    NEURAL_RENDERING.load(Ordering::Relaxed)
}

/// Its key: the other way round, and written. Answers whether it is on now.
pub fn switch_neural_rendering() -> bool {
    with(|hub| {
        hub.settings.neural_rendering = !hub.settings.neural_rendering;
        hub.publish_flags();
        pointer::touch();
        // An open menu writes the file when it closes.
        if hub.menu.open {
            hub.menu.dirty = true;
        } else {
            save(hub);
        }
    });
    neural_rendering()
}

/// DLSS is chosen and cannot run here (`why`): this run has no upscaler, and
/// the menu says so. The file keeps the choice until the user changes one.
pub fn without_dlss(why: &str) {
    with(|hub| {
        for settings in [&mut hub.settings, &mut hub.told] {
            settings.upscaler = crate::model::Upscaler::Native;
            settings.keep_drawable();
        }
        hub.status = Some(format!("DLSS: {why}"));
        hub.queue_title_levels();
        hub.publish_flags();
    });
}

/// Whether the key of the first person view does something.
#[inline]
pub fn first_person() -> bool {
    FIRST_PERSON.load(Ordering::Relaxed)
}

static SPEED_LIMITER: AtomicBool = AtomicBool::new(false);
static TRIGGER_RUMBLE: AtomicU8 = AtomicU8::new(crate::trigger_rumble::TriggerRumble::Off.percent());

static RUMBLE: AtomicU8 = AtomicU8::new(100);

/// How hard the pads' grips shake, in percent of the title's own levels.
#[inline]
pub fn rumble() -> u8 {
    RUMBLE.load(Ordering::Relaxed)
}

/// How hard an Xbox pad's trigger motors tell of the vehicle, in percent.
#[inline]
pub fn trigger_rumble() -> u8 {
    TRIGGER_RUMBLE.load(Ordering::Relaxed)
}

/// Whether the PS5's speed limiter and its notch in R2 are on.
#[inline]
pub fn speed_limiter() -> bool {
    SPEED_LIMITER.load(Ordering::Relaxed)
}

/// The degrees the first person view is to see across a 16:9 picture; 0: the
/// title's own, or the view is off.
#[inline]
pub fn first_person_fov() -> u8 {
    FIRST_PERSON_FOV.load(Ordering::Relaxed)
}

/// The degrees across that the view from behind sees; 0: the title's own.
pub fn third_person_fov() -> u8 {
    THIRD_PERSON_FOV.load(Ordering::Relaxed)
}

/// The detail the title is to ask of every streamed texture, in percent of its
/// own; 100: nothing changes.
#[inline]
pub fn texture_detail() -> u8 {
    TEXTURE_DETAIL.load(Ordering::Relaxed)
}

/// How far the title is to show grass, ground and surroundings in detail.
#[inline]
pub fn distances() -> Distances {
    Distances::of_code(DISTANCES.load(Ordering::Relaxed))
}

/// The strength chosen for the title's own sharpening, 0 to 1; `None`: the title's.
#[inline]
pub fn sharpness() -> Option<f32> {
    let bits = SHARPNESS.load(Ordering::Relaxed);
    (bits != LEFT).then(|| f32::from_bits(bits))
}

/// The strength of FSR 4's sharpening, above 0 to 1; `None`: off.
#[inline]
pub fn fsr_sharpness() -> Option<f32> {
    let bits = FSR_SHARPNESS.load(Ordering::Relaxed);
    (bits != LEFT).then(|| f32::from_bits(bits))
}

/// Whether the overlay draws anything: the present's per-frame check.
#[inline]
pub fn visible() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}

/// Whether the detailed performance panel shows.
#[inline]
pub fn panel() -> bool {
    PANEL.load(Ordering::Relaxed)
}

/// The counter's level, corner and size, and a number that changes with any
/// of them (one relaxed load): the present thread and the counter's worker
/// never take the hub's lock.
#[inline]
pub fn counter() -> (PerfOverlay, crate::hud::Corner, crate::hud::Size, u32) {
    let word = COUNTER.load(Ordering::Relaxed);
    let level = PerfOverlay::ALL[(word & 0xFF) as usize % PerfOverlay::ALL.len()];
    (level, crate::hud::Corner::from_index((word >> 8) as u8), crate::hud::Size::from_index((word >> 16) as u8), word)
}

/// The settings with the picture choice the title runs now, which the rows
/// may be ahead of.
pub fn running() -> Settings {
    with(|hub| {
        let mut settings = hub.settings.clone();
        if let Some(live) = &hub.upscaler {
            live.running().put(&mut settings);
        }
        settings
    })
    .unwrap_or_default()
}

/// A key down from the title client (`code` as the bindings name it, Shift
/// held or not, auto-repeat or not): the keys of the menu, the performance
/// overlay and the frame log, and those that steer the open menu. `true`: the
/// key is ours and the title must not see it. A repeat of the first three, and
/// of Enter in the menu, does nothing (one step per press).
pub fn key(code: u32, shift: bool, repeat: bool) -> bool {
    let key = match u8::try_from(code).ok().and_then(shortcuts::pressed) {
        Some(Action::RecordFrames) => {
            // Outside the hub's lock: the taker asks for the settings.
            if let Some(pressed) = FRAME_LOG.get().filter(|_| !repeat) {
                pressed();
            }
            return true;
        }
        Some(Action::PerformanceDisplay) => Key::Overlay,
        Some(Action::SettingsMenu) => Key::Menu,
        // The window's own.
        Some(_) => return false,
        None => match input::from_vk(code, shift) {
            Some(key) => key,
            None => return false,
        },
    };
    let answer = with(|hub| {
        if key == Key::Overlay {
            if !repeat {
                hub.settings.perf_overlay = hub.settings.perf_overlay.next();
                hub.menu.dirty |= hub.menu.open;
                if !hub.menu.open {
                    save(hub);
                }
            }
            hub.publish_flags();
            return true;
        }
        if key != Key::Menu && !hub.menu.open {
            return false;
        }
        // Held down they press once: what Enter asks is answered by a new press.
        if repeat && matches!(key, Key::Menu | Key::Enter) {
            return true;
        }
        hub.menu.by_pad = false;
        press_key(hub, key);
        true
    });
    answer.unwrap_or(false)
}

/// `key` in the menu, and what follows from it.
fn press_key(hub: &mut Hub, key: Key) {
    let before = hub.settings.clone();
    let mut effect = hub.menu.key(key, &mut hub.settings);
    if matches!(key, Key::Left | Key::Right | Key::Enter) {
        let Hub { menu, settings, .. } = hub;
        past_the_refused(menu, settings, &before, &mut effect, |menu, settings| menu.key(key, settings));
    }
    follow(hub, before, effect);
}

/// Goes on in the same direction (`again`) past the upscalers this card cannot do:
/// the one behind them must be within reach.
fn past_the_refused(menu: &mut Menu, settings: &mut Settings, before: &Settings, effect: &mut Effect, again: impl Fn(&mut Menu, &mut Settings) -> Effect) {
    for _ in 0..Upscaler::ALL.len() {
        if settings.upscaler == before.upscaler || menu.limits.no_upscaler(settings.upscaler).is_none() {
            return;
        }
        *effect = again(menu, settings);
    }
}

/// What follows from a key or a click in the menu that found the settings as
/// `before`.
fn follow(hub: &mut Hub, before: Settings, effect: Effect) {
    match effect {
        // As the title's rows: it goes back at once, and says why.
        Effect::Changed(_) if before.upscaler != hub.settings.upscaler && let Some(why) = hub.menu.limits.no_upscaler(hub.settings.upscaler) => {
            hub.settings = before;
            hub.status = Some(why.to_owned());
        }
        Effect::Changed(field) if field.of_the_title() || field == Field::LowVideoMemory => {
            // A choice the card cannot do goes back at once, and says why.
            for index in 0..KNOB_COUNT {
                if let Some(why) = hub.refuse_unavailable(index) {
                    hub.status = Some(why.to_owned());
                }
            }
            hub.queue_title_levels();
        }
        Effect::Changed(field @ (Field::Internal | Field::Upscaler | Field::RenderScale | Field::Fsr4Model | Field::DlssModel)) => {
            if let Some(live) = hub.upscaler.as_mut() {
                live.change(&hub.settings, Instant::now());
            }
            hub.publish_upscaler();
            // Soft shadows without a choice go by DLSS.
            if field == Field::Upscaler {
                hub.queue_title_levels();
            }
        }
        Effect::Closed { dirty: true } => save(hub),
        Effect::WindowMode => {
            if let Some(change) = WINDOW_MODE.get() {
                change();
            }
        }
        Effect::Opened => {
            hub.menu.full_screen = FULL_SCREEN.load(Ordering::Relaxed);
            if let Some(asked) = hub.first_opening.take() {
                asked();
            }
        }
        Effect::Changed(_) | Effect::Uncovered | Effect::Closed { dirty: false } | Effect::None => {}
    }
    if !hub.menu.open {
        hub.live = None;
    }
    hub.publish_flags();
}

/// Whether the menu is open: keyboard and mouse are then its own.
#[inline]
pub fn menu_open() -> bool {
    MENU_OPEN.load(Ordering::Relaxed)
}

/// Whether a key the title polls (`code` as the bindings name it, held now)
/// must be hidden from it: the program's own always, every key while the menu
/// is open.
#[inline]
pub fn hides_polled_key(code: u8) -> bool {
    MENU_OPEN.load(Ordering::Relaxed) || shortcuts::action(code).is_some()
}

/// Gives the frame log's key ([`Action::RecordFrames`]) to `pressed`, which is
/// called on the message thread at each press. Until then no key is taken for
/// it. `false`: somebody has it already.
pub fn on_frame_log_key(pressed: fn()) -> bool {
    FRAME_LOG.set(pressed).is_ok()
}

/// Gives the menu's window mode to `change`, which is called with the hub
/// locked: it asks the window's own thread and does nothing else. `false`:
/// somebody has it already.
pub fn on_window_mode(change: fn()) -> bool {
    WINDOW_MODE.set(change).is_ok()
}

/// The title's window covers the whole screen now, or is a window again.
pub fn window_covers(all: bool) {
    FULL_SCREEN.store(all, Ordering::Relaxed);
    with(|hub| hub.menu.full_screen = all);
    pointer::touch();
}

/// Gives the menu the achievements of this PC: `read` is called on the worker
/// that draws the menu, and only while its Achievements page shows.
pub fn achievements_from(read: fn() -> Option<Standings>) {
    let _ = ACHIEVEMENTS.set(read);
}

/// One was unlocked: the page that shows them is drawn again.
pub fn achievement_unlocked() {
    if SHOWS_ACHIEVEMENTS.load(Ordering::Acquire) {
        pointer::touch();
    }
}

/// Tells the log what the user changed since it was last told.
fn tell_changes(hub: &mut Hub) {
    if hub.told != hub.settings {
        tracing::info!(changed = %file::changes(&hub.told, &hub.settings), "settings: changed by the user");
        hub.told = hub.settings.clone();
    }
}

fn save(hub: &mut Hub) {
    tell_changes(hub);
    let Some(path) = hub.path.as_ref() else { return };
    hub.status = match file::save(path, &hub.settings) {
        Ok(()) => None,
        Err(error) => Some(m::f10_status_not_saved(&error.to_string())),
    };
}

/// Whether a title request waits: the update's per-call check.
#[inline]
pub fn title_request_waiting() -> bool {
    REQUEST_WAITING.load(Ordering::Relaxed)
}

/// Whether the menu wants the title's live levels.
#[inline]
pub fn wants_title_levels() -> bool {
    WANTS_LEVELS.load(Ordering::Relaxed)
}

/// Takes the waiting title request (the update thread, when the title can
/// take it). The members the title applies at its next update go first, on
/// their own; the deferred ones stay waiting for a later update (asked
/// together, the title's diff would park the live ones with them).
pub fn take_title_request() -> Option<TitleRequest> {
    with(|hub| {
        let mut request = hub.request.take()?;
        hub.held = None;
        pointer::touch();
        let live = request.take_live();
        if live.is_empty() {
            REQUEST_WAITING.store(false, Ordering::Release);
            return Some(request);
        }
        if request.is_empty() {
            REQUEST_WAITING.store(false, Ordering::Release);
        } else {
            hub.request = Some(request);
        }
        Some(live)
    })
    .flatten()
}

/// What the title answered to a request: `Ok(true)` it took a change,
/// `Ok(false)` nothing differed, `Err(name)` the seam's refusal name.
pub fn title_request_answer(answer: Result<bool, &'static str>) {
    with(|hub| {
        hub.status = match answer {
            Ok(_) => None,
            Err(name) => Some(m::f10_status_graphics_refused(name)),
        };
        pointer::touch();
    });
}

/// Whether the hub still needs the title's own values (read once, before
/// the first request is taken; the update's check, only while a request
/// waits).
pub fn wants_title_own() -> bool {
    with(|hub| hub.own.is_none()).unwrap_or(false)
}

/// The title's own values (raw, by knob index), read by the update from the
/// collection before this run's first request; later calls are ignored.
pub fn note_title_own(levels: [u32; KNOB_COUNT]) {
    with(|hub| {
        if hub.own.is_none() {
            hub.own = Some(levels);
            pointer::touch();
        }
    });
}

/// A waiting request the update could not hand over now, and why (one of
/// the seam's fixed lines; shown in the menu until a request is taken).
pub fn title_request_held(why: &'static str) {
    with(|hub| {
        if hub.held != Some(why) {
            hub.held = Some(why);
            pointer::touch();
        }
    });
}

/// The title's live values (raw, by knob index), read by the update from
/// the collection.
pub fn publish_title_levels(levels: [u32; KNOB_COUNT]) {
    with(|hub| {
        if hub.live != Some(levels) {
            hub.live = Some(levels);
            pointer::touch();
        }
    });
}

/// The boot took this run's output and upscaler choice from `settings`: from here a
/// change in the menu waits for the title's render thread.
pub fn upscaler_runs(settings: &Settings) {
    with(|hub| {
        hub.upscaler = Some(Live::new(settings));
        hub.publish_upscaler();
    });
}

/// Whether another upscaler choice waits: the render thread's check, once a
/// frame.
#[inline]
pub fn upscaler_waiting() -> bool {
    UPSCALER_WAITING.load(Ordering::Relaxed)
}

/// Takes the waiting choice once it is settled ([`crate::upscaling::SETTLE`],
/// or the menu closed). The caller answers with [`upscaler_refused`] or, when
/// the title runs it, [`upscaler_taken`].
pub fn take_upscaler_choice() -> Option<Settings> {
    with(|hub| {
        let took = hub.upscaler.as_mut()?.take(&hub.settings, hub.menu.open, Instant::now());
        hub.publish_upscaler();
        took.then(|| hub.settings.clone())
    })
    .flatten()
}

/// The waiting choice cannot be handed over now, and why (the menu's line).
pub fn upscaler_held(why: &'static str) {
    with(|hub| {
        if let Some(live) = hub.upscaler.as_mut() {
            live.note = Some(why.to_owned());
        }
        pointer::touch();
    });
}

/// The title runs the choice taken.
pub fn upscaler_taken() {
    with(|hub| {
        if let Some(live) = hub.upscaler.as_mut() {
            live.taken();
        }
        pointer::touch();
    });
}

/// The choice taken cannot run here (`why` in words, `name` the refusal): the
/// running one stays, and the rows and the file go back to it.
pub fn upscaler_refused(why: &str, name: &str) {
    with(|hub| {
        let back = (hub.upscaler.as_mut()).is_some_and(|live| live.refused(&mut hub.settings, why, name, Instant::now()));
        hub.publish_upscaler();
        pointer::touch();
        if back {
            hub.queue_title_levels();
        }
        // An open menu writes the file when it closes.
        if back && !hub.menu.open {
            save(hub);
        }
    });
}

/// The menu's status line.
#[cfg(test)]
pub(crate) fn status_for_test() -> Option<String> {
    with(|hub| hub.status.clone()).flatten()
}

/// Forgets the hub, so a test can [`init`] it from a file of its own.
#[cfg(test)]
pub(crate) fn forget_for_test() {
    *HUB.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// A fresh hub for tests (not the file).
#[cfg(test)]
pub(crate) fn reset_for_test(settings: Settings) {
    let mut hub = HUB.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let fresh = Hub::new(settings, None, None);
    fresh.publish_flags();
    REQUEST_WAITING.store(false, Ordering::Release);
    *hub = Some(fresh);
}

/// Puts the open menu's focus on `field`.
#[cfg(test)]
pub(crate) fn show_for_test(field: Field) {
    with(|hub| hub.menu.show_field(field));
}
