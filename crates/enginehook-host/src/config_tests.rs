use super::*;
use std::ffi::OsString;

/// The configuration of a program in `dir`, started there.
fn load(dir: &Path, env: impl Fn(&str) -> Option<OsString>) -> Result<Config> {
    Config::load_from(dir, Some(dir), env)
}

fn resolve(file: FilePaths, env: impl Fn(&str) -> Option<OsString>) -> Result<Config> {
    let program = std::env::temp_dir().join("enginehook-config-tests");
    Config::resolve(file, None, program.join(layout::CONFIG), &program, env)
}

#[test]
fn default_config_path_cannot_be_a_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("enginehook.toml");
    std::fs::create_dir(&path).unwrap();

    let error = load(tmp.path(), |_| None).unwrap_err().to_string();
    assert!(error.contains("enginehook.toml"), "{error}");
    assert!(error.contains("not a regular file"), "{error}");
}

#[test]
fn explicit_config_path_cannot_be_a_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("custom.toml");
    std::fs::create_dir(&path).unwrap();
    let env = |k: &str| (k == "ENGINEHOOK_CONFIG").then(|| path.clone().into_os_string());

    let error = load(tmp.path(), env)
        .unwrap_err()
        .to_string();
    assert!(error.contains("custom.toml"), "{error}");
    assert!(error.contains("not a regular file"), "{error}");
}

#[test]
fn missing_default_config_is_optional() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = load(tmp.path(), |_| None).unwrap();
    assert!(cfg.source.is_none());
}

#[test]
fn missing_explicit_config_does_not_fall_back_to_default() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("custom.toml");
    let default = tmp.path().join("enginehook.toml");
    std::fs::write(&default, "[paths]\n").unwrap();
    let env = |k: &str| (k == "ENGINEHOOK_CONFIG").then(|| path.clone().into_os_string());

    let error = load(tmp.path(), env).unwrap_err().to_string();
    assert!(
        error.contains("ENGINEHOOK_CONFIG") && error.contains("custom.toml"),
        "{error}"
    );
    assert!(error.contains("does not exist"), "{error}");
}

#[cfg(unix)]
#[test]
fn default_config_can_link_to_a_regular_file() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("enginehook.toml");
    std::fs::write(
        tmp.path().join("shared.toml"),
        "[paths]\ngame_dir = 'my-game'\n",
    )
    .unwrap();
    std::os::unix::fs::symlink("shared.toml", &path).unwrap();

    let cfg = load(tmp.path(), |_| None).unwrap();
    assert_eq!(cfg.source, Some(path));
    assert_eq!(cfg.game_dir, Some(tmp.path().join("my-game")));
}

#[cfg(unix)]
#[test]
fn dangling_default_config_link_is_not_treated_as_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("enginehook.toml");
    std::os::unix::fs::symlink("missing.toml", &path).unwrap();

    let error = load(tmp.path(), |_| None).unwrap_err().to_string();
    assert!(
        error.contains("resolving") && error.contains("enginehook.toml"),
        "{error}"
    );
}

#[test]
fn environment_overrides_file() {
    let file = FilePaths {
        game_dir: Some("from-file".into()),
        game_data_dir: Some("data-from-file".into()),
        ..Default::default()
    };
    let env = |k: &str| (k == "ENGINEHOOK_GAME_DIR").then(|| OsString::from("from-env"));
    let cfg = resolve(file, env).unwrap();
    assert_eq!(cfg.game_dir.unwrap(), std::path::absolute("from-env").unwrap());
    assert_eq!(cfg.game_data_dir, PathBuf::from("data-from-file"));
}

#[test]
fn empty_env_values_are_ignored() {
    let file = FilePaths {
        game_dir: Some("from-file".into()),
        ..Default::default()
    };
    let env = |k: &str| (k == "ENGINEHOOK_GAME_DIR").then(OsString::new);
    let cfg = resolve(file, env).unwrap();
    assert_eq!(cfg.game_dir.unwrap(), PathBuf::from("from-file"));
}

