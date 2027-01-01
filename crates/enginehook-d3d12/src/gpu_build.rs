//! What the code has to know of the card it runs on, one column of facts per
//! kind of card ([`Card`]): the makers are named here and nowhere else.
//! Which column holds is found
//! once, at the start of the process, from the adapter the game's device will be
//! made on (`device/recognise.rs`), before anything asks a fact ([`card`]).
//!
//! The vendor extension (AGS) and the facts of the GPU are two things: AMD's
//! cards have one column with it and one without. NVIDIA's is written from what
//! other projects saw on those cards; tried on one, it shows pictures with
//! faults. Intel's is written from what Intel and Microsoft publish and what
//! cards of the Arc B series report; nothing of it has run on a card.

use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering::Relaxed};

use enginehook_contract::accel::{ACCEL_FLAG_ALLOW_COMPACTION, ACCEL_FLAG_PERFORM_UPDATE};
use enginehook_contract::refusal::{Refusal, stop};
use enginehook_decompiler::engine::Driver;

/// AMD's PCI vendor id: the translator's AMD forms are for it alone.
pub const AMD_VENDOR: u32 = 0x1002;

/// The facts of one kind of card. What is not asked of the device itself is
/// asked here, by the name of the fact.
#[derive(Debug)]
pub struct Card {
    /// The kind's name, its flavour, in the start line (`flavour=`) and the
    /// stop report. The stores on the
    /// players' disks are named with it: it never changes.
    pub name: &'static str,
    /// The kind as the panel's corner names it, after the version.
    pub(crate) corner: &'static str,
    /// The PCI vendor id of its adapters. The translator's AMD forms and wave
    /// widths, and the fused `f32` multiply-add of vertex and mesh stages, are
    /// proven on AMD's compiler only.
    pub vendor: u32,
    /// Hardware devices are made through AMD GPU Services and the translator
    /// uses its driver-extension intrinsics.
    pub ags: bool,
    /// The translator's name for the driver; `None`: the device tells (AMD's
    /// own or RADV).
    pub(crate) driver: Option<Driver>,
    /// The fewest and the most lanes a wave has, as the translator is told;
    /// `None` where it has the console's 64 and the driver chooses per program
    /// (AMD). Every NVIDIA card runs 32. Intel's compiler gives a program 8, 16
    /// or 32 (`WaveLaneCountMax` 32 on every Arc), and 32 to a compute program
    /// that names it; an Arc A reports 8 as the fewest, an Arc B and the Xe2 and
    /// Xe3 chips 16: the translator is told the smaller, so what it makes holds
    /// for both. The device open checks it ([`Card::lane_refusal`]).
    pub(crate) lanes: Option<(u8, u8)>,
    /// The stop of a device with other lanes than [`Card::lanes`].
    lane_stop: &'static str,
    /// The most views the shaders reach in the shader-visible heap. The
    /// title's own layout asks for 1,245,184 and uses every slot range of it in
    /// turn. AMD makes the heap as
    /// asked. NVIDIA takes 1,000,000 (`MaxViewDescriptorHeapSize` of an RTX 5070
    /// Ti, and D3D12's own promise for tier 3), and every Intel card reports the
    /// same: the heap is made that long, its last slot is the null view the
    /// shaders read for any index past it, the title's node arena gets the
    /// blocks that fit before it, and a title view there or past it is the stop
    /// `view-heap-limit` (`descriptor/identity.rs`).
    pub view_slots: u32,
    /// The formats the card refuses as a render target or for unordered access,
    /// each with the wider one the title's targets are made in instead: the same
    /// channels in the same order (`target_format.rs`). A view then takes its
    /// texture's, a refused create names the use the card lacks, and the start
    /// line says what the card refuses. Every 4-bit level of `R8G8B8A8_UNORM` is
    /// exact and every 5-bit one within 1/510; a 16-bit float holds every
    /// `R9G9B9E5` value, the one format Intel's cards have no target of.
    pub stand_ins: &'static [(u32, u32)],
    /// An sRGB texture with unordered access is made typeless. No card writes
    /// sRGB through unordered access; every project that runs the title on
    /// NVIDIA makes such a texture typeless (`target_format::written`).
    pub srgb_written_typeless: bool,
    /// Every graphics stage reads the quad-mask constant, so that the list
    /// writes it at each root signature bind: added to the row of a root
    /// constant it hides it from a driver that otherwise returns an older draw's
    /// value (NVIDIA; `pipeline/variant/mask_param.rs`, `console/list/quad_mask.rs`).
    pub(crate) mask_in_every_stage: bool,
    /// The host root signatures promise nothing of the data behind a root view,
    /// whatever the title promised (NVIDIA; `pipeline/make/derived_root.rs`).
    /// With [`Card::mask_in_every_stage`] it is the form of root signature no
    /// other kind reads back from a recorded list
    /// (`pipeline/prepare/precreate/flavour.rs`).
    pub(crate) root_data_volatile: bool,
    /// The stack a thread needs before it asks the driver to compile a
    /// pipeline, in bytes; 0 where any thread's will do. NVIDIA's compiler runs
    /// through 2 MB on some of the title's programs
    /// (`pipeline/prepare/compile_stack.rs`).
    pub(crate) compile_stack: usize,
    /// The first bind of a host pipeline is one thread's alone: two threads
    /// that bind the same new one were seen to fault in NVIDIA's driver
    /// (`pipeline/make/first_bind.rs`).
    pub(crate) first_bind_alone: bool,
    /// The build flags an update of an acceleration structure goes without.
    /// NVIDIA's driver can hang (Xid 109) on `ALLOW_COMPACTION` there: Vodka's
    /// rule (`resolved_build_flags`), which keeps the source's own right to a
    /// compact copy. The DXR text wants the flag repeated, and every other kind
    /// passes the title's flags on.
    dropped_in_updates: u32,
    /// Some of the maker's cards have no atomics of 64 bits on typed views
    /// (`AtomicInt64OnTypedResourceSupported`): the Arc A series and the chips
    /// before Xe2. The translated programs that use such an atomic say so in
    /// their container, and D3D12 refuses their pipelines there: the device open
    /// names it instead ([`Card::atomics_refusal`]).
    pub(crate) asks_long_atomics: bool,
    /// The start line has the tiers and heap sizes the card answers too, for a
    /// kind this code was not made on (`device_start.rs`).
    pub(crate) told: bool,
    /// The start times a small known piece of work (`card_probe.rs`).
    pub(crate) probed: bool,
}

