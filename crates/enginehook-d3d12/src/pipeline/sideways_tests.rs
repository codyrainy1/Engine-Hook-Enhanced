//! Synthetic address and tuning checks plus a read-only, opt-in translation check.
use super::{ShaderStage, stage::translator};
use enginehook_decompiler::read::{container, stages::Record};
use enginehook_game::sgd5;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "../../../enginehook-decompiler/tests/common/empty.rs"]
mod empty;

/// Synthetic input for the complete reader -> tuning -> writer path.
/// Store Y+1 at word (Y | 65536) + (Y & 65536) of a buffer
/// with an eight-byte stride. No title program or game data is used.
fn overlapping_y_container() -> Vec<u8> {
    let mut blob = empty::empty_compute([0x3b; 16]);
    let record = blob.len() - 4 - 0x200;
    let program: [u32; 11] = [
        0x8805_ff04,
        0x0001_0000, // s_or_b32 s5, s4, 65536
        0x8706_ff04,
        0x0001_0000, // s_and_b32 s6, s4, 65536
        0x8005_0605, // s_add_u32 s5, s5, s6
        0x8f06_8205, // s_lshl_b32 s6, s5, 2
        0x8007_8104, // s_add_u32 s7, s4, 1
        0x7e02_0207, // v_mov_b32 v1, s7
        0xe070_0000,
        0x0600_0100, // buffer_store_dword v1, s[0:3], s6
        0xbf81_0000, // s_endpgm
    ];
    blob.truncate(record + 0x200);
    blob.extend(program.into_iter().flat_map(u32::to_le_bytes));
    let len = blob.len() as u32;
    let mut word =
        |offset: usize, x: u32| blob[offset..offset + 4].copy_from_slice(&x.to_le_bytes());
    word(40, len - 44);
    word(88, len - 92);
    word(record + 0x108, (program.len() * 4) as u32);
    word(record + 0x128, 0x1a0);
    word(record + 0x130, 0x1c0);
    word(record + 0x138, 1);
    word(record + 0x13c, 1);
    word(record + 0x150, 2);
    word(record + 0x154 + 0x24, (4 << 1) | (1 << 8)); // four user words, Y in s4
    for (i, x) in [1, 0, 4, 0, 0].into_iter().enumerate() {
        word(record + 0x1a0 + 4 * i, x);
    }
    for (i, x) in [0x103, 0, 0, 8, 4].into_iter().enumerate() {
        word(record + 0x1c0 + 4 * i, x);
    }
    let native = container::native(&blob).unwrap();
    assert_eq!(native.system_registers().0[1], Some(4));
    let p = enginehook_decompiler::read::clean(&native).unwrap();
    assert!(matches!(
        p.resources[0].shape,
        enginehook_decompiler::clean::Shape::Structured { stride: 8 }
    ));
    blob
}

pub(crate) fn overlapping_y_program() -> std::sync::Arc<[u8]> {
    translator::translate(
        &overlapping_y_container(),
        enginehook_decompiler::engine::Form::Sideways,
    )
    .unwrap()
    .dxil
}

/// A repair that identifies an input by its logical axis must see Y. Swapping
/// before calling the repair used to break the water-column translation.
#[test]
fn a_compute_repair_sees_the_original_y_before_the_axes_change() {
    use enginehook_decompiler::clean::{Clean, Input, Op, Sampler};
    use enginehook_decompiler::effects::Effects;
    use enginehook_decompiler::engine::{self, Form, Request, Samplers};
    use enginehook_decompiler::write::dxil::Writer;

    struct NoSamplers;
    impl Samplers for NoSamplers {
        fn slot(&self, _: &Sampler, _: bool) -> Result<u32, &'static str> {
            Err("unexpected sampler")
        }
    }
    let blob = overlapping_y_container();
    let ran = std::cell::Cell::new(false);
    let repair = |program: &mut Clean| {
        assert!(
            program
                .values
                .iter()
                .any(|v| matches!(v.op, Op::Input(Input::GroupId(1))))
        );
        ran.set(true);
        Ok(())
    };
    let mut request = Request {
        container: &blob,
        card: translator::card(None),
        samplers: &NoSamplers,
        form: Form::Sideways,
        without: Effects::NONE,
        tune: Some(&repair),
    };
    let mut writer = Writer::default();
    let result = engine::translate(&request, &mut writer).unwrap();
    assert!(ran.get());
    // A repair that only inspected the program must still produce the
    // exchanged shader, exactly as the path without a repair does.
    request.tune = None;
    let expected = engine::translate(&request, &mut writer).unwrap();
    assert_eq!(result.dxil, expected.dxil);
    request.form = Form::Plain;
    assert_ne!(
        result.dxil,
        engine::translate(&request, &mut writer).unwrap().dxil
    );
}

