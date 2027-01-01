//! The whole of it on the real card, without the game: the model is made and
//! works on a picture as a present gives it one, in every kind of picture.
//!
//! `ENGINEHOOK_TEST_NEURAL`: the folder `nvngx_dlssnr.dll` is in. The pictures
//! before and after are left there as `.ppm`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;

use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3, IDXGIFactory4};
use windows::core::Interface;

use super::*;
use crate::device::{AdapterRequest, DeviceRequirements};
use crate::fence::Submit;
use crate::frame::FrameHost;
use crate::queue::DirectQueue;

const SIZE: [u32; 2] = [1920, 1080];
static CASE: AtomicUsize = AtomicUsize::new(0);
/// Name, the menu's numbers (all, structure, tone, colour, size), and HDR.
const CASES: [(&str, options::Look, bool); 5] = [
    ("full", options::FULL, false),
    ("half-size", [100, 100, 100, 100, 50, 2, 100, 1], false),
    ("no-colour", [100, 100, 100, 0, 100, 2, 100, 1], false),
    ("hdr", options::FULL, true),
    ("nothing", [0, 100, 100, 100, 100, 2, 100, 1], false),
];

fn buffer(device: &ID3D12Device, bytes: u64, kind: D3D12_HEAP_TYPE, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
    let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut made = None;
    // SAFETY: complete descriptions.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }.unwrap();
    made.unwrap()
}

/// Copies between a texture at home and a buffer with its rows 256 bytes apart.
fn copy(list: &ID3D12GraphicsCommandList7, texture: &ID3D12Resource, buffer: &ID3D12Resource, format: DXGI_FORMAT, size: [u32; 2], up: bool) {
    // SAFETY: borrows the descriptions never release.
    let borrowed = |of: &ID3D12Resource| ManuallyDrop::new(Some(unsafe { ID3D12Resource::from_raw(of.as_raw()) }));
    let image = D3D12_TEXTURE_COPY_LOCATION { pResource: borrowed(texture), Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 } };
    let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT { Offset: 0, Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: size[0], Height: size[1], Depth: 1, RowPitch: size[0] * 4 } };
    let bytes = D3D12_TEXTURE_COPY_LOCATION { pResource: borrowed(buffer), Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: footprint } };
    // SAFETY: a recording list and live resources; `COMMON` may be copied from and to.
    unsafe { if up { list.CopyTextureRegion(&image, 0, 0, 0, &bytes, None) } else { list.CopyTextureRegion(&bytes, 0, 0, 0, &image, None) } }
}

fn texels(buffer: &ID3D12Resource) -> &mut [u32] {
    let mut at = std::ptr::null_mut();
    // SAFETY: a buffer the CPU may use, mapped until it goes.
    unsafe {
        buffer.Map(0, None, Some(&mut at)).unwrap();
        std::slice::from_raw_parts_mut(at.cast(), (SIZE[0] * SIZE[1]) as usize)
    }
}

/// Ground, sky, a wall with soft light, and things on it: something to work on.
fn scene(x: u32, y: u32) -> [f32; 3] {
    let (u, v) = (x as f32 / SIZE[0] as f32, y as f32 / SIZE[1] as f32);
    let noise = ((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177) >> 24) as f32 / 255.0 * 0.04;
    let round = ((u - 0.5) * 1.78).hypot(v - 0.45);
    let c = match (round, v) {
        (r, _) if r < 0.2 => { let light = (1.0 - ((u - 0.45) * 1.78).hypot(v - 0.38) * 3.0).clamp(0.15, 1.0); [0.85 * light, 0.62 * light, 0.5 * light] }
        (_, v) if v > 0.72 => [0.25 + 0.1 * v, 0.24 + 0.08 * v, 0.22],
        _ => [0.3 + 0.3 * v, 0.45 + 0.2 * v, 0.7 - 0.1 * v],
    };
    c.map(|c| (c + noise).clamp(0.0, 1.0))
}

fn packed([r, g, b]: [f32; 3], ten: bool) -> u32 {
    match ten {
        // (As PQ these are the middle of the range.)
        true => [r, g, b].iter().rev().fold(3, |all, c| all << 10 | (c * 560.0) as u32),
        false => [r, g, b].iter().rev().fold(255, |all, c| all << 8 | (c * 255.0) as u32),
    }
}

