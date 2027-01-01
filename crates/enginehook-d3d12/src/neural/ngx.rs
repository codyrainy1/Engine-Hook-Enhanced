//! The driver's NGX library: loaded once from where the driver says it is,
//! called through its exports (`nvsdk_ngx.h`). Streamline uses the same one for
//! its own features, so its calls and ours take turns ([`one`]).

use std::ffi::{CStr, c_void};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

use windows::Win32::Graphics::Direct3D12::ID3D12Device;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{Interface, PCSTR, PCWSTR};

use super::{files, own};

pub(super) type Params = c_void;
type Init = unsafe extern "C" fn(*const u8, i32, *const u8, *const u16, *mut c_void, u32, *const Info) -> u32;
pub(super) type GetParams = unsafe extern "C" fn(*mut *mut Params) -> u32;
pub(super) type Destroy = unsafe extern "C" fn(*mut Params) -> u32;
pub(super) type Create = unsafe extern "C" fn(*mut c_void, i32, *mut Params, *mut *mut c_void) -> u32;
pub(super) type Evaluate = unsafe extern "C" fn(*mut c_void, *const c_void, *const Params, *const c_void) -> u32;
pub(super) type Release = unsafe extern "C" fn(*mut c_void) -> u32;

/// `NVSDK_NGX_FeatureCommonInfo`.
#[repr(C)]
struct Info {
    paths: *const *const u16,
    count: u32,
    internal: *mut c_void,
    log: usize,
    level: u32,
    alone: bool,
}

/// Places in the table of `NVSDK_NGX_Parameter`: the compiler puts functions
/// of one name in the reverse order.
mod slot {
    pub const SET_RESOURCE: usize = 1;
    pub const SET_U32: usize = 4;
    pub const SET_F32: usize = 6;
    pub const GET_I32: usize = 11;
    pub const GET_U32: usize = 12;
}

/// A parameter block of the library's.
#[derive(Clone, Copy)]
pub(super) struct Map(pub(super) *mut Params);

impl Map {
    fn at(self, slot: usize) -> usize {
        // SAFETY: a live object of the library's, its table first; the table
        // has 17 places.
        unsafe { (*self.0.cast::<*const usize>()).add(slot).read() }
    }

    pub(super) fn u32(self, name: &CStr, value: u32) {
        // SAFETY: the table's function for this kind of value, by the
        // library's header; a text with an end.
        unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut Params, *const i8, u32)>(self.at(slot::SET_U32))(self.0, name.as_ptr(), value) }
    }

    pub(super) fn f32(self, name: &CStr, value: f32) {
        // SAFETY: as above.
        unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut Params, *const i8, f32)>(self.at(slot::SET_F32))(self.0, name.as_ptr(), value) }
    }

    /// A resource, or none.
    pub(super) fn resource<T: Interface>(self, name: &CStr, value: Option<&T>) {
        let raw = value.map_or(std::ptr::null_mut(), Interface::as_raw);
        // SAFETY: as above.
        unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut Params, *const i8, *mut c_void)>(self.at(slot::SET_RESOURCE))(self.0, name.as_ptr(), raw) }
    }

    fn get(self, slot: usize, name: &CStr) -> Option<u32> {
        let mut out = 0u64;
        // SAFETY: as above; no kind of value has more than eight bytes.
        let said = unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*const Params, *const i8, *mut u64) -> u32>(self.at(slot))(self.0, name.as_ptr(), &mut out) };
        well(said).then_some(out as u32)
    }

    pub(super) fn get_i32(self, name: &CStr) -> Option<u32> {
        self.get(slot::GET_I32, name)
    }

    pub(super) fn get_u32(self, name: &CStr) -> Option<u32> {
        self.get(slot::GET_U32, name)
    }
}

/// Failures are 0xBAD0_0000 and on.
pub(super) fn well(said: u32) -> bool {
    said & 0xFFF0_0000 != 0xBAD0_0000
}

