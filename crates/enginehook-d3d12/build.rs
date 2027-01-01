//! Compiles the backend's own shaders (`shaders/*.hlsl`) and hashes the sources
//! the players' stores are kept under. A compile error fails the build by name.
//! The title's shaders are none of these.
//!
//! Before that it gets the libraries of `build_vendor.rs`, the compiler
//! `dxc.exe` among them, when `vendor/` does not have them.

/// The pinned `dxc.exe`.
#[path = "build_dxc.rs"]
mod compiler;

/// The Microsoft, AMD and NVIDIA libraries, and their download.
#[path = "build_vendor.rs"]
mod vendor;

/// Where the tests find the files kept outside the repository.
#[path = "../enginehook-cache/build_workspace.rs"]
mod workspace;

/// The source text without comments and layout, and its hash.
#[path = "../enginehook-cache/build_strip.rs"]
mod strip;

use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_dxc.rs");
    println!("cargo:rerun-if-changed=../enginehook-cache/build_workspace.rs");
    println!("cargo:rerun-if-changed=build_vendor.rs");
    if let Err(error) = libraries() {
        println!("cargo::error={}", error.replace(['\r', '\n'], " "));
        return;
    }
    source_hashes(&manifest);
    workspace::directstorage();
    // These two fail their tests by name when absent (never ignored).
    workspace::export("AGILITY_TEST_DIR", "vendor/agility-sdk/pkg/build/native/bin/x64", &["D3D12Core.dll"]);
    // The AGS runtime the tests' AMD devices are made with (the product
    // loads it from its own directory, where the app's build script copies it).
    workspace::ags();
    workspace::export("TITLE_TEST_DIR", "game/title", &["game_scarlett_master.exe", "XboxBvhBuilder.dll"]);
    // The capture build edits finished DXIL as text (`src/measure/capture/dxc.rs`).
    if std::env::var_os("CARGO_FEATURE_SHADER_CAPTURE").is_some() {
        workspace::export("DXC_DIR", "vendor/dxc/pkg/build/native/bin/x64", &["dxcompiler.dll"]);
    }
    let dxc = workspace::vendor().join("dxc/pkg/build/native/bin/x64/dxc.exe");
    own_shaders(&dxc, &manifest, &out_dir).unwrap_or_else(|error| panic!("{error}"));
}

/// Has every library this build needs in `vendor/`, and tells the app's build
/// script (`DEP_ENGINEHOOK_VENDOR_BESIDE`, through `links` in Cargo.toml) which
/// files go beside the exe: `<source>|<path beside the exe>`, joined by `;`.
fn libraries() -> Result<(), String> {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return Err("EngineHook is a Windows program: it is built for x86_64-pc-windows-msvc only. \
                    On Linux: cargo xwin build --release --target x86_64-pc-windows-msvc (docs/building.md)"
            .into());
    }
    let folder = workspace::vendor();
    let mut beside = Vec::new();
    let mut place = |library: &vendor::Library| {
        for file in library.files {
            let source = folder.join(library.folder).join(file.path);
            println!("cargo:rerun-if-changed={}", source.display());
            beside.extend(file.beside.map(|path| format!("{}|{path}", source.display())));
        }
    };
    for library in vendor::LIBRARIES {
        let wanted = |feature: &str| std::env::var_os(format!("CARGO_FEATURE_{}", feature.to_uppercase().replace('-', "_"))).is_some();
        if !library.feature.is_none_or(wanted) {
            continue;
        }
        vendor::provide(library, &folder)?;
        place(library);
    }
    // One in the checkout's folder `dlss5` is placed by the app's build script.
    let own = Path::new("../../dlss5");
    println!("cargo:rerun-if-changed={}", own.display());
    if !own.join("nvngx_dlssnr.dll").is_file() {
        match vendor::provide(&vendor::DLSS5, &folder) {
            Ok(_) => place(&vendor::DLSS5),
            Err(why) => println!(
                "cargo::warning=built without DLSS 5: {}. Put nvngx_dlssnr.dll into the folder dlss5 and build again to have it",
                why.replace(['\r', '\n'], " ")
            ),
        }
    }
    println!("cargo::metadata=BESIDE={}", beside.join(";"));
    Ok(())
}

