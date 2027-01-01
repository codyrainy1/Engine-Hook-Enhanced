//! NVIDIA's neural rendering (DLSS 5) on the finished picture, before the
//! interface comes over it.
//!
//! The model wants the picture as it is shown, and the frame's depth and
//! motion ([`crate::streamline::inputs`]). Its answer goes into a texture of ours, which is
//! shown in the picture's place; the title's own stays as it is. Where the
//! model works at a part of the size, or the picture is one for HDR, it sees
//! one of eight bits, and its change is laid on the picture
//! (`shaders/dlss_neural.hlsl`).
//!
//! From Darner's `render/neural.rs` (GPL-3.0-or-later). NVIDIA's own
//! `nvngx_dlssnr.dll` is used through the driver's library alone, which has the
//! last word on it. A file of that name that is an engine of its own is loaded
//! by this program itself ([`own`]) and works on a queue beside ([`side`]).
//! Nothing of this is loaded or asked before it is switched on.

pub(crate) mod files;
pub(crate) mod ngx;
pub mod options;
mod own;
mod passes;
mod side;

use std::any::Any;
use std::ffi::CStr;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_F3};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::fence::FenceTimeline;
use crate::idle::Left;
use crate::streamline::inputs::Inputs;
use ngx::{Kind, Map};
use options::Options;
use passes::{Is, Seen, texture, turn};
use side::Side;

static PROGRAM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/dlss_neural.dxil"));
/// What the model reads and writes when it does not get the picture itself.
const PROXY: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
/// HDR10: the most a pixel's light is raised by the model's change.
const MOST: f32 = 2.0;
/// So long without a frame it can work on, and its memory is let go.
const IDLE: Duration = Duration::from_secs(60);
/// After such a gap the model's own past is of no use.
const GAP: Duration = Duration::from_millis(250);

// ---- Switched on and off ----

/// Where the player's choice is, which this crate does not know.
#[derive(Clone, Copy, Debug)]
pub struct Choice {
    pub on: fn() -> bool,
    /// The other way round; whether it is on now.
    pub switch: fn() -> bool,
    /// How strongly it works, asked for with each picture.
    pub look: fn() -> options::Look,
}

static CHOICE: OnceLock<Choice> = OnceLock::new();

/// Says where the choice is, once, at the boot.
pub fn set_choice(choice: Choice) {
    let _ = CHOICE.set(choice);
}

/// Whether the player wants it now (a load or two).
#[inline]
pub(crate) fn wanted() -> bool {
    CHOICE.get().is_some_and(|choice| (choice.on)())
}

/// How it stands, for the F9 display: the player asked for it and sees nothing
/// of what the log says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Stands {
    /// Not asked for.
    Off,
    /// Asked for; the game gives no picture it can work on (a menu, a load).
    Waits,
    Works,
    /// The log says why.
    Refused,
}

static STANDS: AtomicU8 = AtomicU8::new(Stands::Off as u8);

fn stands_now(now: Stands) {
    STANDS.store(now as u8, Relaxed);
}

/// How it stands since the last picture.
pub fn stands() -> Stands {
    match STANDS.load(Relaxed) {
        1 => Stands::Waits,
        2 => Stands::Works,
        3 => Stands::Refused,
        _ => Stands::Off,
    }
}

/// Why it cannot run in this start, for the row of the menu; the file alone is
/// looked for, nothing is loaded.
pub fn missing() -> Option<&'static str> {
    static WHY: OnceLock<Option<&'static str>> = OnceLock::new();
    *WHY.get_or_init(|| match files::state() {
        // An unsigned one is tried; the driver has the last word, and the log.
        files::State::Sound | files::State::Unsigned => None,
        files::State::None => Some("Needs nvngx_dlssnr.dll in the folder streamline"),
    })
}

/// At the start, once Streamline has the device: what takes a moment is then
/// done before the game shows anything. Nothing where it is off.
pub fn begin(device: &ID3D12Device) {
    if wanted() {
        ngx::prepare(device);
    }
}

