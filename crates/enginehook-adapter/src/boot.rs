//! The two boot entries: they install every EngineHook seam on the loaded image,
//! before the title runs. The boot host calls only
//! these; it knows no seam.
//!
//! Order: [`install_memory`] comes before the preparation (converted files,
//! shaders, pipelines): the CPU heaps first (the arenas the engine asks for at
//! its first allocations), the other boot xmem callers (the streaming CPU heap of a
//! static initializer, the refused streaming physical pages) and
//! the seams that remove the page pool. They need the image alone, so a PC on which
//! the title's code cannot be changed stops at once and not after an hour of
//! work. [`install`] comes after it: the frame cap and the 1 ms timer
//! resolution, the queue-1 worker count, then the device, its staging
//! block, the window hook and the frame-begin clock, then the buffer and texture seams, the descriptor fills and the root-SRV loads. Each module
//! verifies all of its rows before it writes a byte. A refusal is returned
//! to the host, which stops by name: there is no partial port.

use enginehook_contract::refusal::Refusal;
use enginehook_seam::sitetable::ImageIdentity;

/// Ends what [`install`] raised for the process (the timer resolution), logs
/// the run's late frames, ends a frame log that is recording and writes the pipeline disk tier's unsaved part (the
/// pre-create list), so the next preparation has what this run asked for. Called
/// once at the title's end, whether it returns or the host ends it.
pub fn teardown() {
    crate::pacing::restore_timer_resolution();
    crate::mod_files::log_run();
    enginehook_d3d12::present::late::log_run();
    enginehook_d3d12::present::frame_log::finish();
    if let Err(error) = enginehook_d3d12::pipeline::flush_disk_cache() {
        tracing::warn!(?error, "pipeline: disk tier not saved at the title's end");
    }
}

/// The host's game data folder.
static GAME_DATA: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// The folder of the converted files, in the one [`install`] was given.
pub fn assets() -> Option<std::path::PathBuf> {
    GAME_DATA.get().map(|root| root.join(enginehook_host::layout::ASSETS))
}

/// The title image's BLAKE3 (hex) [`install`] was given: the converted-asset
/// cache's identity.
static IMAGE_BLAKE3: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The image identity [`install`] recorded.
pub fn image_blake3() -> Option<&'static str> {
    IMAGE_BLAKE3.get().map(String::as_str)
}

/// Whether this run's trial sets the threads of the switch `name` itself, from
/// the title's own priority (measuring build only).
fn on_trial(name: &str) -> bool {
    #[cfg(feature = "telemetry")]
    if enginehook_telemetry::ab::names(name) {
        tracing::info!("the trial {name} sets the priority of its threads: the title's call is left as it is");
        return true;
    }
    let _ = name;
    false
}

/// Installs the title's memory seams, which read no setting, no file and no
/// device: before the preparation, and before [`install`].
pub fn install_memory(image_base: usize, observed: &ImageIdentity) -> Result<(), Refusal> {
    crate::max_ray_tracing::image(image_base, observed);
    crate::cpu_heaps::install(image_base, observed)?;
    crate::cpu_alloc_sites::install(image_base, observed)?;
    crate::streamed_chunks::install(image_base, observed)?;
    enginehook_d3d12::machine::memory::memory_watch::name_holders(|| {
        let (objects, content, waiting) = crate::streamed_chunks::committed_bytes();
        vec![
            ("title heaps", crate::cpu_heaps::committed_bytes()),
            ("streamed objects", objects),
            ("streamed content the CPU reads", content),
            ("streamed blocks waiting", waiting),
            ("descriptor regions", crate::descriptors::regions::committed_bytes()),
        ]
    });
    enginehook_d3d12::machine::memory::memory_watch::name_room(|| {
        let lines: Vec<String> = [crate::cpu_heaps::room::line(), crate::title_capacity::pools::line(), crate::title_capacity::given_back::line(), crate::light_halves::line()].into_iter().flatten().collect();
        (!lines.is_empty()).then(|| lines.join("; "))
    });
    enginehook_d3d12::machine::memory::ray_tracing_memory::name_waiting(crate::bvh_memory::waiting);
    enginehook_d3d12::machine::memory::ray_tracing_memory::name_sizes(crate::bvh_memory::sizes_line);
    crate::no_pool::install(image_base, observed)
}