/// Run alone. The card description and tuning selection are process-wide.
/// The unified renderer defaults to AMD in tests. Select the NVIDIA compiler
/// settings here before starting any worker. This opens no graphics device.
/// Reads the same title directory as the existing precompile tests.
#[test]
#[ignore = "requires the local title files and shaders.rpf"]
fn sideways_local_compute_shaders() {
    assert!(crate::gpu_build::settle(&crate::gpu_build::NVIDIA));
    let dir = std::path::Path::new(env!("TITLE_TEST_DIR"));
    let asked = crate::pipeline::FINE_HAIR
        .into_iter()
        .chain([crate::pipeline::STEADY_SUN])
        .map(|name| (name.to_owned(), true))
        .collect();
    crate::pipeline::set_shader_savings(&asked).unwrap();
    crate::pipeline::ask_raw_rays(true);
    let mut checked = HashSet::new();
    let mut all = Vec::new();
    for file in ["shaders.rpf", "game_scarlett_master.exe"] {
        let bytes = std::fs::read(dir.join(file)).unwrap();
        let mut add = |v: &[u8]| {
            let Ok(info) = container::native(v) else {
                return;
            };
            if info.stage == Record::Compute && checked.insert(blake3::hash(v)) {
                all.push(v.to_vec());
            }
        };
        if sgd5::is_sgd5(&bytes) {
            for record in sgd5::records(&bytes) {
                if let Some(data) = record.unpack() {
                    add(&data);
                }
            }
        }
        for start in memchr::memmem::find_iter(&bytes, b"DXBC") {
            let tail = &bytes[start..];
            let Some(size) = tail.get(24..28) else {
                continue;
            };
            let Some(data) = tail.get(..u32::from_le_bytes(size.try_into().unwrap()) as usize)
            else {
                continue;
            };
            if crate::dxbc::Container::parse(data).is_some() {
                add(data);
            }
        }
    }
    assert!(!all.is_empty(), "no compute containers found");
    println!("compute containers: {}", all.len());
    let next = AtomicUsize::new(0);
    let changed = AtomicUsize::new(0);
    let failures = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get().min(7)) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(bytes) = all.get(i) else { break };
                    let a =
                        translator::translate(bytes, enginehook_decompiler::engine::Form::Plain);
                    let b =
                        translator::translate(bytes, enginehook_decompiler::engine::Form::Sideways);
                    match (a, b) {
                        (Ok(before), Ok(after)) => {
                            assert_eq!(after.stage, ShaderStage::Compute);
                            assert!(!after.dxil.is_empty());
                            if before.dxil != after.dxil {
                                changed.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        (Err(e), _) => failures.lock().unwrap().push((i, "stock", e.name, e.why)),
                        (_, Err(e)) => failures
                            .lock()
                            .unwrap()
                            .push((i, "sideways", e.name, e.why)),
                    }
                }
            });
        }
    });
    let bad = failures.into_inner().unwrap();
    println!(
        "total={} changed={} errors={}",
        all.len(),
        changed.load(Ordering::Relaxed),
        bad.len()
    );
    let mut reasons = std::collections::BTreeMap::new();
    for (_, mode, key, _) in &bad {
        *reasons.entry((mode, key)).or_insert(0) += 1;
    }
    assert!(
        bad.is_empty(),
        "{} translation failures: {reasons:?}",
        bad.len()
    );
    assert!(changed.load(Ordering::Relaxed) > 0);
}
