//! Where NVIDIA's neural model is looked for. This program brings none.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const NEURAL: &str = "nvngx_dlssnr.dll";
/// Folders beside the program. Streamline's comes first: the library is told of
/// it again, so that the models Streamline has it load are still found.
pub const PLACES: [&str; 2] = [crate::streamline::FOLDER, "dlss"];

/// The folders the library is given. One whose neural model is not validly
/// signed is left out only while another folder has a sound one: by the owner's
/// choice this program does not refuse such a file, for this model alone.
/// NVIDIA's library has a check of its own, which is left as it is.
pub fn folders() -> Vec<PathBuf> {
    let Some(program) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from)) else { return Vec::new() };
    of(&program, |file| match crate::streamline::signature_of(file) {
        Ok(()) => true,
        // Nobody says it is NVIDIA's.
        Err(_) if stands_in(file) => false,
        Err(why) => {
            tracing::warn!("neural rendering: {why}; NVIDIA did not make it as it is, and NVIDIA's driver may refuse it");
            false
        }
    })
}

fn of(program: &Path, signed: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    // Each folder there, and what its model is: none, sound or not.
    let there: Vec<(PathBuf, Option<bool>)> = PLACES
        .iter()
        .map(|place| program.join(place))
        .filter(|folder| folder.is_dir())
        .map(|folder| {
            let file = folder.join(NEURAL);
            let sound = file.is_file().then(|| signed(&file));
            (folder, sound)
        })
        .collect();
    let a_sound_one = there.iter().any(|(_, sound)| *sound == Some(true));
    there.into_iter().filter(|(_, sound)| !(a_sound_one && *sound == Some(false))).map(|(folder, _)| folder).collect()
}

/// Whether the model's file is there to be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    None,
    Unsigned,
    Sound,
}

pub fn state() -> State {
    let Some(program) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from)) else { return State::None };
    state_of(&program, crate::streamline::signed)
}

fn state_of(program: &Path, signed: impl Fn(&Path) -> bool) -> State {
    let there: Vec<PathBuf> = PLACES.iter().map(|place| program.join(place).join(NEURAL)).filter(|file| file.is_file()).collect();
    match there.iter().any(|file| signed(file)) {
        true => State::Sound,
        false if there.is_empty() => State::None,
        false => State::Unsigned,
    }
}

/// Whether one of `folders` has the model.
pub fn found(folders: &[PathBuf]) -> bool {
    folders.iter().any(|folder| folder.join(NEURAL).is_file())
}

/// The model's file in `folders` that is an engine of its own ([`super::own`]), if one is.
pub fn stand_in(folders: &[PathBuf]) -> Option<PathBuf> {
    folders.iter().map(|folder| folder.join(NEURAL)).find(|file| stands_in(file))
}

/// What the engines that stand in for NVIDIA's file have, and NVIDIA's file has not.
const ITS_OWN: [&[u8]; 2] = [b"NVSDK_NGX_D3D12_GetNRControls", b"NVSDK_NGX_D3D12_SetNRControls"];

/// Whether `file` says of itself that it is an engine of its own. It is read,
/// not loaded.
fn stands_in(file: &Path) -> bool {
    let names = std::fs::File::open(file).ok().and_then(|mut file| exports(&mut file));
    names.is_some_and(|names| ITS_OWN.iter().all(|own| names.iter().any(|name| name == own)))
}

/// The names a 64-bit library gives out.
fn exports(file: &mut (impl Read + Seek)) -> Option<Vec<Vec<u8>>> {
    let mut read = |at: u64, bytes: usize| -> Option<Vec<u8>> {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut out = Vec::new();
        file.by_ref().take(bytes as u64).read_to_end(&mut out).ok()?;
        Some(out)
    };
    let u16_at = |bytes: &[u8], at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |bytes: &[u8], at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let head = read(0, 0x40)?;
    let new = u64::from(u32_at(&head, 0x3C).filter(|_| head.starts_with(b"MZ"))?);
    let header = read(new, 24 + 120)?;
    if !header.starts_with(b"PE\0\0") || u16_at(&header, 24)? != 0x20B {
        return None;
    }
    let (sections, optional) = (u16_at(&header, 6)?, u16_at(&header, 20)?);
    let table = read(new + 24 + u64::from(optional), usize::from(sections) * 40)?;
    // Where in the file an address of the loaded library is.
    let place = |address: u32| {
        table.chunks_exact(40).find_map(|section| {
            let (start, bytes, from) = (u32_at(section, 12)?, u32_at(section, 16)?, u32_at(section, 20)?);
            let inside = address.checked_sub(start).filter(|inside| *inside < bytes)?;
            Some(u64::from(from) + u64::from(inside))
        })
    };
    let directory = read(place(u32_at(&header, 24 + 112)?)?, 40)?;
    let (count, names) = (u32_at(&directory, 24)?.min(4096), u32_at(&directory, 32)?);
    let addresses = read(place(names)?, count as usize * 4)?;
    let name = |address: &[u8]| {
        let text = read(place(u32_at(address, 0)?)?, 128)?;
        Some(text.split(|byte| *byte == 0).next()?.to_vec())
    };
    Some(addresses.chunks_exact(4).filter_map(name).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A system library is read right; neither it nor a file that is none is
    /// taken for an engine.
    #[test]
    fn only_a_file_with_names_of_its_own_stands_in() {
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32");
        let names = exports(&mut std::fs::File::open(system.join("version.dll")).unwrap()).unwrap();
        assert!(names.iter().any(|name| name == b"GetFileVersionInfoW"));
        assert!(!stands_in(&system.join("version.dll")));
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join(NEURAL);
        for bytes in [&b""[..], b"MZ", &[b'M'; 4096]] {
            std::fs::write(&file, bytes).unwrap();
            assert!(!stands_in(&file));
        }
        assert_eq!(stand_in(&[root.path().to_path_buf()]), None);
    }

    #[test]
    fn the_menu_is_told_whether_the_file_is_there_and_sound() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(state_of(root.path(), |_| true), State::None);
        let second = root.path().join(PLACES[1]);
        std::fs::create_dir_all(&second).unwrap();
        std::fs::write(second.join(NEURAL), b"x").unwrap();
        assert_eq!(state_of(root.path(), |_| true), State::Sound);
        assert_eq!(state_of(root.path(), |_| false), State::Unsigned);
    }

    #[test]
    fn an_unsigned_model_is_taken_only_without_a_sound_one() {
        let root = tempfile::tempdir().unwrap();
        let [first, second] = PLACES.map(|place| root.path().join(place));
        assert!(of(root.path(), |_| true).is_empty());
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        assert!(!found(&of(root.path(), |_| true)));
        std::fs::write(first.join(NEURAL), b"x").unwrap();
        assert_eq!(of(root.path(), |_| false), [first.clone(), second.clone()]);
        assert!(found(&of(root.path(), |_| false)));
        std::fs::write(second.join(NEURAL), b"x").unwrap();
        assert_eq!(of(root.path(), |file| file.starts_with(&second)), [second.clone()]);
        assert_eq!(of(root.path(), |_| true), [first, second]);
    }
}