#[test]
fn empty_test_titles_env_is_ignored() {
    let file = FilePaths {
        test_titles: vec!["from-file".into()],
        ..Default::default()
    };
    let env = |k: &str| (k == "ENGINEHOOK_TEST_TITLES").then(OsString::new);
    let cfg = resolve(file, env).unwrap();
    assert_eq!(cfg.test_titles, vec![PathBuf::from("from-file")]);
}

#[test]
fn test_titles_env_splits_paths() {
    let value = std::env::join_paths(["first", "second"]).unwrap();
    let file = FilePaths::default();
    let env = |k: &str| (k == "ENGINEHOOK_TEST_TITLES").then(|| value.clone());
    let cfg = resolve(file, env).unwrap();
    assert_eq!(
        cfg.test_titles,
        vec![PathBuf::from("first"), PathBuf::from("second")]
    );
}

#[test]
fn empty_config_env_is_ignored() {
    let empty = |k: &str| (k == "ENGINEHOOK_CONFIG").then(OsString::new);
    assert_eq!(explicit_config_path(empty), None);
    let set = |k: &str| (k == "ENGINEHOOK_CONFIG").then(|| OsString::from("custom.toml"));
    assert_eq!(
        explicit_config_path(set),
        Some(PathBuf::from("custom.toml"))
    );
}

#[test]
fn example_config_parses() {
    let text = include_str!("../../../enginehook.example.toml");
    let parsed: FileConfig = toml::from_str(text).unwrap();
    assert!(parsed.paths.game_dir.is_some());
}

/// Every key there is has its line in the example: a new one does not compile
/// here, or is missing in what is read.
#[test]
fn the_example_config_shows_every_key() {
    let text = include_str!("../../../enginehook.example.toml");
    let shown = |line: &str| {
        let bare = line.strip_prefix("# ").unwrap_or(line);
        let key = bare.split(" = ").next().unwrap_or("");
        let is_key = bare.contains(" = ") && key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'-');
        if is_key || bare.starts_with('[') { bare.to_owned() } else { String::new() }
    };
    let all: String = text.lines().map(|line| shown(line) + "\n").collect();
    let FileConfig { paths, shaders: FileShaders { savings }, diagnostics } = toml::from_str(&all).unwrap();
    // The name of an earlier version is read, not shown.
    let FilePaths { game_dir, game_data_dir, cache_dir: _, data_dir, test_titles } = paths;
    let FileDiagnostics { gpu_events, gpu_validation } = diagnostics;
    assert!(game_dir.is_some() && game_data_dir.is_some() && data_dir.is_some());
    assert!(!test_titles.is_empty() && !savings.is_empty() && gpu_events && gpu_validation);
}

#[test]
fn game_data_inside_repo_is_refused() {
    let inside = Path::new(env!("CARGO_MANIFEST_DIR")).join("game-data");
    let cfg = Config {
        game_data_dir: inside,
        ..Default::default()
    };
    assert!(cfg.game_data_subdir("x").is_err());
}

#[test]
fn data_inside_repo_is_refused() {
    let inside = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let cfg = Config {
        data_dir: inside,
        ..Default::default()
    };
    assert!(cfg.data_subdir("x").is_err());
}

/// What `enginehook.toml` with `text` under `[paths]` gives.
fn with_paths(dir: &Path, text: &str, env: impl Fn(&str) -> Option<OsString>) -> Result<Config> {
    std::fs::write(dir.join(layout::CONFIG), format!("[paths]\n{text}")).unwrap();
    load(dir, env)
}