fn three(texel: u32, ten: bool) -> [f32; 3] {
    [0, 1, 2].map(|i| if ten { (texel >> (10 * i) & 1023) as f32 / 560.0 } else { (texel >> (8 * i) & 255) as f32 / 255.0 })
}

fn save(file: &Path, texels: &[u32], ten: bool) {
    let mut bytes = format!("P6\n{} {}\n255\n", SIZE[0], SIZE[1]).into_bytes();
    bytes.extend(texels.iter().flat_map(|&t| three(t, ten).map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8)));
    std::fs::write(file, bytes).unwrap();
}

#[test]
#[ignore = "needs the model's file and its card"]
fn the_model_works_on_the_card() {
    let folder = PathBuf::from(std::env::var_os("ENGINEHOOK_TEST_NEURAL").expect("the folder of the file"));
    set_choice(Choice { on: || true, switch: || true, look: || CASES[CASE.load(Relaxed)].1 });
    let open = crate::device::open(AdapterRequest::Default, DeviceRequirements::NATIVE).expect("the card");
    let device = open.device();
    let direct = Arc::new(DirectQueue::create(device).unwrap());
    let timeline = FrameHost::new(device, &direct).unwrap().timeline();
    let began = Instant::now();
    ngx::prepare_from(device, || vec![folder.clone()]);
    eprintln!("an engine of its own: {}; {:?} after {:.0?}", ngx::is_own(), ngx::neural(), began.elapsed());
    ngx::neural().unwrap();
    let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
    let bytes = u64::from(SIZE[0] * SIZE[1] * 4);
    // (Nothing moves and nothing is near: both are all noughts.)
    let still = |format: DXGI_FORMAT| {
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: SIZE[0].into(), Height: SIZE[1], DepthOrArraySize: 1, MipLevels: 1, Format: format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: complete descriptions.
        unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, read, None, &mut made) }.unwrap();
        made.unwrap()
    };
    let (depth, motion) = (still(DXGI_FORMAT_R32_FLOAT), still(DXGI_FORMAT_R16G16_FLOAT));
    let back = buffer(device, bytes, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
    let source = buffer(device, bytes, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
    for (case, (name, _, hdr)) in CASES.into_iter().enumerate() {
        CASE.store(case, Relaxed);
        let format = if hdr { DXGI_FORMAT_R10G10B10A2_UNORM } else { DXGI_FORMAT_R8G8B8A8_UNORM };
        let picture = texture(device, SIZE, format, false).unwrap();
        for (i, texel) in texels(&source).iter_mut().enumerate() {
            *texel = packed(scene(i as u32 % SIZE[0], i as u32 / SIZE[0]), hdr);
        }
        // SAFETY: lists of this test, each waited for before its own goes.
        let run = |record: &mut dyn FnMut(&ID3D12GraphicsCommandList7)| unsafe {
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList7 = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            record(&list);
            list.Close().unwrap();
            let list: ID3D12CommandList = list.cast().unwrap();
            let value = timeline.submit(&Submit::Lists(&[Some(list)]), &mut |_| {}).unwrap();
            timeline.wait_for(value, 30_000).unwrap();
            allocator
        };
        run(&mut |list| copy(list, &picture, &source, format, SIZE, true));
        let mut times = Vec::new();
        for frame in 0..40 {
            let inputs = Inputs::of_a_test(depth.clone(), motion.clone(), SIZE, SIZE, frame == 0);
            let mut keeps = Vec::new();
            let began = Instant::now();
            run(&mut |list| {
                // SAFETY: an open list on its way to this timeline next; the
                // picture is at home and lives on.
                let out = unsafe { over(device, list, &*timeline, &picture, hdr.then_some(200.0), Some(&inputs), &mut keeps) };
                assert_eq!(stands(), Stands::Works, "{name}: refused{}", own::its_words());
                let (out, seen) = out.expect("a picture");
                assert_eq!(seen, format);
                copy(list, &out, &back, format, SIZE, false);
            });
            times.push(began.elapsed());
        }
        let first = times[0];
        times.drain(..10);
        times.sort();
        let (before, after) = (texels(&source), texels(&back));
        let mut changed = 0.0;
        for (a, b) in before.iter().zip(&*after) {
            let (a, b) = (three(*a, hdr), three(*b, hdr));
            changed += a.iter().zip(b).map(|(a, b)| f64::from((a - b).abs())).sum::<f64>() / 3.0;
        }
        changed /= before.len() as f64;
        eprintln!("{name}: first {first:.1?}, then {:.2?} a picture with the copy and the wait; mean change {:.2} %", times[times.len() / 2], changed * 100.0);
        save(&folder.join(format!("{name}-before.ppm")), before, hdr);
        save(&folder.join(format!("{name}-after.ppm")), after, hdr);
        match name {
            "nothing" => assert!(changed < 0.005, "nothing was asked for"),
            _ => assert!(changed > 0.0005 && changed < 0.25, "{name}: {changed}"),
        }
        // SAFETY: a plain question.
        unsafe { device.GetDeviceRemovedReason() }.expect("the device is still there");
    }
    moving(device, &*timeline, &folder, &source, &back);
}

/// Minutes on end as in a game: frames on their way one behind the other, the
/// game's own work beside the model, motion that is no number or far too large,
/// cuts, and the switch every ten seconds. What the card's memory holds is said
/// after each. `ENGINEHOOK_TEST_MINUTES` (4).
#[test]
#[ignore = "needs the model's file and its card, for minutes"]
fn the_model_works_for_minutes_on_the_card() {
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    let folder = PathBuf::from(std::env::var_os("ENGINEHOOK_TEST_NEURAL").expect("the folder of the file"));
    let minutes: f32 = std::env::var("ENGINEHOOK_TEST_MINUTES").ok().and_then(|text| text.parse().ok()).unwrap_or(4.0);
    set_choice(Choice { on: || ON.load(Relaxed), switch: || true, look: || options::FULL });
    let open = crate::device::open(AdapterRequest::Default, DeviceRequirements::NATIVE).expect("the card");
    let device = open.device();
    let direct = Arc::new(DirectQueue::create(device).unwrap());
    let timeline = FrameHost::new(device, &direct).unwrap().timeline();
    ngx::prepare_from(device, || vec![folder.clone()]);
    ngx::neural().unwrap();
    // SAFETY: plain questions about the card this device is of.
    let adapter: IDXGIAdapter3 = unsafe { CreateDXGIFactory1::<IDXGIFactory4>().unwrap().EnumAdapterByLuid(device.GetAdapterLuid()).unwrap() };
    let held = || {
        let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        // SAFETY: as above.
        unsafe { adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info) }.unwrap();
        info.CurrentUsage >> 20
    };
    let wide = std::fs::read(folder.join("picture.rgb")).expect("picture.rgb");
    let render = [1280, 720];
    let format = DXGI_FORMAT_R8G8B8A8_UNORM;
    let source = buffer(device, u64::from(SIZE[0] * SIZE[1] * 4), D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
    let run = |record: &mut dyn FnMut(&ID3D12GraphicsCommandList7)| {
        // SAFETY: a list of this test; its allocator lives until it has run.
        unsafe {
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList7 = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            record(&list);
            list.Close().unwrap();
            let value = timeline.submit(&Submit::Lists(&[Some(list.cast().unwrap())]), &mut |_| {}).unwrap();
            (value, allocator, list)
        }
    };
    // Sixteen pictures of a walk, and sixteen motions: most right, some broken.
    let mut pictures = Vec::new();
    for at in 0..16u32 {
        for (i, texel) in texels(&source).iter_mut().enumerate() {
            let (x, y) = (i as u32 % SIZE[0] + STEP[0] * at, i as u32 / SIZE[0] + STEP[1] * at);
            let from = ((y * WIDE[0] + x) * 3) as usize;
            *texel = u32::from_le_bytes([wide[from], wide[from + 1], wide[from + 2], 255]);
        }
        let picture = texture(device, SIZE, format, false).unwrap();
        timeline.wait_for(run(&mut |list| copy(list, &picture, &source, format, SIZE, true)).0, 30_000).unwrap();
        let motion = texture(device, render, DXGI_FORMAT_R16G16_FLOAT, false).unwrap();
        // (Halves: no number, without end, the largest, and what fits the walk.)
        let odd = [0x7E00u32, 0x7C00, 0xFC00, 0x7BFF, 0xFBFF];
        let right = u32::from(half(STEP[0] as f32 * render[0] as f32 / SIZE[0] as f32)) | u32::from(half(STEP[1] as f32 * render[1] as f32 / SIZE[1] as f32)) << 16;
        for (i, texel) in texels(&source).iter_mut().take((render[0] * render[1]) as usize).enumerate() {
            let broken = odd[(i / 7 + at as usize) % odd.len()];
            *texel = if at % 4 == 3 && i % 1000 < 90 { broken | broken << 16 } else { right };
        }
        timeline.wait_for(run(&mut |list| copy(list, &motion, &source, DXGI_FORMAT_R16G16_FLOAT, render, true)).0, 30_000).unwrap();
        pictures.push((picture, motion));
    }
    let depth = texture(device, render, DXGI_FORMAT_R32_FLOAT, false).unwrap();
    let beside = [texture(device, [3840, 2160], format, false).unwrap(), texture(device, [3840, 2160], format, false).unwrap()];
    let began = Instant::now();
    let (mut way, mut frames, mut since, mut memory) = (std::collections::VecDeque::new(), 0u32, Instant::now(), vec![held()]);
    while began.elapsed().as_secs_f32() < minutes * 60.0 {
        let (picture, motion) = &pictures[frames as usize % 16];
        let inputs = Inputs::of_a_test(depth.clone(), motion.clone(), render, SIZE, frames % 16 == 0);
        let mut keeps = Vec::new();
        let on = ON.load(Relaxed);
        let (value, allocator, list) = run(&mut |list| {
            // SAFETY: an open list; both textures are at home and live on.
            unsafe { for _ in 0..8 { list.CopyResource(&beside[0], &beside[1]) } }
            // SAFETY: as in the tests above.
            let out = unsafe { over(device, list, &*timeline, picture, None, Some(&inputs), &mut keeps) };
            if on {
                assert_eq!(stands(), Stands::Works, "picture {frames}, after {:.1?}: refused{}", began.elapsed(), own::its_words());
                keeps.push(Box::new(out.expect("a picture").0));
            }
        });
        way.push_back((value, allocator, list, keeps));
        if way.len() > 3 {
            let (value, ..) = way[0];
            timeline.wait_for(value, 30_000).unwrap();
            way.pop_front();
        }
        frames += 1;
        if since.elapsed().as_secs_f32() > if on { 10.0 } else { 0.5 } {
            if on {
                memory.push(held());
                eprintln!("{:.0?}: {frames} pictures, {} MiB held", began.elapsed(), memory[memory.len() - 1]);
            }
            ON.store(!on, Relaxed);
            since = Instant::now();
        }
    }
    for (value, ..) in &way {
        timeline.wait_for(*value, 30_000).unwrap();
    }
    // SAFETY: a plain question.
    unsafe { device.GetDeviceRemovedReason() }.expect("the device is still there");
    eprintln!("{frames} pictures in {:.0?}; the engine says:{}", began.elapsed(), own::its_words());
    let (first, last) = (memory[1], memory[memory.len() - 1]);
    assert!(last < first + 300, "each switch leaves memory behind: {memory:?} MiB");
}

/// How far the camera goes in a frame, in texels of the picture.
const STEP: [u32; 2] = [12, 4];
/// The larger picture it goes over, `picture.rgb` in the folder.
const WIDE: [u32; 2] = [2560, 1440];

/// The camera goes over a real picture of the game: with the frame's motion
/// told right, nothing of the picture before is left in the model's answer. Told
/// that nothing moves, it leaves trails.
fn moving(device: &ID3D12Device, timeline: &dyn FenceTimeline, folder: &Path, source: &ID3D12Resource, back: &ID3D12Resource) {
    let Ok(wide) = std::fs::read(folder.join("picture.rgb")) else { return eprintln!("no picture.rgb: nothing moves") };
    assert_eq!(wide.len(), (WIDE[0] * WIDE[1] * 3) as usize);
    let format = DXGI_FORMAT_R8G8B8A8_UNORM;
    let depth = texture(device, SIZE, DXGI_FORMAT_R32_FLOAT, false).unwrap();
    let cut = |at: u32| {
        for (i, texel) in texels(source).iter_mut().enumerate() {
            let (x, y) = (i as u32 % SIZE[0] + STEP[0] * at, i as u32 / SIZE[0] + STEP[1] * at);
            let from = ((y * WIDE[0] + x) * 3) as usize;
            *texel = u32::from_le_bytes([wide[from], wide[from + 1], wide[from + 2], 255]);
        }
    };
    let run = |record: &mut dyn FnMut(&ID3D12GraphicsCommandList7)| {
        // SAFETY: a list of this test, waited for before its allocator goes.
        unsafe {
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList7 = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            record(&list);
            list.Close().unwrap();
            let value = timeline.submit(&Submit::Lists(&[Some(list.cast().unwrap())]), &mut |_| {}).unwrap();
            timeline.wait_for(value, 30_000).unwrap();
        }
    };
    // (Name, the case of the menu's numbers, the size the game draws at.)
    for (name, case, render) in [("moving", 0, SIZE), ("moving-upscaled", 0, [1280, 720]), ("moving-half-size", 1, SIZE), ("moving-half-size-upscaled", 1, [1280, 720])] {
        CASE.store(case, Relaxed);
        let motion = texture(device, render, DXGI_FORMAT_R16G16_FLOAT, false).unwrap();
        let mut trails = Vec::new();
        for (how, sign) in [("told right", 1.0f32), ("told nothing", 0.0), ("told the wrong way", -1.0)] {
            let of = |i: usize| half(sign * STEP[i] as f32 * render[i] as f32 / SIZE[i] as f32);
            texels(source).fill(u32::from(of(0)) | u32::from(of(1)) << 16);
            run(&mut |list| copy(list, &motion, source, DXGI_FORMAT_R16G16_FLOAT, render, true));
            let one = |at: u32, reset: bool| -> Vec<u32> {
                cut(at);
                let picture = texture(device, SIZE, format, false).unwrap();
                run(&mut |list| copy(list, &picture, source, format, SIZE, true));
                let inputs = Inputs::of_a_test(depth.clone(), motion.clone(), render, SIZE, reset);
                let mut keeps = Vec::new();
                run(&mut |list| {
                    // SAFETY: as in the test above.
                    let out = unsafe { over(device, list, timeline, &picture, None, Some(&inputs), &mut keeps) };
                    assert_eq!(stands(), Stands::Works, "{name}: refused{}", own::its_words());
                    copy(list, &out.expect("a picture").0, back, format, SIZE, false);
                });
                texels(back).to_vec()
            };
            let mut last = Vec::new();
            for frame in 0..30 {
                last = one(frame, frame == 0);
            }
            let fresh = one(29, true);
            let now = texels(source).to_vec();
            cut(28);
            trails.push(trail(&last, &fresh, texels(source), &now));
            cut(29);
            if sign >= 0.0 {
                save(&folder.join(format!("{name}-{}.ppm", how.replace(' ', "-"))), &last, false);
            }
            if sign == 1.0 {
                save(&folder.join(format!("{name}-before.ppm")), texels(source), false);
                save(&folder.join(format!("{name}-fresh.ppm")), &fresh, false);
            }
            eprintln!("{name}, {how}: {:.3} of the picture before is left", trails[trails.len() - 1]);
        }
        assert!(trails[0] < 0.1 && trails[1] > trails[0] + 0.1, "{name}: the motion is not told right: {trails:?}");
    }
}

/// How much of the picture before is left in `made`: how alike what sets it
/// apart from the picture made afresh and what sets the picture before apart
/// from this one are (1: that is all it is, 0: none of it).
fn trail(made: &[u32], fresh: &[u32], before: &[u32], now: &[u32]) -> f64 {
    let light = |texel: u32| f64::from(three(texel, false).iter().sum::<f32>());
    let pairs: Vec<(f64, f64)> = (0..made.len()).map(|i| (light(made[i]) - light(fresh[i]), light(before[i]) - light(now[i]))).collect();
    let n = pairs.len() as f64;
    let (a, b) = pairs.iter().fold((0.0, 0.0), |(a, b), pair| (a + pair.0 / n, b + pair.1 / n));
    let (ab, aa, bb) = pairs.iter().fold((0.0, 0.0, 0.0), |(ab, aa, bb), pair| (ab + (pair.0 - a) * (pair.1 - b), aa + (pair.0 - a).powi(2), bb + (pair.1 - b).powi(2)));
    ab / (aa * bb).sqrt().max(1e-9)
}

fn half(v: f32) -> u16 {
    if v == 0.0 {
        return 0;
    }
    let bits = v.abs().to_bits();
    (u16::from(v < 0.0) << 15) | ((((bits >> 23) as i32 - 127 + 15) as u16) << 10) | (bits >> 13 & 0x3FF) as u16
}
