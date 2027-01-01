//! The F10 menu's state: which tab and row has the focus, how far a long tab
//! is scrolled, and what a key does to the settings. What it looks like, and
//! where the mouse is in it, is [`crate::menu_view`].

use enginehook_text::t;

use crate::achievements::ALL as ACHIEVEMENTS;
use crate::first_start::NO_FSR4;
use crate::group::{Group, Page, State};
use crate::hdr::HdrKnob;
use crate::neural::NeuralKnob;
use crate::input::Key;
use crate::knobs::{KNOB_COUNT, KNOBS};
use crate::menu_view::{self, Hit};
use crate::model::{Field, Settings, Upscaler};
use crate::order;

/// The menu's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// The settings that change the picture, the speed or the memory most.
    Graphics,
    /// The other ones, and what has no known effect.
    Advanced,
    /// Frame cap, present mode, resolution, upscaler.
    Display,
    /// The performance overlay, its corner and size, and the menu's text size.
    Overlay,
    /// HDR output and the RenoDX controls.
    Hdr,
    /// The title's language and subtitles (they prevail over a save's profile),
    /// and the first person view.
    Game,
    /// The game's achievements and which are unlocked: nothing to set.
    Achievements,
}

impl Tab {
    pub const ALL: [Tab; 7] = [Tab::Graphics, Tab::Advanced, Tab::Display, Tab::Hdr, Tab::Overlay, Tab::Game, Tab::Achievements];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Graphics => t::F10_TAB_GRAPHICS.get(),
            Tab::Advanced => t::F10_TAB_ADVANCED.get(),
            Tab::Display => t::F10_TAB_DISPLAY.get(),
            Tab::Hdr => "HDR",
            Tab::Overlay => t::F10_TAB_OVERLAY.get(),
            Tab::Game => t::F10_TAB_GAME.get(),
            Tab::Achievements => t::F10_TAB_ACHIEVEMENTS.get(),
        }
    }

    /// The port's own rows at the top of a tab, in order (the pages of the
    /// graphics settings are in [`crate::order`]). A new setting is one
    /// [`Field`] here or there plus its model, file and layout arms.
    pub const fn own_rows(self) -> &'static [Field] {
        match self {
            Tab::Graphics => &[Field::Profile, Field::Preset, Field::LowVideoMemory],
            Tab::Advanced | Tab::Achievements => &[],
            Tab::Display => &[
                Field::FpsCap,
                Field::Present,
                Field::Internal,
                Field::Upscaler,
                Field::RenderScale,
                Field::Fsr4Model,
                Field::DlssModel,
                Field::RayReconstruction,
                Field::MaxRayTracing,
                Field::FrameGeneration,
                Field::FrameMaker,
                Field::SharpHud,
                Field::NeuralRendering,
                Field::Neural(NeuralKnob::Intensity),
                Field::Neural(NeuralKnob::Structure),
                Field::Neural(NeuralKnob::Tone),
                Field::Neural(NeuralKnob::Colour),
                Field::Neural(NeuralKnob::Scale),
                Field::Neural(NeuralKnob::Style),
                Field::Neural(NeuralKnob::Skin),
                Field::Neural(NeuralKnob::Mask),
                Field::FineHair,
                Field::Reflex,
                Field::AntiLag,
            ],
            Tab::Hdr => &[
                Field::HdrOutput,
                Field::Hdr(HdrKnob::ToneMapper),
                Field::Hdr(HdrKnob::PeakNits),
                Field::Hdr(HdrKnob::GameNits),
                Field::Hdr(HdrKnob::UiNits),
                Field::Hdr(HdrKnob::Gamut),
                Field::Hdr(HdrKnob::Exposure),
                Field::Hdr(HdrKnob::Highlights),
                Field::Hdr(HdrKnob::Shadows),
                Field::Hdr(HdrKnob::Contrast),
                Field::Hdr(HdrKnob::Saturation),
                Field::Hdr(HdrKnob::Blowout),
                Field::Hdr(HdrKnob::Flare),
                Field::Hdr(HdrKnob::RollOff),
            ],
            Tab::Overlay => &[Field::PerfOverlay, Field::OverlayCorner, Field::CounterSize, Field::OverlayScale, Field::InterfaceLanguage],
            Tab::Game => &[Field::Language, Field::Subtitles, Field::FirstPerson, Field::FirstPersonFov, Field::ThirdPersonFov, Field::SpeedLimiter, Field::Rumble, Field::TriggerRumble],
        }
    }

    /// The rows of the tab; `open`: with the Advanced page's second section.
    pub fn rows(self, open: bool) -> Vec<Row> {
        let mut rows = Vec::with_capacity(KNOBS.len() + Group::ALL.len());
        if self.has_groups() {
            rows.push(Row::Warning);
        }
        rows.extend(self.own_rows().iter().map(|&field| Row::Set(field)));
        match self {
            Tab::Graphics => {
                rows.push(Row::Button(Action::GiveBack));
                rows.extend(order::rows(Page::Graphics));
            }
            Tab::Advanced => {
                rows.push(Row::Button(Action::ResetAdvanced));
                rows.extend(order::rows(Page::Advanced));
                rows.push(Row::Button(Action::Unsupported));
                if open {
                    rows.extend(order::rows(Page::Unsupported));
                }
            }
            Tab::Achievements => {
                rows.push(Row::Button(Action::HiddenAchievements));
                rows.extend((0..ACHIEVEMENTS.len()).map(Row::Achievement));
            }
            Tab::Display => rows.push(Row::Button(Action::WindowMode)),
            Tab::Hdr | Tab::Overlay | Tab::Game => {}
        }
        rows
    }

    /// Whether the groups are listed beside the rows.
    pub const fn has_groups(self) -> bool {
        matches!(self, Tab::Graphics | Tab::Advanced)
    }

    /// The tab a field is on.
    pub fn of(field: Field) -> Tab {
        match field {
            Field::Title(index) => match KNOBS.get(index).map(Page::of) {
                None | Some(Page::Graphics) => Tab::Graphics,
                Some(Page::Advanced | Page::Unsupported) => Tab::Advanced,
            },
            Field::Effect(_) => Tab::Advanced,
            _ => Tab::ALL.into_iter().find(|tab| tab.own_rows().contains(&field)).unwrap_or(Tab::Graphics),
        }
    }
}