#[test]
fn the_earlier_names_of_the_game_data_folder_are_read() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let old = |k: &str| (k == "ENGINEHOOK_CACHE_DIR").then(|| dir.join("env").into_os_string());
    let cfg = with_paths(dir, "cache_dir = 'big'\n", |_| None).unwrap();
    assert_eq!((cfg.game_data_dir, cfg.game_data_from), (dir.join("big"), Chosen::File("cache_dir")));
    let cfg = with_paths(dir, "cache_dir = 'big'\n", old).unwrap();
    assert_eq!((cfg.game_data_dir, cfg.game_data_from), (dir.join("env"), Chosen::Env("ENGINEHOOK_CACHE_DIR")));
    // By its old name, the old default folder is the new default one.
    let cfg = with_paths(dir, "cache_dir = 'data/cache'\n", |_| None).unwrap();
    assert_eq!((cfg.game_data_dir, cfg.game_data_from), (dir.join("data"), Chosen::Default));
}

#[test]
fn both_names_of_the_game_data_folder_are_a_stop() {
    let tmp = tempfile::tempdir().unwrap();
    let error = with_paths(tmp.path(), "cache_dir = 'a'\ngame_data_dir = 'a'\n", |_| None).unwrap_err().to_string();
    assert!(error.contains("both `game_data_dir` and `cache_dir`"), "{error}");
    let error = with_paths(tmp.path(), "", |k| k.ends_with("_DATA_DIR").then(|| "x".into()).filter(|_| k != "ENGINEHOOK_DATA_DIR").or_else(|| (k == "ENGINEHOOK_CACHE_DIR").then(|| "x".into()))).unwrap_err().to_string();
    assert!(error.contains("are both set"), "{error}");
}

#[test]
fn everything_is_beside_the_program_by_default() {
    let tmp = tempfile::tempdir().unwrap();
    let program = tmp.path().join("Engine Hook 空 é");
    std::fs::create_dir_all(&program).unwrap();
    let cfg = Config::load_from(&program, Some(tmp.path()), |_| None).unwrap();
    assert_eq!(cfg.data_dir, program.join("data"));
    assert_eq!(cfg.game_data_dir, program.join("data"));
    assert_eq!(cfg.game(), program.join("game"));
    assert_eq!(cfg.file, program.join("enginehook.toml"));
    assert_eq!([&cfg.data_from, &cfg.game_data_from, &cfg.game_from], [&Chosen::Default; 3]);
}

#[test]
fn a_variable_wins_over_the_file_and_the_file_over_the_default() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("enginehook.toml"), "[paths]\ndata_dir = 'my data'\ngame_data_dir = ''\ngame_dir = '../dump'\n").unwrap();
    let cfg = load(tmp.path(), |_| None).unwrap();
    assert_eq!((cfg.data_dir.clone(), cfg.data_from.clone()), (tmp.path().join("my data"), Chosen::File("data_dir")));
    assert_eq!((cfg.game_data_dir.clone(), cfg.game_data_from.clone()), (cfg.data_dir.clone(), Chosen::Default), "an empty value is not set");
    assert_eq!((cfg.game(), cfg.game_from.clone()), (tmp.path().join("../dump"), Chosen::File("game_dir")));

    let elsewhere = tmp.path().join("elsewhere");
    let env = |k: &str| {
        let name = match k {
            "ENGINEHOOK_HOME" => "home",
            "ENGINEHOOK_GAME_DATA_DIR" => "fast",
            "ENGINEHOOK_GAME_DIR" => "game",
            _ => return None,
        };
        Some(elsewhere.join(name).into_os_string())
    };
    let cfg = load(tmp.path(), env).unwrap();
    assert_eq!((cfg.data_dir, cfg.data_from), (elsewhere.join("home"), Chosen::Env("ENGINEHOOK_HOME")));
    assert_eq!((cfg.game_data_dir, cfg.game_data_from), (elsewhere.join("fast"), Chosen::Env("ENGINEHOOK_GAME_DATA_DIR")));
    assert_eq!((cfg.game_dir, cfg.game_from), (Some(elsewhere.join("game")), Chosen::Env("ENGINEHOOK_GAME_DIR")));
}

