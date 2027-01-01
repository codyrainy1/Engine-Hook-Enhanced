//! A file named `nvngx_dlssnr.dll` that is not NVIDIA's but an engine of its
//! own with the same interface ("Cleaned CUDA NR", MIT): NVIDIA's library starts
//! NVIDIA's files alone, and this one is made to be loaded by the program itself.
//! So it is, and NVIDIA's library has no part in it. Which files are meant:
//! [`super::files::stands_in`]. Any other file goes NVIDIA's way, whoever signed it.
//!
//! What its functions are given is a parameter block of ours with the table of
//! functions `nvsdk_ngx_params.h` describes.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_void};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use windows::Win32::Graphics::Direct3D12::ID3D12Device;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
use windows::core::{Interface, PCSTR, PCWSTR};

use super::ngx::{Create, Evaluate, Ngx, Params, Release, meaning, well, wide};

/// `NVSDK_NGX_Result_Success` and the answer for a name that is not there.
const DONE: u32 = 1;
const NOT_THERE: u32 = 0xBAD0_0010;
/// The name of its log, in the folder it is given.
const LOG: &str = "compact_nr_ngx.log";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Pointer(usize),
    Whole(i64),
    Part(f64),
}

/// `NVSDK_NGX_Parameter` as MSVC lays it out: its table first.
#[repr(C)]
struct Block {
    table: *const [usize; 17],
    values: Mutex<HashMap<CString, Value>>,
}

impl Block {
    /// # Safety
    /// `this` is a block of [`allocate`]'s, `name` a text with an end or null.
    unsafe fn set(this: *mut Params, name: *const i8, value: Value) {
        if name.is_null() {
            return;
        }
        // SAFETY: the caller's.
        let (block, name) = unsafe { (&*this.cast::<Block>(), CStr::from_ptr(name)) };
        block.values.lock().unwrap_or_else(PoisonError::into_inner).insert(name.to_owned(), value);
    }

    /// # Safety
    /// As [`Block::set`]; `out` is a place for a `T` or null.
    unsafe fn get<T>(this: *const Params, name: *const i8, out: *mut T, of: impl FnOnce(Value) -> Option<T>) -> u32 {
        if name.is_null() || out.is_null() {
            return NOT_THERE;
        }
        // SAFETY: the caller's.
        let (block, name) = unsafe { (&*this.cast::<Block>(), CStr::from_ptr(name)) };
        let value = block.values.lock().unwrap_or_else(PoisonError::into_inner).get(name).copied();
        match value.and_then(of) {
            Some(value) => {
                // SAFETY: the caller's.
                unsafe { out.write(value) };
                DONE
            }
            None => NOT_THERE,
        }
    }
}

fn whole(value: Value) -> Option<i64> {
    match value {
        Value::Whole(v) => Some(v),
        Value::Part(v) => Some(v as i64),
        Value::Pointer(_) => None,
    }
}

fn part(value: Value) -> Option<f64> {
    match value {
        Value::Whole(v) => Some(v as f64),
        Value::Part(v) => Some(v),
        Value::Pointer(_) => None,
    }
}

fn pointer(value: Value) -> Option<usize> {
    match value {
        Value::Pointer(v) => Some(v),
        _ => None,
    }
}

/// The functions of the table, one for each kind of value.
macro_rules! kinds {
    ($($set:ident $get:ident $kind:ty: $into:expr, $of:expr;)*) => {$(
        unsafe extern "C" fn $set(this: *mut Params, name: *const i8, value: $kind) {
            // SAFETY: the table is reached through a block of ours alone.
            unsafe { Block::set(this, name, $into(value)) }
        }
        unsafe extern "C" fn $get(this: *const Params, name: *const i8, out: *mut $kind) -> u32 {
            // SAFETY: as above.
            unsafe { Block::get(this, name, out, $of) }
        }
    )*};
}

kinds! {
    set_pointer get_pointer usize: Value::Pointer, pointer;
    set_i32 get_i32 i32: |v| Value::Whole(i64::from(v)), |v| whole(v).map(|v| v as i32);
    set_u32 get_u32 u32: |v| Value::Whole(i64::from(v)), |v| whole(v).map(|v| v as u32);
    set_f64 get_f64 f64: Value::Part, part;
    set_f32 get_f32 f32: |v| Value::Part(f64::from(v)), |v| part(v).map(|v| v as f32);
    set_u64 get_u64 u64: |v| Value::Whole(v as i64), |v| whole(v).map(|v| v as u64);
}