/// Once a frame, on the thread that shows it: Ctrl+F3, and what is let go of.
pub(crate) fn frame() {
    static DOWN: AtomicBool = AtomicBool::new(false);
    // SAFETY: a plain question.
    let is_down = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
    let down = is_down(VK_F3.0) && is_down(VK_CONTROL.0);
    if down && !DOWN.swap(down, Relaxed) && in_front() {
        if let Some(choice) = CHOICE.get() {
            tracing::info!(on = (choice.switch)(), "neural rendering: Ctrl+F3");
        }
    }
    DOWN.store(down, Relaxed);
    sweep();
}

/// The game's window is in front.
fn in_front() -> bool {
    let mut process = 0;
    // SAFETY: plain questions; the place for the answer lives for the call.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    process == std::process::id()
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How a failed call of Direct3D reads in the log.
fn failed(what: &'static str) -> impl FnOnce(windows::core::Error) -> String {
    move |why| format!("{what}: {:#010x}", why.code().0)
}

/// Says each reason once.
fn once(feature: &str, why: &str) {
    static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let line = format!("neural rendering: {feature}: {why}");
    let mut said = held(&SAID);
    if said.len() < 64 && !said.contains(&line) {
        tracing::warn!("{line}");
        said.push(line);
    }
}

/// Something lists on their way to the card may still use.
struct Thing(#[allow(dead_code)] Box<dyn Any>);

// SAFETY: only objects of D3D12 and features of the library, neither bound to
// a thread, are left here.
unsafe impl Send for Thing {}

static LEFT: Mutex<Left<Thing>> = Mutex::new(Left::new());

/// Nobody records with `thing` any more: it goes once no list can use it.
fn leave<T: 'static>(thing: T) {
    held(&LEFT).push(Thing(Box::new(thing)));
}

/// Lets go of what the card is through with. (Not under the lock.)
fn sweep() {
    let gone = held(&LEFT).done();
    drop(gone);
}

// ---- Our passes around the model ----

/// The constants of `shaders/dlss_neural.hlsl`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    resolve: u32,
    hdr: u32,
    first: u32,
    same_size: u32,
    size: [u32; 2],
    work: [u32; 2],
    white: f32,
    most: f32,
    colour: f32,
    lights: f32,
}
/// The third of the program's passes, beside 0 and 1 of `resolve`.
const MOTION: u32 = 2;
const WORDS: u32 = (size_of::<Constants>() / 4) as u32;
/// Three views a pass reads through and one it writes through.
const VIEWS: u32 = 4;
/// Passes until a view is written again: two or three a present, and more presents
/// than are ever on their way.
const PASSES: u32 = 64;

struct Bridge {
    device: ID3D12Device,
    signature: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    next: AtomicU32,
}

// SAFETY: D3D12's objects are free-threaded.
unsafe impl Send for Bridge {}
// SAFETY: as above.
unsafe impl Sync for Bridge {}