/// A failure's name in `nvsdk_ngx_defs.h`.
pub(super) fn meaning(said: u32) -> &'static str {
    match said & 0xF_FFFF {
        0x1 => "feature not supported",
        0x2 => "platform error",
        0x3 => "feature exists already",
        0x4 => "feature not found",
        0x5 => "invalid parameter",
        0x7 => "not initialized",
        0x8 => "unsupported input format",
        0x9 => "a texture cannot be written to",
        0xA => "an input is missing",
        0xB => "the feature could not be started",
        0xC => "out of date",
        0xD => "out of video memory",
        0xE => "unsupported format",
        0x10 => "unsupported parameter",
        0x11 => "denied",
        _ => "no name for it here",
    }
}

/// The feature numbers of `NVSDK_NGX_Feature`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Neural = 18,
}

pub(super) struct Ngx {
    pub(super) allocate: GetParams,
    pub(super) destroy: Destroy,
    pub(super) create: Create,
    pub(super) evaluate: Evaluate,
    pub(super) release: Release,
}

/// What this card and driver have, or why not.
struct There {
    ngx: Ngx,
    neural: Result<(), String>,
    /// The functions are those of a file this program loaded itself
    /// ([`own`]); NVIDIA's library has no part in it.
    own: bool,
}

static THERE: OnceLock<Result<There, String>> = OnceLock::new();
/// The library is for one thread at a time.
static ONE: Mutex<()> = Mutex::new(());

/// Held by whoever has the library work, Streamline's upscaling too.
pub(crate) fn one() -> MutexGuard<'static, ()> {
    super::held(&ONE)
}

fn there() -> Result<&'static There, String> {
    THERE.get().ok_or("the driver's library was not asked for")?.as_ref().map_err(Clone::clone)
}

pub(super) fn neural() -> Result<(), String> {
    there()?.neural.clone()
}

/// Whether the model is a file's of its own ([`own`]).
pub(super) fn is_own() -> bool {
    there().is_ok_and(|there| there.own)
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Where the driver says its library is.
fn libraries() -> Vec<String> {
    let keys = [
        (r"SYSTEM\CurrentControlSet\Services\nvlddmkm\Parameters\NGXCore", "NGXPath"),
        (r"SYSTEM\CurrentControlSet\Services\nvlddmkm\NGXCore", "NGXPath"),
        (r"SOFTWARE\NVIDIA Corporation\Global\NGXCore", "FullPath"),
    ];
    let read = |(key, value): (&str, &str)| {
        let (key, value, mut text, mut bytes) = (wide(key), wide(value), vec![0u16; 1024], 2048u32);
        // SAFETY: texts with an end, and room for so many bytes.
        let said = unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(value.as_ptr()), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut bytes))
        };
        let end = text.iter().position(|&c| c == 0)?;
        said.is_ok().then(|| format!(r"{}\_nvngx.dll", String::from_utf16_lossy(&text[..end]).trim_end_matches('\\')))
    };
    keys.into_iter().filter_map(read).collect()
}

/// Gets the driver's library ready, once.
pub(super) fn prepare(device: &ID3D12Device) {
    prepare_from(device, files::folders);
}

pub(super) fn prepare_from(device: &ID3D12Device, folders: impl FnOnce() -> Vec<PathBuf>) {
    THERE.get_or_init(|| {
        let folders = folders();
        if let Some(file) = files::stand_in(&folders) {
            let made = own::begin(device, &file).map(|ngx| There { ngx, neural: Ok(()), own: true });
            match &made {
                Ok(_) => tracing::info!(?file, log = ?own::log_file(), "neural rendering: an engine of its own, not NVIDIA's file; this program loads it itself, and it is ready"),
                Err(why) => tracing::warn!(?file, "neural rendering: an engine of its own, not NVIDIA's file: not to be had: {why}"),
            }
            return made;
        }
        let made = match files::found(&folders) {
            true => {
                let _one = one();
                begin(device, &folders)
            }
            false => Err(format!("no {} in the folder {} or {} beside the program", files::NEURAL, files::PLACES[0], files::PLACES[1])),
        };
        match &made {
            Ok(there) => tracing::info!(?folders, neural_rendering = ?there.neural, "neural rendering: the library is ready"),
            Err(why) => tracing::warn!(?folders, "neural rendering: not to be had: {why}"),
        }
        made
    });
}

