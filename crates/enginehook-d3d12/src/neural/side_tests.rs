//! On the software adapter: the order of the two queues, turn after turn.

use std::sync::Arc;

use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

use super::*;
use crate::frame::FrameHost;
use crate::present::transition;
use crate::queue::DirectQueue;

fn buffer(device: &ID3D12Device, kind: D3D12_HEAP_TYPE, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
    let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: 65536,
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

fn all(buffer: &ID3D12Resource) -> &mut [u32] {
    let mut at = std::ptr::null_mut();
    // SAFETY: a buffer the CPU may use, mapped until it goes.
    unsafe {
        buffer.Map(0, None, Some(&mut at)).unwrap();
        std::slice::from_raw_parts_mut(at.cast(), 16384)
    }
}

/// Given in front, taken on the queue beside, and its answer read behind: what
/// comes out is this turn's own, every turn, and a turn nobody worked in lets
/// the direct queue go on.
#[test]
fn what_runs_beside_runs_between() {
    let device = crate::texture::gpu_detile::tests::create_warp_device();
    let direct = Arc::new(DirectQueue::create(&device).unwrap());
    let timeline = FrameHost::new(&device, &direct).unwrap().timeline();
    let side = Side::new(&device).unwrap();
    let (common, from, to) = (D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST);
    let [shown, given] = [(); 2].map(|()| buffer(&device, D3D12_HEAP_TYPE_DEFAULT, common));
    // SAFETY: lists of this test, used once each; all live until the last wait.
    unsafe {
        let record = |copy: &dyn Fn(&ID3D12GraphicsCommandList7)| {
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList7 = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            copy(&list);
            list.Close().unwrap();
            (allocator, list.cast::<ID3D12CommandList>().unwrap())
        };
        let copy = |list: &ID3D12GraphicsCommandList7, into: &ID3D12Resource, of: &ID3D12Resource| {
            list.ResourceBarrier(&[transition(into, common, to)]);
            list.CopyResource(into, of);
            list.ResourceBarrier(&[transition(into, to, common)]);
        };
        let mut kept = Vec::new();
        for n in 1..=12u32 {
            let source = buffer(&device, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
            all(&source).fill(n);
            let back = buffer(&device, D3D12_HEAP_TYPE_READBACK, to);
            let (front, number) = side.open().unwrap();
            copy(&front, &shown, &source);
            let turn = side.send(number, &*timeline).unwrap();
            let worked = n % 5 != 0;
            if worked {
                let beside = record(&|list| copy(list, &given, &shown));
                side.queue().ExecuteCommandLists(&[Some(beside.1.clone())]);
                kept.push(beside);
            }
            drop(turn);
            let rest = record(&|list| {
                list.ResourceBarrier(&[transition(&given, common, from)]);
                list.CopyResource(&back, &given);
                list.ResourceBarrier(&[transition(&given, from, common)]);
            });
            let last = timeline.submit(&Submit::Lists(&[Some(rest.1.clone())]), &mut |_| {}).unwrap();
            kept.push(rest);
            timeline.wait_for(last, 20_000).unwrap();
            let want = if worked { n } else { n - 1 };
            assert!(all(&back).iter().all(|&v| v == want), "turn {n}");
        }
        device.GetDeviceRemovedReason().unwrap();
    }
}