impl Bridge {
    fn new(device: &ID3D12Device) -> Result<Bridge, String> {
        let parameters = [D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER1_0 { Constants: D3D12_ROOT_CONSTANTS { Num32BitValues: WORDS, ..Default::default() } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        }];
        let stretch = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: f32::MAX,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC {
            Version: D3D_ROOT_SIGNATURE_VERSION_1_1,
            Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 {
                Desc_1_1: D3D12_ROOT_SIGNATURE_DESC1 {
                    NumParameters: 1,
                    pParameters: parameters.as_ptr(),
                    NumStaticSamplers: 1,
                    pStaticSamplers: &stretch,
                    Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED,
                },
            },
        };
        // SAFETY: descriptions that live for the calls, a program of ours.
        unsafe {
            let mut blob = None;
            D3D12SerializeVersionedRootSignature(&desc, &mut blob, None).map_err(failed("a root signature of ours"))?;
            let blob = blob.ok_or("no root signature")?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let signature: ID3D12RootSignature = device.CreateRootSignature(0, bytes).map_err(failed("a root signature of ours"))?;
            let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: ManuallyDrop::new(Some(signature.clone())),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: PROGRAM.as_ptr().cast(), BytecodeLength: PROGRAM.len() },
                ..Default::default()
            };
            let pipeline = device.CreateComputePipelineState(&desc);
            ManuallyDrop::drop(&mut desc.pRootSignature);
            let heap = D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: VIEWS * PASSES,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                ..Default::default()
            };
            Ok(Bridge {
                device: device.clone(),
                pipeline: pipeline.map_err(failed("a program of ours"))?,
                views: device.CreateDescriptorHeap(&heap).map_err(failed("the views for a program of ours"))?,
                signature,
                next: AtomicU32::new(0),
            })
        }
    }

    /// Records one pass over `over` texels of `into`.
    ///
    /// # Safety
    /// An open list; what is read is at home, `into` is [`Is::Written`], and
    /// all live until it has run.
    unsafe fn pass(&self, list: &ID3D12GraphicsCommandList7, read: &[Seen], into: Seen, over: [u32; 2], constants: Constants) {
        let first = self.next.fetch_add(1, Relaxed) % PASSES * VIEWS;
        // SAFETY: the caller's; the views are this pass's alone until the
        // ring comes round.
        unsafe {
            let start = self.views.GetCPUDescriptorHandleForHeapStart().ptr;
            let step = self.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let place = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + step * (first + i) as usize };
            for (i, &(texture, format)) in read.iter().enumerate() {
                let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
                };
                self.device.CreateShaderResourceView(texture, Some(&desc), place(i as u32));
            }
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC { Format: into.1, ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D, ..Default::default() };
            self.device.CreateUnorderedAccessView(into.0, None::<&ID3D12Resource>, Some(&desc), place(VIEWS - 1));
            let constants = Constants { first, ..constants };
            // The heap before the root signature: it is indexed directly.
            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetComputeRootSignature(&self.signature);
            list.SetPipelineState(&self.pipeline);
            list.SetComputeRoot32BitConstants(0, WORDS, (&raw const constants).cast(), 0);
            list.Dispatch(over[0].div_ceil(8), over[1].div_ceil(8), 1);
        }
    }
}

fn bridge(device: &ID3D12Device) -> Result<&'static Bridge, String> {
    static BRIDGE: OnceLock<Result<Bridge, String>> = OnceLock::new();
    BRIDGE.get_or_init(|| Bridge::new(device)).as_ref().map_err(Clone::clone)
}

// ---- The model ----

/// The library's names for a texture and the part of it that counts.
macro_rules! names {
    ($name:literal) => {
        names!(@ $name, "", "SubrectBaseX", "SubrectBaseY", "SubrectWidth", "SubrectHeight")
    };
    (@ $name:literal, $($tail:literal),*) => {
        [$(match CStr::from_bytes_with_nul(concat!("DLSSNR.", $name, $tail, "\0").as_bytes()) {
            Ok(name) => name,
            Err(_) => unreachable!(),
        }),*]
    };
}

fn model(list: &ID3D12GraphicsCommandList7, [width, height]: [u32; 2]) -> Result<ngx::Feature, String> {
    ngx::Feature::new(Kind::Neural, list, |map| {
        for name in [c"Width", c"OutWidth", c"DLSSNR.Width", c"DLSSNR.InputWidth", c"DLSSNR.OutputWidth", c"DLSSNR.Output.Width"] {
            map.u32(name, width);
        }
        for name in [c"Height", c"OutHeight", c"DLSSNR.Height", c"DLSSNR.InputHeight", c"DLSSNR.OutputHeight", c"DLSSNR.Output.Height"] {
            map.u32(name, height);
        }
        map.u32(c"DLSSNR.Upscaling", 0);
        map.u32(c"DLSSNR.Hint.Render.Preset", 0);
        map.f32(c"DLSSNR.Scale", 1.0);
        map.f32(c"DLSSNR.ScalingRatio", 1.0);
    })
}