/// AMD's cards through AMD GPU Services.
pub static AMD_AGS: Card = Card {
    name: "amd-ags",
    corner: "AMD",
    vendor: AMD_VENDOR,
    ags: true,
    driver: None,
    lanes: None,
    lane_stop: "",
    view_slots: u32::MAX,
    stand_ins: &[],
    srgb_written_typeless: false,
    mask_in_every_stage: false,
    root_data_volatile: false,
    compile_stack: 0,
    first_bind_alone: false,
    dropped_in_updates: 0,
    asks_long_atomics: false,
    told: false,
    probed: false,
};

/// AMD's cards with plain D3D12: under Wine, where Mesa's driver has no AGS, and
/// a Windows driver whose own library says it has none.
pub static AMD_PLAIN: Card = Card { name: "standard", corner: "Standard", ags: false, ..AMD_AGS };

/// NVIDIA's cards (experimental).
pub static NVIDIA: Card = Card {
    name: "nvidia (experimental, not tested)",
    corner: "NVIDIA",
    vendor: 0x10de,
    ags: false,
    driver: Some(Driver::Nvidia),
    lanes: Some((32, 32)),
    lane_stop: "nvidia-lane-count",
    view_slots: 1_000_000,
    stand_ins: &[(86, 28), (115, 28), (67, 10)],
    srgb_written_typeless: true,
    mask_in_every_stage: true,
    root_data_volatile: true,
    compile_stack: 64 << 20,
    first_bind_alone: true,
    dropped_in_updates: ACCEL_FLAG_ALLOW_COMPACTION,
    asks_long_atomics: false,
    told: true,
    probed: true,
};