/// What a button row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Every title setting back to the title; asks once more.
    GiveBack,
    /// Every setting of the Advanced page back to its default; asks once more.
    ResetAdvanced,
    /// Opens or closes the Advanced page's second section ([`Page::Unsupported`]).
    Unsupported,
    /// Shows the hidden achievements, which asks once more, or covers them.
    HiddenAchievements,
    /// The title's window over the whole screen, or a window again.
    WindowMode,
}

/// One line of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// The line at the top of a page of the title's settings: what was tested
    /// (Graphics), what they can do (Advanced).
    Warning,
    Heading(Group),
    Set(Field),
    Button(Action),
    /// One of [`crate::achievements::ALL`], by its place there.
    Achievement(usize),
}

impl Row {
    /// Whether the focus stops here.
    pub const fn stops(self) -> bool {
        matches!(self, Row::Set(_) | Row::Button(_) | Row::Achievement(_))
    }
}

/// What a key did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing changed in the settings.
    None,
    /// A field changed.
    Changed(Field),
    /// The hidden achievements are shown now, or covered again.
    Uncovered,
    /// The window is to cover the screen, or to be a window again.
    WindowMode,
    /// The menu opened.
    Opened,
    /// The menu closed; `dirty` when a setting changed while it was open.
    Closed { dirty: bool },
}

/// What this PC cannot do. The rows are drawn by it and changed by it: one
/// answer for both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Why this PC's graphics card cannot do a member of the title.
    pub unavailable: [Option<&'static str>; KNOB_COUNT],
    /// It has no FSR 4: the upscaler's row says so, and the rows of FSR 4.
    pub no_fsr4: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { unavailable: [None; KNOB_COUNT], no_fsr4: false }
    }
}