unsafe extern "C" fn reset(this: *mut Params) {
    // SAFETY: as in `kinds`.
    unsafe { &*this.cast::<Block>() }.values.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

/// The places are [`super::ngx`]'s `slot`: any pointer, a texture of D3D12, one
/// of D3D11, then the numbers; the same again for the answers.
fn table() -> [usize; 17] {
    [
        set_pointer as *const () as usize,
        set_pointer as *const () as usize,
        set_pointer as *const () as usize,
        set_i32 as *const () as usize,
        set_u32 as *const () as usize,
        set_f64 as *const () as usize,
        set_f32 as *const () as usize,
        set_u64 as *const () as usize,
        get_pointer as *const () as usize,
        get_pointer as *const () as usize,
        get_pointer as *const () as usize,
        get_i32 as *const () as usize,
        get_u32 as *const () as usize,
        get_f64 as *const () as usize,
        get_f32 as *const () as usize,
        get_u64 as *const () as usize,
        reset as *const () as usize,
    ]
}

unsafe extern "C" fn allocate(out: *mut *mut Params) -> u32 {
    static TABLE: std::sync::OnceLock<[usize; 17]> = std::sync::OnceLock::new();
    let block = Box::new(Block { table: TABLE.get_or_init(table), values: Mutex::default() });
    // SAFETY: a place for the answer.
    unsafe { out.write(Box::into_raw(block).cast()) };
    DONE
}

unsafe extern "C" fn destroy(params: *mut Params) -> u32 {
    // SAFETY: made by `allocate`, and given back once.
    drop(unsafe { Box::from_raw(params.cast::<Block>()) });
    DONE
}

type InitExt = unsafe extern "C" fn(u64, *const u16, *mut c_void, u32, *const Params) -> u32;

/// Loads `file` and gets it ready on `device`.
pub(super) fn begin(device: &ID3D12Device, file: &Path) -> Result<Ngx, String> {
    // SAFETY: a text with an end. The player put this file there to be run.
    let library = unsafe { LoadLibraryExW(PCWSTR(wide(&file.to_string_lossy()).as_ptr()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }
        .map_err(|why| format!("the file does not load: {why} (it needs an NVIDIA card with its driver)"))?;
    let export = |name: &CStr| {
        // SAFETY: a library that stays, a text with an end.
        unsafe { GetProcAddress(library, PCSTR(name.as_ptr().cast())) }.map(|f| f as usize).ok_or_else(|| format!("the file has no {}", name.to_string_lossy()))
    };
    // SAFETY: the exports by their header (`nvsdk_ngx.h`, for a feature's file).
    let (init, ngx) = unsafe {
        (
            std::mem::transmute::<usize, InitExt>(export(c"NVSDK_NGX_D3D12_Init_Ext")?),
            Ngx {
                allocate,
                destroy,
                create: std::mem::transmute::<usize, Create>(export(c"NVSDK_NGX_D3D12_CreateFeature")?),
                evaluate: std::mem::transmute::<usize, Evaluate>(export(c"NVSDK_NGX_D3D12_EvaluateFeature")?),
                release: std::mem::transmute::<usize, Release>(export(c"NVSDK_NGX_D3D12_ReleaseFeature")?),
            },
        )
    };
    let data = wide(&std::env::temp_dir().to_string_lossy());
    // SAFETY: a text with an end and a live device, which it keeps itself.
    let said = unsafe { init(0, data.as_ptr(), device.as_raw(), 0x15, std::ptr::null()) };
    if !well(said) {
        return Err(format!("the file does not begin ({said:#x}, {}){}", meaning(said), its_words()));
    }
    Ok(ngx)
}

pub(super) fn log_file() -> PathBuf {
    std::env::temp_dir().join(LOG)
}

/// The last lines of its own log, for ours: why it does not work stands there alone.
pub(super) fn its_words() -> String {
    let read = || -> std::io::Result<String> {
        let mut file = std::fs::File::open(log_file())?;
        let end = file.metadata()?.len();
        file.seek(SeekFrom::Start(end.saturating_sub(4096)))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    let words = read().unwrap_or_default();
    let lines: Vec<&str> = words.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    match lines.len() {
        0 => String::new(),
        n => format!("; its own log says: {}", lines[n.saturating_sub(6)..].join(" | ")),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ngx::Map;
    use super::*;

    /// Through the same table and the same calls as NVIDIA's block.
    #[test]
    fn a_block_of_ours_answers_as_the_library_s_does() {
        let mut params = std::ptr::null_mut();
        // SAFETY: a place for the answer; given back below.
        assert!(well(unsafe { allocate(&mut params) }));
        let map = Map(params);
        map.u32(c"DLSSNR.Width", 1920);
        map.f32(c"DLSSNR.Intensity", 0.5);
        map.u32(c"Large", u32::MAX);
        assert_eq!((map.get_u32(c"DLSSNR.Width"), map.get_i32(c"DLSSNR.Width")), (Some(1920), Some(1920)));
        assert_eq!(map.get_u32(c"Large"), Some(u32::MAX));
        assert_eq!(map.get_i32(c"CompactNR.Running"), None);
        let (mut number, mut place) = (0f32, 1usize);
        // SAFETY: a live block, texts with an end, places for the answers.
        unsafe {
            assert!(well(get_f32(params, c"DLSSNR.Intensity".as_ptr(), &mut number)) && number == 0.5);
            assert!(well(get_f32(params, c"DLSSNR.Width".as_ptr(), &mut number)) && number == 1920.0);
            assert!(!well(get_pointer(params, c"DLSSNR.Width".as_ptr(), &mut place)) && place == 1, "a number is no place");
            set_pointer(params, c"DLSSNR.Color".as_ptr(), 0x1000);
            assert!(well(get_pointer(params, c"DLSSNR.Color".as_ptr(), &mut place)) && place == 0x1000);
            assert!(!well(get_f32(params, c"DLSSNR.Color".as_ptr(), &mut number)), "a place is no number");
            set_i32(params, c"Below".as_ptr(), -3);
            assert!(well(get_f32(params, c"Below".as_ptr(), &mut number)) && number == -3.0);
            reset(params);
            assert!(!well(get_pointer(params, c"DLSSNR.Color".as_ptr(), &mut place)));
            destroy(params);
        }
    }
}
