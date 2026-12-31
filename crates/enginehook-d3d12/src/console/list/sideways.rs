//! A dispatch wide in y, recorded with x and y exchanged.
//!
//! `Dispatch(1, 140_559, 1)` of the title is `Dispatch(140_559, 1, 1)` here,
//! with the bound pipeline's sideways form ([`crate::pipeline::Sideways`]). That
//! one has the same root signature, so the list keeps its arguments, and the
//! pipeline the list held is bound again right after: nothing the list knows of
//! its binds changes.

use windows::Win32::Graphics::Direct3D12::{ID3D12GraphicsCommandList, ID3D12PipelineState};
use windows::core::Interface;

use super::This;
use super::recording::{bound, this_ref};

/// A wide dispatch with no pipeline bound.
const UNBOUND: &str = "dispatch-sideways-no-pipeline";

/// The pipeline the list held, while its sideways form is bound.
pub(super) struct Held<'a> {
    list: &'a ID3D12GraphicsCommandList,
    own: ID3D12PipelineState,
}

/// Binds the sideways form of the pipeline bound on `this`, or names why there
/// is none.
pub(super) fn bind<'a>(this: This, list: &'a ID3D12GraphicsCommandList) -> Result<Held<'a>, &'static str> {
    let object = this_ref(this).and_then(|list| list.draw.bound()).ok_or(UNBOUND)?;
    let held = bound(this).map_or(0, |bound| bound.pipeline_raw()) as *mut std::ffi::c_void;
    // SAFETY: the host pipeline this list was last given, which the engine keeps
    // alive while the list records; a null pointer is `None`.
    let own = unsafe { ID3D12PipelineState::from_raw_borrowed(&held) }.ok_or(UNBOUND)?.clone();
    let host = object.sideways.as_ref().ok_or(crate::pipeline::SIDEWAYS_ABSENT)?.host()?;
    object.bind_host(list, host);
    Ok(Held { list, own })
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        // SAFETY: the open host list and a live pipeline this holds.
        unsafe { self.list.SetPipelineState(&self.own) };
    }
}