/// Sources that make to the byte what an earlier text of them made, each with
/// the identity of that text: the hash of the sources now, the earlier one where
/// the card goes through AGS, the earlier one elsewhere. The players' stores are
/// kept under the earlier one, and a new one would have every PC make again what
/// it has. The three programs of 3.2, one per maker, became one: their two
/// identities differ because the text for AGS was left out of the other two.
///
/// A row says nothing of any other text: with the next change of its sources the
/// hash is another one, the row no longer holds, and it can go. What a row states
/// is held by `the_host_signatures_are_those_of_3_2` (`make/tests/derived_root.rs`)
/// and `the_translator_is_told_what_3_2_told_it` (`stage/tests/translator.rs`).
const SAME_OUTPUT: [[&str; 3]; 3] = [
    // `stage/translator.rs` asks the card's facts where it read constants.
    ["d6a67e6443ec5af603a3ef16a99226d7", "9d739e946f80589656a901a1e33f55ef", "9d739e946f80589656a901a1e33f55ef"],
    // The same of our own translator, against our builds of 3.2, which were for
    // NVIDIA's cards alone (`gpu_build::stores`). What 3.4 changed in it is where the
    // points of a hit triangle are read: 31 of the game's ray tracing programs for
    // three drivers, and 18 of them asked for such points, came out byte by byte alike.
    ["e2daa02b51f75ba73e6eac549d3d96b6", "e2daa02b51f75ba73e6eac549d3d96b6", "5c043de7dbbe17381c7833937001cd3d"],
    // The root signatures' derivation, likewise.
    ["1b308b5b81141aac90d343a0e167f1bd", "e9db953de73575bd6779d03f7b65be14", "3334273bd0591540670575a421619375"],
];

/// Exports the identity of the sources hashed into `state` as `variable`, and
/// the one for the cards that go through AGS as `variable` with `_AGS`.
fn export_identity(variable: &str, state: [u64; 2]) {
    let now = format!("{:016x}{:016x}", state[0], state[1]);
    let [_, ags, others] = SAME_OUTPUT.into_iter().find(|row| row[0] == now).unwrap_or([&now; 3]);
    println!("cargo:rustc-env={variable}={others}");
    println!("cargo:rustc-env={variable}_AGS={ags}");
}

/// The code identities the caches are kept under (`src/pipeline/prepare/disk.rs`,
/// `src/pipeline/prepare/precreate/derive.rs`): one environment variable per group of
/// sources, the hash of their stripped text ([`export_identity`]). Hashed here, not embedded with
/// `include_bytes!`: a comment edit then clears nothing, and no source text
/// is in the product binary.
fn source_hashes(manifest: &Path) {
    println!("cargo:rerun-if-changed=../enginehook-cache/build_strip.rs");
    let groups: [(&str, &[&str]); 3] = [
        ("ENGINEHOOK_STAGES_SOURCE_HASH", &["stage/stage_store.rs"]),
        (
            "ENGINEHOOK_ROOT_SOURCE_HASH",
            &["make/derived_root.rs", "make/root_layout.rs", "make/table_cbv_param.rs", "variant/mask_param.rs", "variant/mesh_limit_param.rs"],
        ),
        (
            "ENGINEHOOK_DERIVE_SOURCE_HASH",
            &["prepare/precreate/derive.rs", "prepare/precompile/derive.rs", "variant/masked.rs", "variant/limited.rs"],
        ),
    ];
    for (variable, files) in groups {
        let mut state = strip::FNV_START;
        for file in files {
            let path = manifest.join("src/pipeline").join(file);
            println!("cargo:rerun-if-changed={}", path.display());
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("source-hash: {}: {e}", path.display()));
            strip::add_source(&mut state, file, &text);
        }
        export_identity(variable, state);
    }
    // The translator. What `enginehook-shader-tuning` does to single programs is
    // that crate's own to digest (`src/pipeline/stage/own_rows.rs`).
    let crates = manifest.parent().expect("the folder of the crates");
    let translator = crates.join("enginehook-decompiler");
    let mut files = vec![manifest.join("src/pipeline/stage/translator.rs"), translator.join("Cargo.toml")];
    library_sources(&translator.join("src"), &mut files);
    println!("cargo:rerun-if-changed={}", translator.join("src").display());
    files.sort();
    let mut state = strip::FNV_START;
    for path in files {
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("source-hash: {}: {e}", path.display()));
        // Never the whole path: the same sources are the same translator in every checkout.
        let name = path.strip_prefix(crates).expect("a source of the crates").to_string_lossy().replace('\\', "/");
        strip::add_source(&mut state, &name, &text);
    }
    export_identity("ENGINEHOOK_TRANSLATOR_SOURCE_HASH", state);
}