/// Intel's cards of the Arc B series and newer (experimental).
pub static INTEL: Card = Card {
    name: "intel (experimental, not tested)",
    corner: "Intel",
    vendor: 0x8086,
    ags: false,
    driver: Some(Driver::Intel),
    lanes: Some((8, 32)),
    lane_stop: "intel-lane-count",
    view_slots: 1_000_000,
    stand_ins: &[(67, 10)],
    srgb_written_typeless: false,
    mask_in_every_stage: false,
    root_data_volatile: false,
    compile_stack: 0,
    first_bind_alone: false,
    dropped_in_updates: 0,
    asks_long_atomics: true,
    told: true,
    probed: false,
};

/// The column of this process; null until [`settle`].
static SETTLED: AtomicPtr<Card> = AtomicPtr::new(std::ptr::null_mut());

/// A fact was asked before the card was recognised: the asker comes too early.
const NOT_SETTLED: Refusal = Refusal::new("card-not-settled");

/// The facts of the card this process runs on: one load and one test. What a
/// frame does many times takes them into its object instead.
///
/// Stops as `card-not-settled` before the card is recognised: there is no column
/// to assume. A test runs on the column it names ([`with_card`]) or on AMD's
/// with AGS, never on that of its PC.
#[inline]
pub fn card() -> &'static Card {
    #[cfg(any(test, feature = "test-vendor-ags"))]
    if let Some(card) = TEST_CARD.get() {
        return card;
    }
    // SAFETY: null or one of the statics above, which nothing writes: no order
    // with another memory access is needed.
    match unsafe { SETTLED.load(Relaxed).as_ref() } {
        Some(card) => card,
        None => unsettled(),
    }
}

/// The name of this fork's release, and what `--version` says: that and what it
/// stands on, whose number the crates keep.
pub const RELEASE: &str = "Enhanced 3.3";
pub const BUILD: &str = concat!("Enhanced 3.3, DLSS 5 and lighting test of 1 January (on EngineHook ", env!("CARGO_PKG_VERSION"), ")");

/// The name the translated shaders of this kind of card are kept under. On
/// NVIDIA's it is the one our builds of 3.2 had there: their shaders are to the
/// byte what this one makes (`build.rs`, `SAME_OUTPUT`), so nobody waits for them
/// again. Its words mean nothing any more, and stay.
pub fn stores() -> &'static str {
    if is_nvidia() {
        return "nvidia, Engine Hook Enhanced update 3.2, with DLSS 5 sliders, Xbox pads on XInput, HDR grade on every frame, HUD apart in generated frames";
    }
    card().name
}

/// Whether this process runs on an NVIDIA card: what is made for those alone
/// (DLSS, frame generation, Reflex, the driver's room for programs) asks here.
/// `false` until the card is recognised.
#[inline]
pub fn is_nvidia() -> bool {
    #[cfg(any(test, feature = "test-vendor-ags"))]
    if let Some(card) = TEST_CARD.get() {
        return std::ptr::eq(card, &NVIDIA);
    }
    // SAFETY: null or one of the statics above, which nothing writes.
    unsafe { SETTLED.load(Relaxed).as_ref() }.is_some_and(|card| std::ptr::eq(card, &NVIDIA))
}

#[cold]
#[inline(never)]
fn unsettled() -> &'static Card {
    if cfg!(any(test, feature = "test-vendor-ags")) { &AMD_AGS } else { stop("device", NOT_SETTLED) }
}

/// Settles this process on `card`, once; answers whether it is on it. The
/// product's one caller is `device/recognise.rs`; a tool that opens no device
/// names the column of the files it reads.
pub fn settle(card: &'static Card) -> bool {
    let new = std::ptr::from_ref(card).cast_mut();
    match SETTLED.compare_exchange(std::ptr::null_mut(), new, Relaxed, Relaxed) {
        Ok(_) => true,
        Err(held) => std::ptr::eq(held, new),
    }
}