/// The model works on `color`, of `size`, into `out`.
///
/// # Safety
/// An open list; `color` and the frame's copies are at home, `out` is
/// [`Is::Written`], and all live until it has run, as does `model`.
/// `beside`: the queue an engine of its own works on, behind `list`.
/// `moved`: the frame's motion at another size, in place of the frame's own.
#[allow(clippy::too_many_arguments)]
unsafe fn evaluate(beside: Option<&ID3D12CommandQueue>, moved: Option<(&ID3D12Resource, [u32; 2])>, model: &ngx::Feature, list: &ID3D12GraphicsCommandList7, color: &ID3D12Resource, out: &ID3D12Resource, size: [u32; 2], inputs: &Inputs, options: &Options, reset: bool) -> Result<(), String> {
    let said = inputs.said();
    let (depth, motion) = inputs.copies();
    let (motion, motion_size) = moved.unwrap_or((motion, said.motion_size));
    let scale = motion_scale(said.motion_scale, said.motion_size, motion_size);
    let fill = |map: Map, step: usize| {
        if step > 0 {
            return false;
        }
        // The library's names are those of frame generation: the picture as
        // shown is its back buffer. As its colour it gets the same one.
        let parts: [(&ID3D12Resource, [u32; 2], [&CStr; 5]); 5] = [
            (color, size, names!("Backbuffer")),
            (color, size, names!("Color")),
            (out, size, names!("Output")),
            (depth, said.render, names!("Depth")),
            (motion, motion_size, names!("MVec")),
        ];
        for (texture, [width, height], [name, x, y, w, h]) in parts {
            map.resource(name, Some(texture));
            for (name, value) in [(x, 0), (y, 0), (w, width), (h, height)] {
                map.u32(name, value);
            }
        }
        for (name, value) in [
            (c"DLSSNR.MVecScaleX", scale[0]),
            (c"DLSSNR.MVecScaleY", scale[1]),
            (c"DLSSNR.ScalingRatio", size[0] as f32 / said.render[0].max(1) as f32),
            (c"DLSSNR.Intensity", options.neural_intensity),
            (c"DLSSNR.LocalToneStrength", options.neural_tone),
            (c"DLSSNR.LocalStructureStrength", options.neural_structure),
            // As the model likes.
            (c"DLSSNR.SkinStructureStrength", -1.0),
        ] {
            map.f32(name, value);
        }
        for (name, value) in [
            (c"DLSSNR.Enabled", 1),
            (c"DLSSNR.Reset", reset.into()),
            (c"DLSSNR.DepthInverted", said.inverted.into()),
            (c"DLSSNR.UICorrection", 0),
        ] {
            map.u32(name, value);
        }
        if beside.is_some() {
            map.resource(c"DLSSNR.Queue", beside);
            // (Names of its own, which it reads before NVIDIA's.)
            map.f32(c"CompactNR.Tone", options.neural_tone);
            map.f32(c"CompactNR.Style", options.neural_style);
            map.f32(c"CompactNR.Skin", options.neural_skin);
            map.u32(c"CompactNR.AutoMask", options.neural_mask.into());
        } else {
            map.u32(c"DLSSNR.Style", 1);
            map.u32(c"DLSSNR.UseAutoMask", 0);
        }
        true
    };
    // SAFETY: the caller's.
    unsafe { model.evaluate(list, fill) }
}

/// What a unit of motion is in texels of the motion's own texture, where that
/// was made at the size `now` from one of the size `was`. (Nought stands for one.)
fn motion_scale(scale: [f32; 2], was: [u32; 2], now: [u32; 2]) -> [f32; 2] {
    std::array::from_fn(|i| {
        let scale = if scale[i] == 0.0 { 1.0 } else { scale[i] };
        if was[i] == now[i] { scale } else { scale * now[i] as f32 / was[i].max(1) as f32 }
    })
}

// ---- At the present ----

/// The format a picture it can work on is seen in.
fn seen_as(format: DXGI_FORMAT, hdr: bool) -> Option<DXGI_FORMAT> {
    let seen = match passes::plain(format) {
        f @ (DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_R10G10B10A2_UNORM) => f,
        _ => return None,
    };
    (!hdr || seen == DXGI_FORMAT_R10G10B10A2_UNORM).then_some(seen)
}

/// The size the model works at: even numbers.
fn worked_at(size: [u32; 2], part: f32) -> [u32; 2] {
    if part >= 1.0 { size } else { size.map(|n| ((n as f32 * part / 2.0).round() as u32 * 2).clamp(2, n.max(2))) }
}

/// What it is made for. Anything else, and it is made anew.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Key {
    size: [u32; 2],
    work: [u32; 2],
    format: i32,
    hdr: bool,
    /// Our own pass lays its answer on the picture, for the sake of the colours.
    laid: bool,
}