/// The Rust files under `dir` that the library is made of: not its tests, not
/// its tool.
fn library_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("source-hash: {}: {e}", dir.display())).flatten() {
        let path = entry.path();
        let stem = path.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
        if stem == "tests" || stem.ends_with("_tests") || stem == "bin" {
            continue;
        }
        if path.is_dir() {
            library_sources(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// The backend's own shaders (`shaders/*.hlsl`), those of the example
/// `view_starts` and that of the structure tests. A root signature the source
/// names stays in the container (`CreateRootSignature` reads it). The program
/// compiles no HLSL while it runs: Wine's compiler is not Microsoft's.
fn own_shaders(dxc: &Path, manifest: &Path, out_dir: &Path) -> Result<(), String> {
    println!("cargo:rerun-if-changed={}", manifest.join("shaders/hdr10.hlsli").display());
    println!("cargo:rerun-if-changed={}", manifest.join("shaders/reno4.hlsli").display());
    println!("cargo:rerun-if-changed={}", manifest.join("shaders/raw_rays.hlsli").display());
    for (source, model, entry, name) in [
        ("shaders/detile.hlsl", "cs_6_0", "main", "detile"),
        ("shaders/frame_inputs.hlsl", "cs_6_0", "main", "frame_inputs"),
        ("shaders/dlss_neural.hlsl", "cs_6_6", "main", "dlss_neural"),
        ("shaders/ray_guides.hlsl", "cs_6_0", "main", "ray_guides"),
        ("shaders/raw_distance.hlsl", "cs_6_0", "main", "raw_distance"),
        ("shaders/raw_words.hlsl", "cs_6_6", "main", "raw_words"),
        ("shaders/raw_energy.hlsl", "cs_6_6", "main", "raw_energy"),
        ("shaders/raw_layers.hlsl", "cs_6_6", "main", "raw_layers"),
        ("shaders/raw_trace.hlsl", "cs_6_6", "main", "raw_trace"),
        ("shaders/raw_trace_drawn.hlsl", "cs_6_6", "main", "raw_trace_drawn"),
        ("shaders/accel_decode.hlsl", "cs_6_0", "cs_positions", "accel_decode_positions"),
        ("shaders/accel_decode.hlsl", "cs_6_0", "cs_indices", "accel_decode_indices"),
        ("shaders/card_probe.hlsl", "cs_6_0", "alu", "card_probe_alu"),
        ("shaders/card_probe.hlsl", "cs_6_0", "read_raw", "card_probe_read_raw"),
        ("shaders/card_probe.hlsl", "cs_6_0", "read_constants", "card_probe_read_constants"),
        ("shaders/compose.hlsl", "vs_6_0", "vs_main", "compose_vertex"),
        ("shaders/compose.hlsl", "ps_6_0", "ps_main", "compose_planes"),
        ("shaders/compose.hlsl", "ps_6_0", "ps_base", "compose_base"),
        ("shaders/compose.hlsl", "ps_6_0", "ps_hdr10", "compose_hdr10"),
        ("shaders/compose.hlsl", "ps_6_0", "ps_base_hdr10", "compose_base_hdr10"),
        ("shaders/compose.hlsl", "ps_6_0", "ps_cover", "compose_cover"),
        ("shaders/overlay_panel.hlsl", "vs_6_0", "vs_main", "overlay_panel_vertex"),
        ("shaders/overlay_panel.hlsl", "ps_6_0", "ps_main", "overlay_panel_pixel"),
        ("shaders/overlay_panel.hlsl", "ps_6_0", "ps_hdr10", "overlay_panel_hdr10"),
        ("shaders/overlay_panel.hlsl", "ps_6_0", "ps_cover", "overlay_panel_cover"),
        ("examples/view_starts.hlsl", "cs_6_6", "read", "view_starts_read"),
        ("examples/view_starts.hlsl", "cs_6_6", "change", "view_starts_change"),
        ("src/acceleration/tests/trace.hlsl", "cs_6_5", "main", "structure_trace"),
    ] {
        let source = manifest.join(source);
        println!("cargo:rerun-if-changed={}", source.display());
        let out = out_dir.join(format!("{name}.dxil"));
        let run = compiler::dxc_command(dxc)
            .args(["-T", model, "-E", entry, "-HV", "2021", "-O3", "-Qstrip_debug", "-Qstrip_reflect", "-Fo"])
            .arg(&out)
            .arg(&source)
            .output()
            .map_err(|e| compiler::cannot_run(dxc, &e))?;
        if !run.status.success() {
            return Err(format!(
                "backend-shader-compile: {} failed:\n{}{}",
                source.display(),
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            ));
        }
    }
    Ok(())
}