/// The column of that [`Card::name`].
pub fn named(name: &str) -> Option<&'static Card> {
    [&AMD_AGS, &AMD_PLAIN, &NVIDIA, &INTEL].into_iter().find(|card| card.name == name)
}

#[cfg(any(test, feature = "test-vendor-ags"))]
thread_local! {
    static TEST_CARD: std::cell::Cell<Option<&'static Card>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with the facts of `card`, on this thread alone: a test is about a
/// column, never about the card of its PC.
#[cfg(any(test, feature = "test-vendor-ags"))]
pub fn with_card<R>(card: &'static Card, f: impl FnOnce() -> R) -> R {
    struct Back(Option<&'static Card>);
    impl Drop for Back {
        fn drop(&mut self) {
            TEST_CARD.set(self.0);
        }
    }
    let _back = Back(TEST_CARD.replace(Some(card)));
    f()
}

/// [`with_card`] for each kind of card in turn.
#[cfg(any(test, feature = "test-vendor-ags"))]
pub fn with_each_card(f: impl Fn(&'static Card)) {
    for card in [&AMD_AGS, &AMD_PLAIN, &NVIDIA, &INTEL] {
        with_card(card, || f(card));
    }
}

impl Card {
    /// The refusal name of a device whose waves (`least` to `most` lanes) are
    /// not the ones the translated shaders are made for.
    pub(crate) fn lane_refusal(&self, least: u32, most: u32) -> Option<&'static str> {
        let (fewest, all) = self.lanes?;
        let fits = most == u32::from(all) && (u32::from(fewest)..=most).contains(&least);
        (!fits).then_some(self.lane_stop)
    }

    /// The refusal name of a device that has the atomics of 64 bits on typed
    /// views or not, as `has` says.
    pub(crate) fn atomics_refusal(&self, has: bool) -> Option<&'static str> {
        (self.asks_long_atomics && !has).then_some("intel-card-without-64-bit-atomics-on-typed-views")
    }

    /// The acceleration-structure build flags the driver is given for the
    /// title's `flags`.
    pub(crate) fn build_flags(&self, flags: u32) -> u32 {
        if flags & ACCEL_FLAG_PERFORM_UPDATE != 0 { flags & !self.dropped_in_updates } else { flags }
    }
}

/// The most views the open device says it takes; `u32::MAX` until one did.
static DEVICE_VIEWS: AtomicU32 = AtomicU32::new(u32::MAX);

/// Takes the open device's `MaxViewDescriptorHeapSize`.
pub(crate) fn set_device_views(most: u32) {
    DEVICE_VIEWS.store(most, Relaxed);
}

/// The most views the title's layout may have: [`Card::view_slots`] or what the
/// open device takes, the smaller. vkd3d-proton takes 1,000,000 where it does
/// not use its descriptor heap path (its descriptor or instruction checks) or
/// the card has no upload heap. The layout then ends before that, so the
/// shaders need no limit of their own. Read when the title's sites are planned, after the device opened.
pub fn view_slots() -> u32 {
    card().view_slots.min(DEVICE_VIEWS.load(Relaxed))
}

/// The sizes a sampler's descriptor may have, the answer of
/// `GetDescriptorHandleIncrementSize(SAMPLER)`: 16 bytes on AMD, 32 on NVIDIA
/// (an RTX 5070 Ti reported it) and on vkd3d-proton with its descriptor or
/// instruction checks on, which leave its descriptor heap path. The host's
/// answer decides, not the kind of card; another one is the stop
/// `sampler-increment` (`console/device/heap.rs`). The title's programs do not
/// see it: they name a sampler by its index times the console's 16 bytes, on
/// every host (`descriptor/heaps.rs`, `sampler_word`).
pub const SAMPLER_SIZES: [u32; 2] = [16, 32];

#[cfg(test)]
mod tests;