/// Installs every other seam, after [`install_memory`]. `image_base` is the mapped title image; `observed`
/// its measured identity; `game_data` the host's game data folder.
pub fn install(image_base: usize, observed: &ImageIdentity, game_data: &std::path::Path) -> Result<(), Refusal> {
    GAME_DATA.set(game_data.to_owned()).map_err(|_| Refusal::new("boot-installed-twice"))?;
    IMAGE_BLAKE3.set(observed.blake3.clone()).map_err(|_| Refusal::new("boot-installed-twice"))?;
    // The settings file was read by the host before this point (defaults
    // when it was not started); the cap and the output size are boot facts.
    let settings = enginehook_settings::hub::settings();
    enginehook_contract::display::choose_client(settings.output_size())?;
    // HDR10 output: the user's setting
    // and the main screen's state in Windows now. The title asks once at
    // start-up and is answered from this; the present lane's chain follows it.
    enginehook_contract::hdr::choose(hdr_output(settings.hdr))?;
    // The RenoDX controls over that picture, live.
    enginehook_d3d12::present::compose::set_look(enginehook_settings::hub::hdr_look);
    // The upscaler: the output stays the client (present 1:1). Under FSR 4
    // the title's own FidelityFX technique renders the scene at the render
    // scale; under "Rockstar" the
    // title's own temporal upscaler at its 2/3.
    // Both can change in game at the title's frame reset, through the same
    // `take`.
    let choice = crate::upscaler::Choice::of_settings(&settings)?;
    tracing::info!(
        upscaler = settings.upscaler.key(),
        percent = settings.render_percent(),
        client = ?enginehook_contract::display::client(),
        output = ?enginehook_contract::display::output(),
        render = ?settings.render_size(),
        fsr4_dll_dir = ?choice.fsr4.as_ref().map(|c| c.dll_dir.display().to_string()),
        "display: engine output and present upscale"
    );
    // The title's samplers are made with the user's anisotropy, when there is one.
    enginehook_d3d12::descriptor::sampler::choose_anisotropy(settings.anisotropy()).map_err(Refusal::new)?;
    // The automatic cap goes by the main monitor, where the window is made.
    enginehook_d3d12::present::monitor::read_main();
    let period_ns = enginehook_settings::hub::frame_period_ns();
    tracing::info!(setting = %settings.fps_cap.key(), ?period_ns, "frame-cap: at the start");
    enginehook_d3d12::present::pacer::set_period_source(crate::streets::frame_period_ns);
    crate::pacing::install(image_base, observed)?;
    crate::frame_start::install(image_base, observed)?;
    crate::frame_marks::install(image_base, observed)?;
    crate::frame_camera::install(image_base, observed);
    enginehook_d3d12::streamline::set_choice(enginehook_d3d12::streamline::Choice {
        generated: enginehook_settings::hub::generated_frames,
        cover: enginehook_settings::hub::sharp_hud,
        reflex: enginehook_settings::hub::reflex,
        rays: enginehook_settings::hub::ray_reconstruction,
    });
    crate::pacing::raise_timer_resolution();
    crate::loading_screens::install(image_base, observed)?;
    crate::output_size::install(image_base, observed)?;
    crate::fsr4::install(image_base, observed)?;
    crate::upscaler::install(image_base, observed, choice)?;
    enginehook_settings::hub::upscaler_runs(&settings);
    // Before the worker count: more queue-1 workers hold more file handles.
    crate::file_handles::install(image_base, observed)?;
    crate::job_workers::install(image_base, observed)?;
    crate::job_wake::install(image_base, observed)?;
    crate::write_back::install(image_base, observed)?;
    crate::batch_list_fill::install(image_base, observed)?;
    // Off unless the settings file turns it on. The
    // measuring build always takes the call, to trace the hand-on.
    if settings.early_submit || cfg!(feature = "telemetry") {
        crate::early_submit::install(image_base, observed, settings.early_submit)?;
    }
    // Reads only: the title's submit ring for the direct queue.
    crate::group_ahead::install(image_base, observed)?;
    // Each on unless the settings file turns it off, or a trial of the
    // measuring build sets it itself.
    let raise = crate::recorder_priority::Raise {
        recorders: settings.recorders_priority && !on_trial("recorders-priority"),
        render: settings.render_priority && !on_trial("render-priority"),
    };
    crate::recorder_priority::install(image_base, observed, raise)?;
    // On; the measuring build takes the call with the move
    // off too, to time the list where it stands.
    if crate::first_list::ON || cfg!(feature = "telemetry") {
        crate::first_list::install(image_base, observed)?;
    }
    // On; the measuring build has a trial of it.
    crate::wide_clear::install(image_base, observed)?;
    crate::pipeline_jobs::install(image_base, observed)?;
    crate::device::install(image_base, observed)?;
    crate::frame_begin::install()?;
    crate::buffer::install(image_base, observed)?;
    crate::bvh_memory::install(image_base, observed)?;
    crate::xdxr::install(image_base, observed)?;
    crate::packed_bvh::install(image_base, observed)?;
    crate::geometry_reads::install(image_base, observed)?;
    crate::texture::install(image_base, observed)?;
    crate::depth_copy::install(image_base, observed)?;
    crate::descriptors::install(image_base, observed)?;
    // Off unless the player asks for it; where a place differs the title keeps its own way.
    // SAFETY: the title's image, of which nothing runs yet.
    unsafe { crate::light_halves::install(image_base, &observed.blake3, settings.max_ray_tracing) };
    crate::title_capacity::install(image_base, observed)?;
    crate::title_pools::install(image_base, observed)?;
    enginehook_d3d12::machine::memory::memory_watch::name_counted(crate::title_pools::marks::sample, crate::title_pools::marks::line);
    crate::root_srv::install(image_base, observed)?;
    crate::dstorage::install(image_base, observed)?;
    crate::pipeline_order::install(image_base, observed)?;
    crate::pipeline_deferred::install(image_base, observed)?;
    crate::interface_requests::install(image_base, observed)?;
    crate::indirect_mesh::install(image_base, observed)?;
    crate::map_instances::install(image_base, observed)?;
    crate::water_queue::install(image_base, observed)?;
    crate::sound_commands::install(image_base, observed)?;
    crate::sound_flags::install(image_base, observed)?;
    #[cfg(target_arch = "x86_64")]
    crate::occlusion_raster::install(image_base, observed)?;
    enginehook_d3d12::measure::gpu_events::set_draw_list(crate::draw_list::index);
    #[cfg(any(feature = "telemetry", feature = "diagnostics"))]
    crate::mesh_bounds::install(image_base, observed)?;
    #[cfg(feature = "telemetry")]
    crate::cull_count::install(image_base, observed)?;
    // On unless the settings file turns it off.
    crate::rt_gather::install(image_base, observed, settings.rt_gather)?;
    #[cfg(feature = "telemetry")]
    crate::effect_placement::install(image_base, observed)?;
    #[cfg(feature = "telemetry")]
    crate::shadow_lights::install(image_base, observed)?;
    #[cfg(feature = "telemetry")]
    crate::image_faults::install(image_base, observed)?;
    #[cfg(feature = "telemetry")]
    crate::record_phases::install(image_base, observed)?;
    #[cfg(feature = "telemetry")]
    crate::title_counts::install(image_base, observed)?;
    #[cfg(feature = "telemetry")]
    crate::thread_roles::install(image_base, observed)?;
    crate::title_settings::install(image_base, observed)?;
    // The distances of grass, ground and surroundings; `title_settings` calls it.
    crate::title_distances::install(image_base, observed)?;
    // How many people and vehicles there are; `title_settings` calls it for a change.
    // The strength of the title's own sharpening; `title_settings` calls it.
    crate::title_sharpening::install(image_base, observed)?;
    // The detail of every streamed texture; its setting is read live.
    crate::texture_detail::install(image_base, observed)?;
    // How many people and cars there are; the rows are read live. A place that is
    // not as expected leaves the game's own numbers.
    crate::streets::choose_sharpness();
    if let Err(refusal) = crate::streets::install(image_base, observed) {
        tracing::warn!(refusal = refusal.name(), "streets: left as the game has them");
    }
    crate::profile_override::install(image_base, observed)?;
    crate::title_controls::install(image_base, observed)?;
    crate::title_graphics_tab::install(image_base, observed)?;
    crate::prompt_icons::install(image_base, observed)?;
    // The key of the title's own first person view; its setting is read live.
    crate::first_person::install(image_base, observed)?;
    // The title's light and trigger effects for a pad, to the pads of the PC.
    crate::pad_effects::install(image_base, observed)?;
    // Without those another change of this start does itself.
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut fixes = settings.fixes;
    // DualSense haptics through the title's PadHaptics mixer group and the
    // controller's USB audio endpoint; off with ENGINEHOOK_DS_HAPTICS=0.
    #[cfg(windows)]
    unsafe {
        crate::feel::install(image_base);
        crate::haptics::install(image_base);
        // The motors in an Xbox pad's triggers, by what the vehicle does.
        crate::impulse::install(image_base);
        crate::shadow_tuning::install(image_base);
        let tree_level = enginehook_settings::knobs::by_key("trees")
            .and_then(|i| settings.title.get(i).copied().flatten())
            .map(f64::from);
        // Only where the player asks for them, by the row or by a variable of their own:
        // they are not for trees alone, and change how everything streamed appears.
        let smoother = settings.speed.value(enginehook_settings::speed::SpeedKnob::SmootherLod) != 0.0;
        let wanted = |names: &[&str]| smoother || names.iter().any(|name| crate::tequila_compat::env_var(name).is_some());
        if !smoother {
            tracing::info!("trees and objects: the title's own changes of detail (F10 > Graphics > Smoother LOD changes)");
        }
        // An error is a change that could not be taken back whole: in the log by name.
        if wanted(&["TREE_CHANGE"])
            && let Err(why) = crate::tree_change::install(crate::tequila_compat::BUILD, image_base)
        {
            tracing::error!("{why}");
        }
        if wanted(&["TREE_REACH", "TREE_DISTANCE"]) {
            match crate::tree_quality::install(crate::tequila_compat::BUILD, image_base, tree_level) {
                Ok(on) => fixes = crate::tree_quality::fixes_beside(fixes, on),
                Err(why) => tracing::error!("{why}"),
            }
        }
        if wanted(&["TREE_FADE", "TREE_FAR_FADE"]) {
            crate::tree_fade::install(image_base);
        }
        if wanted(&["FADE_IN"]) {
            crate::fade_in::install(image_base);
        }
        crate::at_speed::install(image_base);
    }
    // The right trigger's notch in vehicles and the speed limiter that goes
    // with it; the option and the pad in use are asked live.
    crate::speed_limiter::install(image_base, observed)?;
    // Who asks for a phone photo to leave the gallery, for the picture files.
    crate::photo_delete::install(image_base, observed)?;
    // The title's own Exit Game row, in Story too.
    crate::exit_game::install(image_base, observed)?;
    // Whether the title is making a save, asked when the player leaves.
    crate::title_saves::install(image_base, observed)?;
    // Which achievements were done in the loaded save, for their notice.
    crate::achievement_origin::install(image_base, observed)?;
    // The aim vignette, when the settings leave it out (the other screen
    // effects are left out of the shaders, before this point).
    crate::screen_effects::install(image_base, observed, settings.effects)?;
    // Faults of the title itself, each behind its own settings key.
    crate::title_fixes::install(image_base, observed, fixes)?;
    crate::script_fixes::install(image_base, observed, settings.fixes)?;
    // The mods' data files, when this start has some (`mod_files::plan`).
    crate::mod_files::install(image_base, observed)?;
    Ok(())
}

/// The run's HDR10 screen: `None` with the setting off (Windows is not even
/// asked) or while the main screen has no HDR on.
fn hdr_output(asked: bool) -> Option<enginehook_contract::hdr::Screen> {
    if !asked {
        return None;
    }
    let reported = enginehook_d3d12::present::screen::main_screen();
    let screen = reported.and_then(|reported| reported.hdr());
    match (screen, reported) {
        (Some(screen), _) => tracing::info!(
            min_nits = screen.min_nits,
            max_nits = screen.max_nits,
            max_full_nits = screen.max_full_nits,
            white_nits = screen.white_nits,
            "display: HDR10 output chosen"
        ),
        (None, Some(reported)) => tracing::warn!(
            color_space = reported.color_space,
            max_nits = reported.max_nits,
            "display: hdr = on, but the main screen has no HDR on in Windows: SDR output"
        ),
        (None, None) => tracing::warn!("display: hdr = on, but Windows names no main screen: SDR output"),
    }
    screen
}