struct Made {
    key: Key,
    model: ngx::Feature,
    /// What the model is shown and what it gives, where that is not the
    /// picture itself.
    between: Option<[ID3D12Resource; 2]>,
    out: ID3D12Resource,
    /// Where an engine of its own works.
    side: Option<Side>,
    /// It takes no motion larger than its picture: then it gets this one.
    moved: Option<ID3D12Resource>,
}

// SAFETY: D3D12's objects are free-threaded, and the library's are used
// under its lock.
unsafe impl Send for Made {}
// SAFETY: as above.
unsafe impl Sync for Made {}

struct Session {
    /// Those of the last picture, for the log.
    options: Option<Options>,
    made: Option<Arc<Made>>,
    refused: Option<Key>,
    /// When the model last worked.
    last: Option<Instant>,
    /// Pictures in a row without a frame's depth and motion.
    without: u32,
}

static SESSION: Mutex<Session> = Mutex::new(Session { options: None, made: None, refused: None, last: None, without: 0 });

impl Session {
    fn stop(&mut self) {
        self.made.take().into_iter().for_each(leave);
        self.last = None;
    }

    fn make(&mut self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, key: Key, seen: DXGI_FORMAT) -> Result<Arc<Made>, String> {
        // The library has no views in a typeless texture's own format.
        // An engine of its own takes eight bits alone.
        let own = ngx::is_own();
        let between = if key.hdr || key.laid || key.work != key.size || key.format != seen.0 || own && seen == DXGI_FORMAT_R10G10B10A2_UNORM {
            Some([texture(device, key.work, PROXY, true)?, texture(device, key.work, PROXY, true)?])
        } else {
            None
        };
        let side = own.then(|| Side::new(device)).transpose()?;
        let moved = (own && key.work != key.size).then(|| texture(device, key.work, DXGI_FORMAT_R16G16_FLOAT, true)).transpose()?;
        let made = Arc::new(Made { key, side, moved, out: texture(device, key.size, seen, true)?, model: model(list, key.work)?, between });
        tracing::info!(size = ?key.size, format = key.format, hdr = key.hdr, works_at = ?key.work, own, "neural rendering: the model is made");
        self.made = Some(made.clone());
        self.last = None;
        Ok(made)
    }
}

/// A frame is shown, by `list`, which is open: the model works on `picture`.
/// `white`: the picture is HDR10, and white is so many nits. What to show in
/// its place, at home when the list has run, and the format to see it in;
/// none: the picture itself. `keeps`: what has to live until the list ran.
/// `timeline`: that of the queue `list` goes to next, for an engine of its own.
///
/// # Safety
/// `picture` is at home and lives until the list has run; the caller sets
/// the list's heaps, root signature and pipeline anew.
pub(crate) unsafe fn over(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList7,
    timeline: &dyn FenceTimeline,
    picture: &ID3D12Resource,
    white: Option<f32>,
    inputs: Option<&Inputs>,
    keeps: &mut Vec<Box<dyn Any + Send>>,
) -> Option<(ID3D12Resource, DXGI_FORMAT)> {
    let mut s = held(&SESSION);
    if !wanted() {
        s.stop();
        (s.refused, s.options) = (None, None);
        stands_now(Stands::Off);
        return None;
    }
    ngx::prepare(device);
    let options = CHOICE.get().map_or(Options::from(options::FULL), |choice| (choice.look)().into());
    if s.options.is_none() {
        tracing::info!(?options, "neural rendering: options");
    }
    s.options = Some(options);
    if let Err(why) = ngx::neural() {
        once("not used", &why);
        stands_now(Stands::Refused);
        return None;
    }
    // SAFETY: a plain question about a live texture.
    let desc = unsafe { picture.GetDesc() };
    let size = [desc.Width as u32, desc.Height];
    let key = Key { size, work: worked_at(size, options.neural_scale), format: desc.Format.0, hdr: white.is_some(), laid: options.neural_colour < 1.0 };
    if s.refused == Some(key) {
        stands_now(Stands::Refused);
        return None;
    }
    let Some(inputs) = inputs else {
        // A menu, a film, a load.
        if s.last.is_some_and(|last| last.elapsed() > IDLE) {
            s.stop();
        }
        stands_now(Stands::Waits);
        // Said once where it lasts: without the frame's depth and motion it has
        // nothing to go by.
        s.without = s.without.saturating_add(1);
        if s.without == 1800 {
            once("waits", "the game's upscaler hands over no depth and motion (an upscaler has to be on, best DLSS)");
        }
        return None;
    };
    s.without = 0;
    let Some(seen) = seen_as(desc.Format, key.hdr).filter(|_| desc.SampleDesc.Count == 1 && desc.DepthOrArraySize == 1) else {
        s.refused = Some(key);
        once("not used", &format!("it does not take a picture of format {}", desc.Format.0));
        stands_now(Stands::Refused);
        return None;
    };
    let made = match s.made.clone().filter(|made| made.key == key) {
        Some(made) => Ok(made),
        None => {
            s.stop();
            s.make(device, list, key, seen)
        }
    };
    let reset = inputs.said().reset || s.last.is_none_or(|last| last.elapsed() > GAP);
    let done = made.and_then(|made| {
        keeps.push(Box::new(made.clone()));
        keeps.push(inputs.kept());
        // SAFETY: the caller's; what is ours is kept with the list, and is at
        // home between presents.
        unsafe { made.work(device, list, timeline, (picture, seen), white, inputs, &options, reset) }?;
        Ok(made.out.clone())
    });
    match done {
        Ok(out) => {
            if s.last.replace(Instant::now()).is_none() {
                tracing::info!("neural rendering: works on the picture");
            }
            stands_now(Stands::Works);
            Some((out, seen))
        }
        Err(why) => {
            s.stop();
            s.refused = Some(key);
            once("not used until it is switched off and on", &why);
            stands_now(Stands::Refused);
            None
        }
    }
}

