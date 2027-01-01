//! A queue of our own for a model that runs its own work ([`super::own`]): it
//! cannot be recorded into the list of a present, and its answer belongs to the
//! picture it was asked for. So a present's list is cut in two at that place.
//! What the model needs goes ahead ([`Side::open`], [`Side::send`]); the model
//! works on this queue behind it; the direct queue waits for it before the rest.
//!
//! One fence has two values a turn: the front list is through, the model is.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use super::failed;
use crate::fence::{Aside, FenceTimeline, Submit, block_until};

/// More than the presents that are ever on their way.
const FRONTS: usize = 4;

pub(super) struct Side {
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    fronts: [(ID3D12CommandAllocator, ID3D12GraphicsCommandList7); FRONTS],
    turns: AtomicU64,
}

/// A turn of it: dropped, the model is through, or was never asked.
pub(super) struct Turn<'a> {
    side: &'a Side,
    number: u64,
}

impl Side {
    pub(super) fn new(device: &ID3D12Device) -> Result<Side, String> {
        let what = "a queue of ours";
        // SAFETY: plain creations on a live device.
        unsafe {
            let front = || -> windows::core::Result<(ID3D12CommandAllocator, ID3D12GraphicsCommandList7)> {
                let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
                let list: ID3D12GraphicsCommandList7 = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
                list.Close()?;
                Ok((allocator, list))
            };
            let fronts = [front(), front(), front(), front()];
            let [a, b, c, d] = fronts.map(|front| front.map_err(failed(what)));
            let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
            Ok(Side {
                queue: device.CreateCommandQueue(&desc).map_err(failed(what))?,
                fence: device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(failed(what))?,
                fronts: [a?, b?, c?, d?],
                turns: AtomicU64::new(0),
            })
        }
    }

    pub(super) fn queue(&self) -> &ID3D12CommandQueue {
        &self.queue
    }

    /// The next front list, open. After an error the whole of it is of no more use.
    pub(super) fn open(&self) -> Result<(ID3D12GraphicsCommandList7, u64), String> {
        let number = self.turns.fetch_add(1, Relaxed) + 1;
        let (allocator, list) = &self.fronts[number as usize % FRONTS];
        if let Some(last) = number.checked_sub(FRONTS as u64).filter(|last| *last > 0) {
            block_until(&self.fence, last * 2).map_err(failed("the wait for a list of ours"))?;
        }
        // SAFETY: the list that used it last has run.
        unsafe { allocator.Reset().and_then(|()| list.Reset(allocator, None)) }.map_err(failed("a list of ours"))?;
        Ok((list.clone(), number))
    }

    /// Sends the front list `number` ahead of the present's own. Until the
    /// answer is dropped, this queue may be given work; it runs behind the front
    /// list, and what the direct queue gets next runs behind it.
    pub(super) fn send(&self, number: u64, timeline: &dyn FenceTimeline) -> Result<Turn<'_>, String> {
        let list = &self.fronts[number as usize % FRONTS].1;
        // SAFETY: the open list of this turn.
        unsafe { list.Close() }.map_err(failed("a list of ours"))?;
        let list: ID3D12CommandList = list.cast().map_err(failed("a list of ours"))?;
        let (ahead, done) = (number * 2 - 1, number * 2);
        let refused = |why: crate::Error| format!("the queue does not take it: {why}");
        timeline.submit(&Submit::Lists(&[Some(list)]), &mut |_| {}).map_err(refused)?;
        timeline.submit(&Submit::Aside(Aside { fence: self.fence.clone(), ahead, done }), &mut |_| {}).map_err(refused)?;
        // From here on the direct queue waits for the end of this turn.
        let turn = Turn { side: self, number };
        // SAFETY: a live queue and fence; the card waits.
        unsafe { self.queue.Wait(&self.fence, ahead) }.map_err(failed("a wait of our queue"))?;
        Ok(turn)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let (side, done) = (self.side, self.number * 2);
        // SAFETY: a live queue and fence. The direct queue waits for this value
        // whatever became of the model.
        unsafe {
            if side.queue.Signal(&side.fence, done).is_err() {
                let _ = side.fence.Signal(done);
            }
        }
    }
}

#[cfg(test)]
#[path = "side_tests.rs"]
mod tests;