impl Limits {
    /// Why the row of `field` cannot be used here, although the title has it.
    pub fn refused(&self, settings: &Settings, field: Field) -> Option<&'static str> {
        match field {
            Field::Title(index) => self.unavailable.get(index).copied().flatten().or_else(|| {
                let why = settings.idle(index)?;
                Some(if self.no_fsr4 && why == t::F10_ONLY_WITH_FSR4 { NO_FSR4 } else { why }.get())
            }),
            Field::Fsr4Model if self.no_fsr4 && settings.upscaler != Upscaler::Temporal => Some(NO_FSR4.get()),
            _ if let Some(why) = crate::menu_view::refused_now(settings, field) => Some(why),
            Field::AntiLag => crate::model::no_anti_lag(),
            Field::FirstPersonFov if !settings.first_person => Some(t::F10_ONLY_WITH_FIRST_PERSON.get()),
            _ => None,
        }
    }

    /// Why `upscaler` is not offered on this card; `None`: it is.
    pub fn no_upscaler(&self, upscaler: Upscaler) -> Option<&'static str> {
        match upscaler {
            Upscaler::Temporal if self.no_fsr4 => Some(NO_FSR4.get()),
            Upscaler::Dlss => crate::nvidia::missing().dlss.filter(|why| *why == crate::nvidia::OTHER_CARD),
            _ => None,
        }
    }

    /// Whether the row of `field` takes another value.
    pub fn takes(&self, settings: &Settings, field: Field) -> bool {
        let state = if let Field::Title(index) = field { KNOBS.get(index).map(|k| k.state) } else { None };
        state.is_none_or(State::adjustable) && self.refused(settings, field).is_none()
    }
}

/// The menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub open: bool,
    pub limits: Limits,
    pub tab: Tab,
    /// The tab's rows.
    pub rows: Vec<Row>,
    /// The focused one.
    pub row: usize,
    /// How far the rows are scrolled, in the view's units.
    pub scroll: i32,
    /// What the mouse is over; of the rows only one that can be pressed.
    pub hover: Option<Hit>,
    /// The focused action is held down, by the mouse or the gamepad.
    pub down: bool,
    /// A button that asks once more was pressed once.
    pub sure: bool,
    /// The Advanced page's second section is open.
    pub unsupported: bool,
    /// The title's window covers the whole screen.
    pub full_screen: bool,
    /// A gamepad was used last: the keys' line names its buttons.
    pub by_pad: bool,
    /// A setting changed since the menu opened.
    pub dirty: bool,
}

impl Default for Menu {
    fn default() -> Self {
        let mut menu = Menu {
            open: false,
            limits: Limits::default(),
            tab: Tab::Graphics,
            rows: Vec::new(),
            row: 0,
            scroll: 0,
            hover: None,
            down: false,
            sure: false,
            unsupported: false,
            full_screen: false,
            by_pad: false,
            dirty: false,
        };
        menu.show(Tab::Graphics);
        menu
    }
}

impl Menu {
    /// The focused row.
    pub fn focused(&self) -> Option<Row> {
        self.rows.get(self.row).copied()
    }

    /// The field of the focused row.
    pub fn field(&self) -> Option<Field> {
        match self.focused() {
            Some(Row::Set(field)) => Some(field),
            _ => None,
        }
    }

    /// Whether Enter or a click presses the focused row: a button, or the way
    /// to the setting that decides.
    pub fn on_action(&self) -> bool {
        match self.focused() {
            Some(Row::Button(_)) => true,
            Some(Row::Set(Field::Title(index))) => KNOBS.get(index).is_some_and(|k| matches!(k.state, State::Elsewhere(..))),
            _ => false,
        }
    }

