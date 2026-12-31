//! The sideways form of a compute pipeline, for a dispatch of more than 65,535
//! groups in y.
//!
//! The title asks for `Dispatch(1, 140_559, 1)`. D3D12 names 65,535 as the most
//! for one axis. A card may take more in x, and the list counts on it
//! (`console/list/refusal.rs`, `MAX_WIDE_GROUPS`); in y an NVIDIA card runs no
//! group at all. So the list records `Dispatch(y, x, z)` with the same program
//! in the form that has x and y of its group exchanged
//! ([`enginehook_decompiler::engine::Form::Sideways`]).
//!
//! Which programs are dispatched so is not known at the create, and nearly none
//! is. So the pipeline is made when a dispatch first asks, on the thread that
//! records it, which waits for it once; what it is made from is kept from the
//! create. It is this run's alone: no store and no list of the next run has it.

use std::sync::OnceLock;

use enginehook_decompiler::engine::Form;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_CACHED_PIPELINE_STATE, D3D12_COMPUTE_PIPELINE_STATE_DESC, D3D12_PIPELINE_STATE_FLAGS, D3D12_SHADER_BYTECODE, ID3D12Device,
    ID3D12PipelineState, ID3D12RootSignature,
};

use super::super::ComputePipelinePlan;
use super::super::stage::translator;

/// The program is not translated in its sideways form.
pub const UNTRANSLATED: &str = "dispatch-sideways-untranslated";
/// The driver makes no pipeline of the sideways form.
pub const NOT_MADE: &str = "dispatch-sideways-pipeline";
/// A host program has no sideways form.
pub const ABSENT: &str = "dispatch-sideways-host-program";

/// What the sideways pipeline of a compute pipeline is made from, and the
/// pipeline once a dispatch asked for it.
pub(crate) struct Sideways {
    container: Box<[u8]>,
    root: ID3D12RootSignature,
    node_mask: u32,
    flags: D3D12_PIPELINE_STATE_FLAGS,
    made: OnceLock<Result<ID3D12PipelineState, &'static str>>,
}

impl Sideways {
    /// `None` for a program that is not the title's.
    pub(crate) fn of(plan: &ComputePipelinePlan<'_>) -> Option<Self> {
        plan.stage.needs_translation().then(|| Self {
            container: plan.stage.bytes.into(),
            root: plan.root_signature.raw().clone(),
            node_mask: plan.node_mask,
            flags: plan.flags,
            made: OnceLock::new(),
        })
    }

    /// The sideways pipeline, made now if this is the first to ask, or the name
    /// of why there is none.
    pub(crate) fn host(&self) -> Result<&ID3D12PipelineState, &'static str> {
        self.made.get_or_init(|| self.make()).as_ref().map_err(|&name| name)
    }

    #[cold]
    fn make(&self) -> Result<ID3D12PipelineState, &'static str> {
        let begun = std::time::Instant::now();
        let stage = translator::translate(&self.container, Form::Sideways).map_err(|stopped| {
            tracing::error!(shape = stopped.name, why = %stopped.why, "pipeline: the sideways form of a compute program is not translated");
            UNTRANSLATED
        })?;
        // Its samplers are in the heap before a list can use them.
        crate::descriptor::immediate::sync();
        let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            // SAFETY: as `Pipeline::build_compute`: the live root signature this
            // holds, copied as a raw pointer for the host call alone.
            pRootSignature: unsafe { std::mem::transmute_copy(&self.root) },
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: stage.dxil.as_ptr().cast(), BytecodeLength: stage.dxil.len() },
            NodeMask: self.node_mask,
            CachedPSO: D3D12_CACHED_PIPELINE_STATE::default(),
            Flags: self.flags,
        };
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: a live device child and a valid out slot; then a create whose
        // bytecode and root signature outlive the call.
        let made = unsafe {
            self.root.GetDevice(&mut device).and_then(|()| match &device {
                Some(device) => device.CreateComputePipelineState::<ID3D12PipelineState>(&desc),
                None => Err(windows::Win32::Foundation::E_POINTER.into()),
            })
        };
        let host = made.map_err(|error| {
            tracing::error!(code = %error.code(), "pipeline: the driver makes no sideways form of a compute program");
            NOT_MADE
        })?;
        tracing::info!(ms = begun.elapsed().as_millis() as u64, bytes = stage.dxil.len(), "pipeline: a compute program is made sideways, for a dispatch wide in y");
        Ok(host)
    }
}