impl Made {
    /// # Safety
    /// As [`over`]; this and the frame's copies live until the list has run.
    #[allow(clippy::too_many_arguments)]
    unsafe fn work(&self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, timeline: &dyn FenceTimeline, picture: Seen, white: Option<f32>, inputs: &Inputs, options: &Options, reset: bool) -> Result<(), String> {
        if let Some(side) = &self.side {
            // SAFETY: the caller's.
            return unsafe { self.work_beside(side, device, list, timeline, picture, white, inputs, options, reset) };
        }
        let answer = |from: &ID3D12Resource, into: &ID3D12Resource, size: [u32; 2]| {
            turn(list, &[into], Is::Home, Is::Written);
            // SAFETY: the caller's; turned before it is written and back
            // before it is read.
            let done = unsafe { evaluate(None, None, &self.model, list, from, into, size, inputs, options, reset) };
            turn(list, &[into], Is::Written, Is::Home);
            done
        };
        let Some([shown, given]) = &self.between else { return answer(picture.0, &self.out, self.key.size) };
        let bridge = bridge(device)?;
        let pass = |read: &[Seen], into: Seen, over: [u32; 2], resolve: bool| {
            turn(list, &[into.0], Is::Home, Is::Written);
            // SAFETY: the caller's; as above.
            unsafe { bridge.pass(list, read, into, over, constants(&self.key, white, resolve, options.neural_colour)) };
            turn(list, &[into.0], Is::Written, Is::Home);
        };
        pass(&[picture], (shown, PROXY), self.key.work, false);
        answer(shown, given, self.key.work)?;
        pass(&[picture, (shown, PROXY), (given, PROXY)], (&self.out, picture.1), self.key.size, true);
        Ok(())
    }