    /// What `key` does with the menu open or closed. The overlay's key is not the menu's
    /// (the hub cycles the overlay).
    pub fn key(&mut self, key: Key, settings: &mut Settings) -> Effect {
        if key == Key::Menu {
            return self.toggle();
        }
        if !self.open {
            return Effect::None;
        }
        (self.hover, self.down) = (None, false);
        let sure = std::mem::take(&mut self.sure);
        match key {
            Key::Escape => return self.toggle(),
            Key::Up => self.walk(false, |_| true),
            Key::Down => self.walk(true, |_| true),
            Key::First => {
                self.row = self.rows.len() - 1;
                self.walk(true, |_| true);
            }
            Key::Last => {
                self.row = 0;
                self.walk(false, |_| true);
            }
            Key::NextGroup | Key::PreviousGroup => self.walk_group(key == Key::NextGroup),
            Key::NextTab | Key::PreviousTab => {
                self.show(crate::model::step(&Tab::ALL, self.tab, key == Key::NextTab));
            }
            Key::Left | Key::Right | Key::Enter | Key::Reset => return self.act(key, sure, settings),
            Key::Overlay | Key::Menu => {}
        }
        Effect::None
    }

    /// Goes to `tab`, its first row.
    pub fn show(&mut self, tab: Tab) {
        self.tab = tab;
        self.rows = tab.rows(self.unsupported);
        self.sure = false;
        self.row = self.rows.iter().position(|row| row.stops()).unwrap_or(0);
        self.scroll = 0;
    }

    /// Goes to `field`, wherever it is.
    pub fn show_field(&mut self, field: Field) {
        self.unsupported |= matches!(field, Field::Title(index) if KNOBS.get(index).map(Page::of) == Some(Page::Unsupported));
        self.show(Tab::of(field));
        self.row = self.rows.iter().position(|row| *row == Row::Set(field)).unwrap_or(self.row);
        self.follow();
    }

    /// Goes to the place `at` of [`Menu::jumps`]: its first row, with the
    /// heading at the top of the list.
    pub fn jump(&mut self, at: usize) {
        self.row = at;
        if !self.rows.get(at).is_some_and(|row| row.stops()) {
            self.walk(true, |_| true);
        }
        self.scroll_to(menu_view::top_of(&self.rows, at));
    }

    /// The places listed beside the rows, by row: every heading, and the
    /// title's unsupported settings as one.
    pub fn jumps(&self) -> impl Iterator<Item = (usize, &'static str)> {
        let mut last = false;
        self.rows.iter().enumerate().filter_map(move |(at, row)| match row {
            Row::Heading(group) if !last => Some((at, group.label())),
            Row::Button(Action::Unsupported) => {
                last = true;
                Some((at, t::F10_UNSUPPORTED_SHORT.get()))
            }
            _ => None,
        })
    }

    /// The next row the focus stops at, round the ends, that `kind` takes.
    fn walk(&mut self, down: bool, kind: impl Fn(&Self) -> bool) {
        let count = self.rows.len();
        for _ in 0..count {
            self.row = if down { (self.row + 1) % count } else { (self.row + count - 1) % count };
            if self.rows[self.row].stops() && kind(self) {
                break;
            }
        }
        self.follow();
    }

    /// The first row of the next group or of the one before; the rows above
    /// the first heading count as one.
    fn walk_group(&mut self, down: bool) {
        self.walk(down, |menu| menu.row == 0 || !menu.rows[menu.row - 1].stops());
    }