#[test]
fn a_settings_file_left_in_the_current_folder_is_a_stop() {
    let tmp = tempfile::tempdir().unwrap();
    let program = tmp.path().join("program");
    std::fs::create_dir_all(&program).unwrap();
    std::fs::write(tmp.path().join("enginehook.toml"), "[paths]\ngame_data_dir = 'big'\n").unwrap();
    let error = Config::load_from(&program, Some(tmp.path()), |_| None).unwrap_err().to_string();
    assert!(error.contains("is not read") && error.contains("ENGINEHOOK_CONFIG"), "{error}");
}

#[test]
fn the_retired_variable_is_a_stop() {
    let tmp = tempfile::tempdir().unwrap();
    let error = load(tmp.path(), |k| (k == "ENGINEHOOK_DATA_DIR").then(|| "x".into())).unwrap_err().to_string();
    assert!(error.contains("ENGINEHOOK_HOME"), "{error}");
}

#[test]
fn a_missing_game_says_what_is_expected_and_where() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = load(tmp.path(), |_| None).unwrap();
    let error = cfg.game_exe().unwrap_err().to_string();
    for part in [layout::GAME_EXE, "game_dir", "complete copy", &tmp.path().join("game").display().to_string()] {
        assert!(error.contains(part), "{part}: {error}");
    }
    std::fs::create_dir(tmp.path().join("game")).unwrap();
    std::fs::write(tmp.path().join("game").join(layout::GAME_EXE), "").unwrap();
    assert_eq!(cfg.game_exe().unwrap(), tmp.path().join("game").join(layout::GAME_EXE));
}

#[test]
fn the_shader_passes_are_read_as_they_are_named() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("enginehook.toml");
    std::fs::write(&path, "[shaders.savings]\nabove = false\nneighbours = true\n").unwrap();
    let read = load(tmp.path(), |_| None).unwrap().shader_savings;
    assert_eq!(read, BTreeMap::from([("above".to_owned(), false), ("neighbours".to_owned(), true)]));
    std::fs::write(&path, "[shaders]\nabove = false\n").unwrap();
    assert!(load(tmp.path(), |_| None).is_err(), "a pass outside its table");
}

#[test]
fn the_gpu_events_are_off_unless_the_file_asks() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("enginehook.toml");
    let read = |text: &str| {
        std::fs::write(&path, text).unwrap();
        load(tmp.path(), |_| None).map(|config| config.gpu_events)
    };
    assert!(!read("").unwrap() && !read("[diagnostics]\n").unwrap());
    assert!(read("[diagnostics]\ngpu_events = true\n").unwrap());
    assert!(read("[diagnostics]\ngpu_event = true\n").is_err(), "a name that is none");
}

#[test]
fn the_gpu_validation_is_off_unless_the_file_asks() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("enginehook.toml");
    let read = |text: &str| {
        std::fs::write(&path, text).unwrap();
        load(tmp.path(), |_| None).map(|config| (config.gpu_events, config.gpu_validation)).unwrap()
    };
    assert_eq!(read("[diagnostics]\n"), (false, false));
    assert_eq!(read("[diagnostics]\ngpu_validation = true\n"), (false, true));
}

/// A program in cargo's `target` keeps its files in `EngineHook-play` beside the
/// source code, which is not there before its first start.
#[test]
fn the_first_choice_makes_the_folder_it_is_kept_in() {
    let tmp = tempfile::tempdir().unwrap();
    let (program, game) = (tmp.path().join("EngineHook-play"), tmp.path().join("gta"));
    std::fs::create_dir(&game).unwrap();
    let cfg = Config::load_from(&program, None, |_| None).unwrap();
    assert!(!program.exists());
    let next = cfg.set_folder_with(file::Folder::Game, Some(&game), |_| None).unwrap();
    assert_eq!(next.game(), game);
    assert_eq!(Config::load_from(&program, None, |_| None).unwrap().game(), game);
}