fn begin(device: &ID3D12Device, folders: &[PathBuf]) -> Result<There, String> {
    let found = libraries().into_iter().find_map(|path| {
        // SAFETY: a text with an end; the driver's own library.
        unsafe { LoadLibraryExW(PCWSTR(wide(&path).as_ptr()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }.ok()
    });
    let library = found.ok_or("the driver has no NGX library (is this an NVIDIA RTX card with its driver?)")?;
    let export = |name: &CStr| {
        // SAFETY: a library that stays, a text with an end.
        unsafe { GetProcAddress(library, PCSTR(name.as_ptr().cast())) }
            .map(|f| f as usize)
            .ok_or_else(|| format!("the driver's library has no {}", name.to_string_lossy()))
    };
    // SAFETY: the exports by their header.
    let (init, able, ngx) = unsafe {
        (
            std::mem::transmute::<usize, Init>(export(c"NVSDK_NGX_D3D12_Init_ProjectID")?),
            std::mem::transmute::<usize, GetParams>(export(c"NVSDK_NGX_D3D12_GetCapabilityParameters")?),
            Ngx {
                allocate: std::mem::transmute::<usize, GetParams>(export(c"NVSDK_NGX_D3D12_AllocateParameters")?),
                destroy: std::mem::transmute::<usize, Destroy>(export(c"NVSDK_NGX_D3D12_DestroyParameters")?),
                create: std::mem::transmute::<usize, Create>(export(c"NVSDK_NGX_D3D12_CreateFeature")?),
                evaluate: std::mem::transmute::<usize, Evaluate>(export(c"NVSDK_NGX_D3D12_EvaluateFeature")?),
                release: std::mem::transmute::<usize, Release>(export(c"NVSDK_NGX_D3D12_ReleaseFeature")?),
            },
        )
    };
    // The library may look into these at any time.
    let paths: Vec<*const u16> = folders.iter().map(|folder| wide(&folder.to_string_lossy()).leak().as_ptr()).collect();
    let paths = paths.leak();
    let info = Box::leak(Box::new(Info { paths: paths.as_ptr(), count: paths.len() as u32, internal: std::ptr::null_mut(), log: 0, level: 0, alone: false }));
    let data = wide(&std::env::temp_dir().to_string_lossy());
    // SAFETY: texts with an end, a live device, and what stays for good.
    let said = unsafe { init(c"b2f0a4d6-0c37-4e51-8d1e-7a95c3e6f218".as_ptr().cast(), 0, c"1.0".as_ptr().cast(), data.as_ptr(), device.as_raw(), 0x15, info) };
    if !well(said) {
        return Err(format!("it does not begin ({said:#x})"));
    }
    let mut can = std::ptr::null_mut();
    // SAFETY: a place for the answer.
    let said = unsafe { able(&mut can) };
    if !well(said) || can.is_null() {
        return Err(format!("it does not say what it can do ({said:#x})"));
    }
    let map = Map(can);
    // Whether its table is the one described here.
    map.u32(c"enginehook.try", 0x1234_5678);
    if map.get_u32(c"enginehook.try") != Some(0x1234_5678) {
        return Err("its parameters are laid out in an unknown way".into());
    }
    let there = There {
        // The library does not always speak of it, so only a clear no counts.
        neural: match map.get_i32(c"DLSSNR.NeedsUpdatedDriver") {
            Some(1) => Err("it needs a newer driver".into()),
            _ => Ok(()),
        },
        ngx,
        own: false,
    };
    // SAFETY: what it made for us.
    unsafe { (there.ngx.destroy)(can) };
    Ok(there)
}

/// A feature the library made for us. Whoever drops it knows that no list on
/// its way uses it.
pub(super) struct Feature {
    handle: usize,
    params: usize,
}

impl Feature {
    /// `list` is open and a direct one; `fill` tells what it is made for.
    pub(super) fn new(kind: Kind, list: &impl Interface, fill: impl FnOnce(Map)) -> Result<Feature, String> {
        let There { ngx, own, .. } = there()?;
        let _one = (!own).then(one);
        let mut params = std::ptr::null_mut();
        // SAFETY: a place for the answer.
        let said = unsafe { (ngx.allocate)(&mut params) };
        if !well(said) || params.is_null() {
            return Err(format!("no parameters ({said:#x})"));
        }
        let map = Map(params);
        map.u32(c"CreationNodeMask", 1);
        map.u32(c"VisibilityNodeMask", 1);
        fill(map);
        let mut handle = std::ptr::null_mut();
        // SAFETY: an open list, the parameters just filled, a place for the answer.
        let said = unsafe { (ngx.create)(list.as_raw(), kind as i32, params, &mut handle) };
        if !well(said) || handle.is_null() {
            // SAFETY: made just now.
            unsafe { (ngx.destroy)(params) };
            if *own {
                return Err(format!("the file does not make it ({said:#x}, {}){}", meaning(said), own::its_words()));
            }
            return Err(format!("the library does not make it ({said:#x}, {}); NVIDIA has it for RTX 50 cards with a recent driver", meaning(said)));
        }
        let made = Feature { handle: handle as usize, params: params as usize };
        made.runs()?;
        Ok(made)
    }

    /// A file of its own says yes to everything, and hands the picture back as it
    /// came where its network cannot run. Whether it can, it writes down.
    fn runs(&self) -> Result<(), String> {
        let map = Map(self.params as *mut Params);
        match is_own() && map.get_i32(c"CompactNR.Running") == Some(0) {
            true => Err(format!("the file's network does not run on this card{}", own::its_words())),
            false => Ok(()),
        }
    }

    /// Records its work, once for each step `fill` says yes to.
    ///
    /// # Safety
    /// An open direct list; what `fill` names lies as the library wants it
    /// (read: a shader resource; written: an unordered access) and lives, as
    /// does this, until the list has run.
    pub(super) unsafe fn evaluate(&self, list: &impl Interface, mut fill: impl FnMut(Map, usize) -> bool) -> Result<(), String> {
        let There { ngx, own, .. } = there()?;
        let _one = (!own).then(one);
        let map = Map(self.params as *mut Params);
        for step in 0.. {
            if !fill(map, step) {
                break;
            }
            // SAFETY: the caller's.
            let said = unsafe { (ngx.evaluate)(list.as_raw(), self.handle as *const c_void, map.0, std::ptr::null()) };
            if !well(said) {
                let words = if *own { own::its_words() } else { String::new() };
                return Err(format!("the library refuses a picture ({said:#x}, {}){words}", meaning(said)));
            }
        }
        self.runs()
    }
}

impl Drop for Feature {
    fn drop(&mut self) {
        let Ok(there) = there() else { return };
        let _one = (!there.own).then(one);
        // SAFETY: made by the library for us; no list uses it any more.
        unsafe {
            (there.ngx.release)(self.handle as *mut c_void);
            (there.ngx.destroy)(self.params as *mut Params);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_are_told_from_answers_and_without_the_library_nothing_is_there() {
        assert!(well(1) && !well(0xBAD0_0005));
        assert_eq!((meaning(0xBAD0_0001), meaning(0xBAD0_000D)), ("feature not supported", "out of video memory"));
        assert!(neural().is_err());
    }
}