    /// Left, Right, Enter or Del on the focused row.
    fn act(&mut self, key: Key, sure: bool, settings: &mut Settings) -> Effect {
        let before = settings.clone();
        let field = match self.focused() {
            Some(Row::Set(field)) => {
                let state = if let Field::Title(index) = field { KNOBS.get(index).map(|k| k.state) } else { None };
                if let Some(State::Elsewhere(to, _)) = state {
                    if key == Key::Enter {
                        self.show_field(to);
                    }
                    return Effect::None;
                }
                // What a row that is not available holds stays as it is.
                if !self.limits.takes(settings, field) {
                    return Effect::None;
                }
                match key {
                    Key::Reset => settings.reset(field),
                    _ => settings.step(field, key != Key::Left),
                }
                field
            }
            Some(Row::Button(action)) if key == Key::Enter => match action {
                Action::WindowMode => return Effect::WindowMode,
                Action::Unsupported => {
                    self.unsupported = !self.unsupported;
                    self.rows = self.tab.rows(self.unsupported);
                    self.scroll = self.scroll.min(menu_view::most_scroll(&self.rows));
                    return Effect::None;
                }
                // Covering them again asks nothing.
                Action::HiddenAchievements if settings.show_hidden_achievements => {
                    settings.show_hidden_achievements = false;
                    self.dirty = true;
                    return Effect::Uncovered;
                }
                Action::GiveBack | Action::ResetAdvanced | Action::HiddenAchievements if !sure => {
                    self.sure = true;
                    return Effect::None;
                }
                Action::HiddenAchievements => {
                    settings.show_hidden_achievements = true;
                    self.dirty = true;
                    return Effect::Uncovered;
                }
                Action::GiveBack => {
                    settings.reset_graphics();
                    Field::Profile
                }
                Action::ResetAdvanced => {
                    settings.reset_advanced();
                    Field::Profile
                }
            },
            _ => return Effect::None,
        };
        self.changed(&before, settings, field)
    }

    /// The effect of a change of `field` made from `before`.
    fn changed(&mut self, before: &Settings, settings: &Settings, field: Field) -> Effect {
        if settings == before {
            return Effect::None;
        }
        self.dirty = true;
        Effect::Changed(field)
    }

    /// The left mouse button went down on `hit`.
    pub fn press(&mut self, hit: Hit, settings: &mut Settings) -> Effect {
        self.sure &= hit == Hit::Row(self.row);
        match hit {
            Hit::Close => return self.toggle(),
            Hit::Tab(tab) => self.show(tab),
            Hit::Jump(row) => self.jump(row),
            Hit::Less(row) | Hit::More(row) => {
                self.row = row;
                return self.act(if hit == Hit::Less(row) { Key::Left } else { Key::Right }, false, settings);
            }
            Hit::Reset(row) => {
                self.row = row;
                return self.act(Key::Reset, false, settings);
            }
            Hit::Choice(row, at) => {
                self.row = row;
                let Some(field) = self.field().filter(|field| self.limits.takes(settings, *field)) else { return Effect::None };
                let Some(next) = settings.choices(field).into_iter().nth(at) else { return Effect::None };
                let before = std::mem::replace(settings, next);
                return self.changed(&before, settings, field);
            }
            Hit::Row(row) => {
                self.row = row;
                // A value's row is only chosen: its arrows change it.
                if self.on_action() {
                    let sure = std::mem::take(&mut self.sure);
                    return self.act(Key::Enter, sure, settings);
                }
            }
            Hit::ScrollBar | Hit::Ground => {}
        }
        Effect::None
    }

    fn toggle(&mut self) -> Effect {
        self.open = !self.open;
        (self.hover, self.down, self.sure) = (None, false, false);
        if self.open {
            self.dirty = false;
            Effect::Opened
        } else {
            Effect::Closed { dirty: std::mem::take(&mut self.dirty) }
        }
    }

    /// Scrolls to `to`, as far as the rows go.
    pub fn scroll_to(&mut self, to: i32) {
        self.scroll = to.clamp(0, menu_view::most_scroll(&self.rows));
    }

    /// Puts the focus on `row` and scrolls to it.
    pub fn show_row(&mut self, row: usize) {
        self.row = row;
        self.follow();
    }

    /// Keeps the focused row in view, with its heading.
    fn follow(&mut self) {
        let mut first = self.row;
        while first > 0 && !self.rows[first - 1].stops() {
            first -= 1;
        }
        let (top, bottom) = (menu_view::top_of(&self.rows, first), menu_view::top_of(&self.rows, self.row + 1));
        if top < self.scroll {
            self.scroll_to(top);
        } else if bottom > self.scroll + menu_view::LIST_H {
            self.scroll_to(bottom - menu_view::LIST_H);
        }
    }
}
