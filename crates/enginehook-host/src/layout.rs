//! Every folder and file name EngineHook gives its own files, in one place.
//!
//! ```text
//! EngineHook/            the program's folder
//!   enginehook.exe       and its runtime DLLs
//!   pipelines.list       the pipelines to prepare at a first start; optional
//!   enginehook.toml      optional: other places for the data, the game data or the game
//!   data/                everything the program writes
//!     saves/<title id>/  the title's saves; beside them the achievements
//!     settings/          the game's settings, the launcher's, the keys
//!     assets/            the game's own data in the form this program reads:
//!       textures/        of the `.ttpf` files
//!       world/           what the game's archives stream
//!       shaders/         translated, and the pipelines' records
//!       program/         the title's prepared images
//!       game/            of each file taken out of the game, what only it had
//!     compiled/          for this PC's card and driver:
//!       pipelines/       what was prepared, for which driver
//!       pipeline-lists/  lists of pipelines, of earlier versions and added ones
//!     temp/              the title's `T:`
//!     logs/              logs, crash records, telemetry
//!     benchmark/         results of the benchmark, and its runs' own data folder
//!   game/                the user's own copy of the game, only read
//! ```
//!
//! A program in cargo's `target` keeps all but itself in [`PLAY`], beside the
//! source code ([`crate::policy::play_folder`]).
//!
//! `assets`, `compiled` and `temp` are the game data: `game_data_dir` in the
//! settings file puts them in a folder of their own. Versions before these names kept
//! them in `data/cache/`; the names under "Before" are read to move them once
//! (`apps/enginehook/src/moved.rs`).
//!
//! The settings file in `data/settings/` is named by its own crate
//! (`enginehook_settings::file::FILE_NAME`).

use std::path::{Path, PathBuf};

/// Beside the source code: stands for the program's folder when the program
/// is started from cargo's `target`, which `cargo clean` deletes.
pub const PLAY: &str = "EngineHook-play";
/// In the source code: another name for [`PLAY`], or a path.
pub const PLAY_NAME: &str = "play-folder.txt";
/// The list of pipelines a release brings beside the program, only read.
pub const PIPELINE_LIST: &str = "pipelines.list";
/// The settings file beside the program.
pub const CONFIG: &str = "enginehook.toml";
/// The data folder beside the program.
pub const DATA: &str = "data";
/// The game folder beside the program.
pub const GAME: &str = "game";
/// The title's executable in the game folder.
pub const GAME_EXE: &str = "game_scarlett_master.exe";

/// In the data folder.
pub const SAVES: &str = "saves";
pub const SETTINGS: &str = "settings";
pub const LOGS: &str = "logs";

/// In `saves/<title id>`: the title's persistent local storage (its `X:`)...
pub const LOCAL_STORAGE: &str = "storage";
/// ...and its connected storage (XGameSave), both saves.
pub const CONNECTED_STORAGE: &str = "saves";

/// In the game data folder: the game's data in the form this program reads...
pub const ASSETS: &str = "assets";
/// ...what is made for this PC's card and driver...
pub const COMPILED: &str = "compiled";
/// ...and the title's `T:`.
pub const TEMP: &str = "temp";

/// In `assets`: the two stores of converted files, the translated shaders,
/// the title's prepared images, and what no store has of the original files.
pub const TEXTURES: &str = "textures";
pub const WORLD: &str = "world";
pub const SHADERS: &str = "shaders";
pub const PROGRAM: &str = "program";
pub const RESTS: &str = "game";

/// In `compiled`: what was prepared for the driver, the lists of pipelines of
/// earlier versions and added ones, and the names our driver shader caches had.
pub const PIPELINES: &str = "pipelines";
pub const PIPELINE_LISTS: &str = "pipeline-lists";
pub const DRIVER_NAMES: &str = "driver-cache-names.txt";

/// Before: the folder of the game data in the data folder, and what was in it.
pub const OLD_CACHE: &str = "cache";
pub const OLD_CONVERTED: &str = "enginehook";
pub const OLD_IMAGES: &str = "images";
pub const OLD_TEXTURES: &str = "assets";
pub const OLD_WORLD: &str = "pieces";
pub const OLD_PIPELINE_LISTS: &str = "pso-list";

/// In the data folder: the benchmark's results, and the data folder of its own
/// that each of its runs starts anew.
pub const BENCHMARK: &str = "benchmark";
pub const BENCHMARK_RUN: &str = "run";
pub const BENCHMARK_RESULTS: &str = "results";

/// In the logs.
pub const CRASHES: &str = "crashes.log";
pub const FAILED_STAGES: &str = "failed-stages";
pub const PROBE_STAGES: &str = "probe-stages";

/// The inherited launcher settings, in `settings`.
pub const LAUNCHER_SETTINGS: &str = "enginehook-settings.txt";
/// The keyboard and mouse bindings, in `settings` (`enginehook-keys`, `bindings`).
pub const KEYS: &str = "enginehook-keys.ini";
/// The mods with code of their own that the player allowed, in the data folder.
pub const CODE_MODS: &str = "code-mods.allowed";

/// The achievements, in `saves` beside the titles' folders ([`achievements`]).
pub const ACHIEVEMENTS: &str = "enginehook-achievements.txt";

/// The shaders' folder in the game data folder `root`.
pub fn shaders(root: &Path) -> PathBuf {
    root.join(ASSETS).join(SHADERS)
}

/// What is made for this PC, in the game data folder `root`.
pub fn compiled(root: &Path) -> PathBuf {
    root.join(COMPILED)
}

/// A title's folder name: its id, eight hexadecimal digits.
pub fn title(id: u32) -> String {
    format!("{id:08X}")
}

/// The achievements' file: with the saves, so that who copies those has it too,
/// but in no title's folder, so that no restored save takes one away.
pub fn achievements(data: &Path) -> PathBuf {
    data.join(SAVES).join(ACHIEVEMENTS)
}

/// `saves/<title id>` in the data folder.
pub fn title_saves(data: &Path, id: &str) -> PathBuf {
    data.join(SAVES).join(id)
}