    /// [`Made::work`] for an engine of its own: what it is shown is made in a list
    /// that goes ahead, it works on the queue beside, and `list` has the rest.
    ///
    /// # Safety
    /// As [`over`]; this and the frame's copies live until `list` has run.
    #[allow(clippy::too_many_arguments)]
    unsafe fn work_beside(&self, side: &Side, device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, timeline: &dyn FenceTimeline, picture: Seen, white: Option<f32>, inputs: &Inputs, options: &Options, reset: bool) -> Result<(), String> {
        let bridge = bridge(device)?;
        let pass = |list: &ID3D12GraphicsCommandList7, read: &[Seen], into: Seen, over: [u32; 2], resolve: bool| {
            turn(list, &[into.0], Is::Home, Is::Written);
            // SAFETY: the caller's; turned before it is written and back before
            // it is read.
            unsafe { bridge.pass(list, read, into, over, constants(&self.key, white, resolve, options.neural_colour)) };
            turn(list, &[into.0], Is::Written, Is::Home);
        };
        let (from, into, size) = match &self.between {
            Some([shown, given]) => (shown, given, self.key.work),
            None => (picture.0, &self.out, self.key.size),
        };
        let (front, number) = side.open()?;
        if self.between.is_some() {
            pass(&front, &[picture], (from, PROXY), self.key.work, false);
        }
        let motion = inputs.said().motion_size;
        let larger = (0..2).any(|i| motion[i] > size[i]);
        let moved = self.moved.as_ref().filter(|_| larger).map(|moved| (moved, size));
        if let Some((moved, _)) = moved {
            turn(&front, &[moved], Is::Home, Is::Written);
            let what = Constants { resolve: MOTION, size: motion, work: size, ..constants(&self.key, white, false, 1.0) };
            // SAFETY: as above; the frame's motion rests where a shader reads it.
            unsafe { bridge.pass(&front, &[(inputs.copies().1, DXGI_FORMAT_R16G16_FLOAT)], (moved, DXGI_FORMAT_R16G16_FLOAT), size, what) };
            turn(&front, &[moved], Is::Written, Is::Home);
        }
        // With nothing to go by, its past would only leave trails.
        let reset = reset || larger && moved.is_none();
        turn(&front, &[into], Is::Home, Is::Written);
        let working = side.send(number, timeline)?;
        // SAFETY: the front list is ahead of it on the card; the rest is the caller's.
        let done = unsafe { evaluate(Some(side.queue()), moved, &self.model, &front, from, into, size, inputs, options, reset) };
        drop(working);
        done?;
        turn(list, &[into], Is::Written, Is::Home);
        if self.between.is_some() {
            pass(list, &[picture, (from, PROXY), (into, PROXY)], (&self.out, picture.1), self.key.size, true);
        }
        Ok(())
    }
}

fn constants(key: &Key, white: Option<f32>, resolve: bool, colour: f32) -> Constants {
    Constants {
        resolve: resolve.into(),
        hdr: key.hdr.into(),
        first: 0,
        same_size: (key.size == key.work).into(),
        size: key.size,
        work: key.work,
        white: white.unwrap_or(1.0).max(80.0),
        most: MOST,
        colour: colour.clamp(0.0, 1.0),
        lights: 0.0,
    }
}

#[cfg(test)]
#[path = "neural/card_tests.rs"]
mod card_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_pictures_for_a_screen_only() {
        assert_eq!(seen_as(DXGI_FORMAT_R8G8B8A8_TYPELESS, false), Some(DXGI_FORMAT_R8G8B8A8_UNORM));
        assert_eq!(seen_as(DXGI_FORMAT_R10G10B10A2_TYPELESS, true), Some(DXGI_FORMAT_R10G10B10A2_UNORM));
        assert_eq!(seen_as(DXGI_FORMAT_R8G8B8A8_UNORM, true), None);
        assert_eq!(seen_as(DXGI_FORMAT_R16G16B16A16_FLOAT, false), None);
    }

    #[test]
    fn motion_says_the_same_at_another_size() {
        assert_eq!(motion_scale([0.0, 2.0], [1920, 1080], [1920, 1080]), [1.0, 2.0]);
        // Ten texels of 1920 are five of 960: the same part of the picture.
        assert_eq!(motion_scale([1.0, -1.0], [1920, 1080], [960, 540]), [0.5, -0.5]);
    }

    #[test]
    fn it_works_at_even_sizes() {
        assert_eq!(worked_at([3840, 2160], 1.0), [3840, 2160]);
        assert_eq!(worked_at([3840, 2160], 0.667), [2562, 1440]);
        assert_eq!(worked_at([3, 1], 0.25), [2, 2]);
    }

    #[test]
    fn the_names_of_the_library_s_parts_are_whole() {
        assert_eq!(names!("MVec"), [c"DLSSNR.MVec", c"DLSSNR.MVecSubrectBaseX", c"DLSSNR.MVecSubrectBaseY", c"DLSSNR.MVecSubrectWidth", c"DLSSNR.MVecSubrectHeight"]);
        assert_eq!(WORDS, 12);
    }
}
