# EngineHook 3.2 forker checklist

State of `<workspace>` after installing the attached
`EngineHook-3.2-DLSS-XeMFG-VISE` build, merging its source over the official 3.2 source,
and adding the Tequila-derived options below.

`stuff to add.txt` was empty (0 bytes), so this file is the checklist of record.

## Installed build

- `EngineHook\enginehook.exe` is the attached enhanced build. The previous exe is kept as
  `EngineHook\enginehook-official.exe`.
- `EngineHook\streamline` (Streamline, SM86 frame generation, RTX MFG / XeMFG) and
  `EngineHook\vise` (VISE) were installed by `GET-FILES.cmd x y` and `GET-FILES.cmd s y`.
- `enginehook source` matches that attached source, with a backup of the official 3.2
  source in `enginehook-source-official-3.2-backup.zip`.
- Game folder in `EngineHook\enginehook.toml`: `<game folder>`.

What the enhanced package itself provides: DLSS Super Resolution, DLSS frame generation
(Streamline; SM86 helper on RTX 20/30, XeMFG on RTX 40), Reflex, VISE mods (including
texture mods when downloaded), and its existing EngineHook ray tracing and wide-output
support. It does **not** itself provide path tracing or Ray Reconstruction (RR: see below).

## Checklist

| Item | State | Notes |
|---|---|---|
| Fix VRAM | Existing texture-detail control plus automatic pressure reclaim added | When local video-memory use stays over the Windows budget for ten seconds, the memory watcher asks the allocator once to give back empty GPU-written pool blocks instead of waiting for an upscaler/frame reset, and not again for two minutes (until 30 December: at 97%, every 5 s, which made full cards throw blocks away and make them anew). These are the same empty blocks the reset path (`give_back_written`) releases, so the "Video memory is full" state no longer needs the manual upscaler toggle. The overlay's warning also ignores a sliver of less than 1% over budget (which used to print as "7.0 of 7.0 GB"). The streamed-texture detail setting remains available. |
| Streamline / Skodar's / SM86 / XeSSFG / Reflex | Installed | DLSS, frame generation (SM86 helper or XeMFG), and Reflex are in the enhanced package. `GET-FILES.cmd` installed the files. No separate "Skodar's" component was in the attached package. |
| Ray Reconstruction (RR) | Replaced on 30 December by the version of the fork EngineHook-RR 1.0; type-checked, not yet built or seen in the game here | F10 > Display **Ray Reconstruction**: Off, F (DLSS 4.5), E or D (DLSS 4), switched while you play (`ENGINEHOOK_RR` does nothing any more). It speaks to NVIDIA's NGX directly (`streamline/{rays,ngx,surfaces}.rs`, `shaders/ray_guides.hlsl`) instead of through Streamline's plugin, which by that fork's notes refuses render scales such as 59% and 77%. Only `nvngx_dlssd.dll` is needed for it, no longer `sl.dlss_d.dll`. Old settings (`ray_reconstruction = on`, `rr_preset`) are read. That fork was tested by one person on an RTX 5070 Ti. |
| Max Ray Tracing (Beer RR), before: Beer raw reflections | Replaced on 30 December, as the row above | F10 > Display **Max Ray Tracing (Beer RR)**, next launch, needs DLSS and RR, off by default, costs frames. Seven places of the title are changed in memory only if they carry the bytes of 1.0.2.1, and only if Windows gives the game at least 9.5 GiB of video memory (so not on 8 and 10 GB cards). `max_ray_tracing.rs`, `streamline/raw.rs`, `shaders/raw_*`; four of the title's programs are used in another form (`raw_rays.rs`) while it is on, so those four are compiled once more. Until 30 December a card with too little memory got those four programs all the same: it traced every ray and nothing used them (RTX 3080, 23 fps with the PS5 Pro preset, reported by a player). Now such a card keeps the title's own, and F10 says that it needs more than 10 GB. `beer_raw_reflections = on` in an old settings file is read as this. |
| R2 speed limiter (DualSense) | Added from EngineHook-RR 1.0; type-checked, not tested on a pad here | F10 > Game. R2 gets a notch in a car; held there, the car keeps to the road's speed. `speed_limiter.rs`. It hooks other places than the trigger feel, haptics and impulse triggers here. |
| Plain `mods` folder and bundled mod pack | Native mod-folder loader added from EngineHook-RR 1.0; type-checked. `xinput1_4.dll` and `mods\` from EngineHook-RR V1.0 added to the EngineHook folder and all four release zips on 30 December (source repository has no binaries) | Starts `mods\ViceHook.dll` if present. Bundled mods: ViceHook, ViceLua/ViceLuau, Kerosene (F6 since 31 December, F4 before; its other keys and ViceHook's are cleared once at the next start, `apps/enginehook/src/vicehook/hotkeys.rs`), `xstore-durables.dll` with `durables.txt` (`9PN4LLBR8RCH`, `9PLVSSH8849X`), `gta_plus_unlock.asi`, `rsg_account.asi`; licences in `mods\licenses\`. `--no-mods` or `ENGINEHOOK_VICEHOOK=0` leaves the folder out. Not yet run in game in this combined build. |
| truekeys | Works again, from EngineHook-RR 1.0; type-checked | Loaded as `amd_fidelityfx_loader_xbox.dll`; not included. |
| Room for shaders in NVIDIA's driver | Added from EngineHook-RR 1.0; type-checked | The launcher offers once to raise the driver's shader heap for this program; Windows asks first. `enginehook.exe shader-heap remove` as administrator undoes it. |
| Adaptive 2x pacing | Merged, logic tests pass | `EH_ADAPTIVE_2X=1`, `EH_LEAD_US`, `EH_HOLD_US`. Only with native NVIDIA 2x frame generation, Reflex On, no FPS cap, and neither `streamline/helper/version.dll` nor `streamline/mfg/MFGUnlocker.dll` present. |
| Neural Rendering (DLSS 5) | Merged; not yet confirmed in the game with this fork | F10 > Display "Neural Rendering" or Ctrl+F3, at once; off by default. NVIDIA has it for RTX 50 cards (RTX 40 announced for later) with a recent driver. Meant for NVIDIA's own signed `nvngx_dlssnr.dll` in `EngineHook\streamline` (or `EngineHook\dlss`); in the source since the 3.2 release a file without a valid signature is tried with a warning in the log, for this file alone; NVIDIA's driver may still refuse it. The calls are those of the developer handoff's version, which ran on an RTX 5090. A file of that name that is an engine of its own (the open "Cleaned CUDA NR", MIT, for RTX cards from the 20 series on; told by the names it exports, `neural/files.rs`) never goes to NVIDIA's library: this program loads it itself (`neural/own.rs`) and it works on a queue beside, in the same frame (`neural/side.rs`); its own log is `compact_nr_ngx.log` in the temp folder, and its last lines are in ours where it refuses. Test on a card without the game: `the_model_works_on_the_card` with `ENGINEHOOK_TEST_NEURAL`. F10 says when the file is missing, F9 says `+ DLSS 5`, `DLSS 5 waits` or `DLSS 5 refused`, and the log has the reason in lines with `neural rendering:`. How strongly it works: five rows under the switch in F10 > Display (DLSS 5 strength, clarity, contrast, colours, working size), live, 100 % is NVIDIA's own; they replace `neural.ini`, which the 3.2 release still reads. |
| Start from another folder | Merged, logic tests pass | `start-from.txt` beside the program names another EngineHook folder on the same drive. Does nothing without that file. `apps/enginehook/src/start_from.rs`. |
| Direct-NGX DLSS, RR, frame generation and own Reflex timing (developer handoff) | Not merged on purpose | They do the same jobs as the Streamline versions already here, and two of each would fight over the upscaler, the swap chain and the frame timing. |
| Path tracing (PT) | Not implemented | Looked at in Cobalt v1.0.0 as well: 71 compute programs in three sizes beside about 40 of the title's passes, 505/807/1753 MB of video memory, Ray Reconstruction required. Its programs read an instance and triangle pool and a table of view shifts that Cobalt's own renderer keeps; EngineHook has neither. That part must be written first. |
| Ultrawide patches | Existing EngineHook support, plus 3840x1200 preset added; launcher Output resolution list now offers the wide sizes including DLSS sizes (30 December) | EngineHook has its own wide-output path. Tequila's ultrawide patches are for Tequila's renderer and were not copied. Added Tequila v1.0.0's 3840x1200 (32:10) preset to EngineHook's own wide-output choices. The launcher's Output resolution list on an ultrawide monitor now offers the wide sizes, including DLSS sizes for them, matching `wide_output` in `enginehook-settings.ini`. |
| Tequila tree LOD, crossfade and streaming (PR #2 by ittrrr) | Merged; **off since 31 December** (F10 > Graphics > **Smoother LOD changes**, file key `smoother_lod`, next start; each of the variables below still turns its part on): players saw cars appear on top of others, and EngineHook Revamped, which has none of it, ran faster. That `fade_in.rs` is the cause for the cars is suspected, not proven: its bit for objects without a far model may cover vehicles | `tree_change.rs` (delayed imposter handoff, individual prop fades, large-tree overlap; `ENGINEHOOK_TREE_CHANGE=0` for stock), `tree_quality.rs` (Trees slider 1.5x/2x reach and detailed meshes; `ENGINEHOOK_TREE_REACH`, `ENGINEHOOK_TREE_DISTANCE`), `tree_fade.rs` (imposter-to-3D crossfade 5 m -> 10 m, `ENGINEHOOK_TREE_FADE=0|15|<metres>`; flat-to-far fade 2x, `ENGINEHOOK_TREE_FAR_FADE=0|4`), `fade_in.rs` (15-frame streaming fade, `ENGINEHOOK_FADE_IN=0` for stock), `at_speed.rs` (`ENGINEHOOK_TEXTURES_AT_SPEED=soft|fine|game|off`). `LARP_*` fallbacks accepted. A patch whose bytes do not match logs a warning and leaves stock code. |
| Sharper HUD with frame generation | Merged and built; not yet seen in the game | F10 > Display > **Sharper HUD**, on by default, applies immediately; needs Frame generation on. Frame generation is told where the interface is and keeps it apart from the generated scene (`overlay.rs`, `present/compose.rs`, `present/lane.rs`, `streamline.rs`, `generation.rs`). |
| Frame maker: NVIDIA DLSS choice | Merged and built; not yet seen in the game | F10 > Display > Frame maker now includes **NVIDIA DLSS** even when the SM86 helper or XeMFG is installed; the row stays open where one maker cannot run. `GET-FILES.cmd` wording updated. |
| Launcher: Developer Mode prompt | Merged and built; not yet seen in the game | The launcher asks once about Windows' Developer Mode where it is off and opens that setting (`apps/enginehook/src/developer_mode.rs`). |
| Even DLSS render sizes | Merged and built; not yet seen in the game | Both render dimensions are kept even; DLSS 77% at 4K renders 2952x1660 instead of 2953x1661 (`model.rs`). |
| XStore licenses for DLC | Added, compile/unit-tested; default on for the two mod-pack add-ons since 30 December | Grants `9PN4LLBR8RCH` (Ultimate Edition Upgrade) and `9PLVSSH8849X` (Vintage Vice City Pack) when no ownership setting is present; `ENGINEHOOK_OWNED` replaces the list. See below. |
| Tequila DualSense trigger feel | Added, compile/unit-tested | Trigger strength and boost, including Tequila's `LARP_DS_TRIGGER_*` fallbacks. |
| Tequila controller rumble tuning | Added, compile/unit-tested | F10 > Game > **Controller rumble** (0 to 150 %, live) and **Xbox trigger rumble**; they replace two launcher rows, of which one did nothing and the other needed a restart. The variables below still count when set outside. |
| Tequila DualSense USB haptics | Added, compile/unit-tested; not yet tested in game | New `enginehook-adapter/src/haptics.rs` hooks the title's `PadHaptics` mixer output step, copies its stereo submix to a ring, plays it on channels 3/4 of the 4-channel DualSense USB endpoint through WASAPI, and mixes the title's grip motors as a hum. While streaming, `enginehook-pads` clears the output report's rumble bits and zeroes its motor bytes; triggers and light still go out. USB only. Tequila v1.0.0's 1300 Hz Kaiser low-pass band filter (`haptics/band.rs`) is applied per channel to stop high haptic tones folding back into buzz. Default gain is +8 dB, or -6 dB when PS5 feel patched the title's +20 dB PadHaptics gain (net +14 dB), matching Tequila v1.0.0 so continuous haptics does not clip. |
| Tequila DualSense PS5 haptic feel | Added, compile/unit-tested; not yet tested in game | New `enginehook-adapter/src/feel.rs` ports Tequila `feel.rs`: `ENGINEHOOK_DS_PS5_FEEL` (`auto` default, `on`, `off`; `LARP_DS_PS5_FEEL` fallback). When a DualSense is present (checked every 1.5 s), patching the title's `PadHaptics` gain and detouring the engine lookup/shake/tracks functions gives the PS5-style impulse feel using the title's own shake manager; otherwise the stock functions run. |
| Tequila DualSense pad speaker + police radio | Added, compile/unit-tested; not yet tested in game | Ported Tequila v1.0.0's USB pad speaker: when enabled, the mixer hook creates the title's `Pad` group (route 6) beside `PadHaptics`, redirects route-6/pad sounds to it, streams its mono/stereo frames to DualSense USB channels 1/2, and restarts the police radio sound when the speaker route becomes live or stops. `ENGINEHOOK_DS_SPEAKER=1` sends all pad sounds to the speaker; `=police` sends only the police radio; `ENGINEHOOK_DS_POLICE_RADIO=0` keeps the radio on the main output. Default off. Full details below. |
| RenoDX.4 HDR | In F10 since 2026-12-30; a player on 31 December: "just wrong". Since then neutral over the title's finished picture (`compose.hlsl`), not confirmed yet | F10 > HDR: HDR output and 13 live rows (tone mapper, peak, game and HUD brightness, target colours, exposure, highlights, shadows, contrast, saturation, blowout, black depth, roll-off). Off until chosen. A set `ENGINEHOOK_HDR_TONEMAP` wins over the rows. Not here: scene grading, scotopic shift, 3 local-exposure contrasts, bloom, lens flares, dynamic gradient, vignette, and the Vanilla+/PsychoV/SDR mappers: they change the title's own shaders, which would rebuild the shader cache. |
| Tequila shadow tuning (sun CSM + night local shadows) | Added, compile/unit-tested; not yet tested in game | New `enginehook-adapter/src/shadow_tuning.rs` ported from Tequila `csm_tuning.rs`. **Off by default since 2026-12-30: the game's own shadows are left alone.** `ENGINEHOOK_SHADOW_FIX=1` switches the full preset on: no half-resolution fallback, High CSM 3072x12288, lambda 0.78 density-safe, full cascade 0, local atlas 1024, 2.5x local bubble, no Tier 3->2 demotion, 2.5x local tier boost. `LARP_*` names are accepted as fallbacks. |
| DualSense Bluetooth haptics / speaker | Added, logic tests pass; not tested on a pad | A Bluetooth DualSense gets the same haptics as over USB (reports 0x32), and with `ENGINEHOOK_DS_SPEAKER` on also the pad speaker (0x35, Opus). `ENGINEHOOK_DS_BLUETOOTH=0` off; `ENGINEHOOK_DS_BT_SPEAKER=0` keeps the speaker quiet over Bluetooth. `haptics/bluetooth.rs`, `playstation/bluetooth.rs`. |
| Xbox impulse triggers | Added, **off by default since 30 December**: players had all motors run wild, also with the calmer version. Off leaves the pad to XInput as the original has it (`xbox_trigger_rumble` in the settings file; the older key is ignored) | Braking, slip, drift, shifts, engine damage, crashes and landings in the trigger motors of one Xbox One/Series pad. F10 > Game > **Xbox trigger rumble** (Off/Low/Medium/High, live, Low at first); the launcher's trigger rumble strength counts too. Bumps are no landings, shifts are at least a second apart, and strong shakes are in the log as `impulse triggers: a strong shake`. `ENGINEHOOK_IMPULSE_TRIGGERS=0` off, `ENGINEHOOK_IMPULSE_GAIN` 0-2. Hooks the script update (0x4f677a0) only if six script functions carry their 1.0.2.1 hashes. |
| VRAM governor | Added, **off by default** since 30 December | Lowers the game's texture limit before Windows moves its memory to slow system RAM. Players with 10 and 12 GB cards reported textures that stayed at their lowest detail after a death or a change of scene, so memory works as in 3.2 unless `ENGINEHOOK_MEMORY_GOVERNOR=1` asks for it. `machine/memory/governor.rs`. |
| Keyboard and mouse button pictures | Added, tests pass; not seen in game | Drawn keys for every label (Ctrl, Alt, Tab, Caps, ...) and mouse pictures without a key under them. |
| PlayStation button pictures | Redrawn set of Tequila v1.0.0 (Kole, AeroWeak) in, and shown by themselves since 31 December; tests pass, not seen in the game in this form | All 38 icons. Keys, Xbox or PlayStation by the device pressed last (`gameinput/last_used.rs`); before, a PlayStation pad had to be chosen in the launcher. A pad behind Steam or DS4Windows counts as PlayStation while such a pad is attached. Launcher > Controls > **Button pictures** fixes one kind. The TrueKeys mod puts its own pictures in place of ours. |
| Custom resolution | Added, tests pass; not seen in game | `wide_output = 2560x1600` in `enginehook-settings.ini`: any even size from 640x360 to 7680x2880, next start. Narrower than 16:9 the interface is stretched. |
| Dolby Vision | Nothing to add | Tequila's option only leaves out HDR10 metadata; this build never sends any. |
| EngineHook Revamped 0.1.4 (Volteone) | Ported on 31 December; built and tested without the game, not seen in it | **In:** main memory pool 1984 MiB instead of 1172 where 16 GiB can still be promised, twice the object pools, four times the job pools, texture slots used again only three frames later and once the card is done, reflection tile buffers, memory given back when RAM, page file or graphics memory run low, the old shader sessions that were kept after a crash, smaller first start on 10 and 12 GB cards, launcher warning below 36 GB of memory and page file, Windows' own driver messages in the log, real and displayed FPS on F9, downloads in the launcher, custom resolutions as a row, F6 for Kerosene and F5 for the frame log. Neural Rendering and Ray Reconstruction now also wait for the card, not for a fixed time, before they free anything. **Reflections in pictures of more than 5.5 million pixels** (4K without an upscaler): 31 shaders, as a row of `enginehook-shader-tuning` (`ray_places.rs`), so these alone are made again once and all other stored shaders stay valid. **Left out:** his Reflex timing with generated frames (`present/lead.rs`; here NVIDIA's Streamline marks each real frame itself, a log with frame generation on has to show it), and what only his own DLSS, XeSS, frame-generation and filter code needs, which this copy does not have. |
| Hair sun shadow | Already here | `fix_hair_sun_shadow`, at the same place in the title as Tequila's and Cobalt's. |
| Finer hair (LarpSandwich Native) | Added, not yet built or seen in the game | F10 > Display > **Finer hair**, off by default, only with DLSS, next launch. File key `fine_hair`; `ENGINEHOOK_HAIR=game` turns it off for one run. Strands can be one drawn pixel wide instead of two; hair near the camera gets no blur, hair far away half a pixel so that no slanted lines show. Two shaders change (`crates/enginehook-shader-tuning/src/fine_hair.rs`); all other stored shaders stay valid. |
| Boiling shadows of trees with DLSS | Changed on 31 December; built and tested without the game, not seen in it | The title compares three times with the sun's map on circles that noise turns in every picture, for its own smoothing over time, which does not run beside DLSS. Now nine comparisons that stay where they are (`crates/enginehook-shader-tuning/src/steady_sun.rs`), in two shaders; all other stored shaders stay valid. F10 > Graphics > **Steady sun shadows**, on at first, only with DLSS, next start. File key `steady_sun_shadows`; `ENGINEHOOK_SUN_SHADOWS=game` turns it off for one run. With it **Soft shadows** starts at Low (`Settings::asked`; a console profile no longer writes High as a choice, and a file from before loses that one). A player who takes it higher gets the title's noise again: it boils less then, not nought. Shadows behind the sun's maps are traced and are not changed. |
| PS5 Pro presets | The title's own in F10 > Graphics > **Console profile**; Feroz's **taken out of the menus on 31 December** | `Profile::OFFERED` is what the menus show; Feroz's table stays in `profiles_table.rs` for older settings files, which go to Xbox Series X (`Settings::retire_profile`). The title's own uses the shadow maps for sun and lamps. `rt_sun`/`rt_local` high over the maps at low, set by hand beside it, was put back at every start until 31 December (`file.rs`: the migrations now run for files without `steady_sun_shadows` only). |
| Square leaf shadows | Fixed for the PS5 Pro profile on 30 December, not yet seen in the game | The PS5 Pro profile had the sun's shadows ray traced (`rt_sun` high); the Xbox version's rays do not read the leaves' texture. The profile now uses the shadow map, in older settings files too. Still open: whoever sets F10 > Ray tracing > **RT sun quality** above Low by hand gets the squares; that needs the leaves' texture in the rays' program (Tequila v1.0.0 has it, after VODKA PRO and Fidelity by 808squigg). |
| Grey hair, milky rooms | Cause not proven | RTX 4070 Ti Super, the title's own PS5 Pro preset, Ray Reconstruction and Finer hair off. Suspected: `rt_local` high over `local_light_maps` low. Read in the source: on High the lamps' picture is packed (`corrections/lamp_shadows.rs`), and 240 lighting programs of surfaces are corrected for it; whether hair is lit by another one is not known. Feroz's preset, without them, is fine. |
| HDR tone mapper flickers with frame generation | Fixed on 30 December, not yet confirmed in the game | The picture without the interface that frame generation gets went through `ps_base`, which did not grade; so did frames of one plane. Now `ps_base_hdr10`; a plain copy is only made with no grade on (`present/compose.rs`, `present/lane.rs`). |
| Video memory on full cards | Added on 31 December; built, logic tests pass, not played in this form | All cards: content comes back after an eviction, sparse texture blocks empty (`dstorage/textures/compact.rs`, `budget.rs`), one more try after a refused heap. 8 GB and less: smaller margin, unused targets leave the card (`cold_targets.rs`), the governor on. Needs logs from an 8 GB card and a 10 GB card. |
| FPS work after EngineHook Revamped 0.1.3 | Added on 31 December; built, logic tests pass, not played | Reflex rests by the driver's own report of how busy the card is, never by trying (`streamline/holds.rs`); DLSS-G is loaded only for a start with frame generation on; rows for crowds, traffic, car detail, samplers, water light, far ray traced shadows and film grain (`enginehook-settings/src/speed.rs`, `enginehook-adapter/src/streets/`, `leave_out.rs`); 1080p on new 8 GB installs; full screen start; `prepare/played.rs`. The tree and fade-in changes of 30 December stay as they were. |
| DLSS on 8 GB cards | Fixed on 30 December, not yet confirmed | Streamline's "out of VRAM (39)" is a warning; the game no longer stops with `dlss-call-failed`. |

## DualSense haptics and pad speaker options

USB (the 4-channel WASAPI endpoint) or Bluetooth (HID reports). Haptics is on by default
(`ENGINEHOOK_DS_HAPTICS=auto`); all names accept `LARP_*` fallbacks.

| Environment variable | Values | Effect |
|---|---|---|
| `ENGINEHOOK_DS_HAPTICS` | `auto` (default), `on`, `off`; `1`/`0`/`true`/`false`/`yes`/`no` | `off` leaves the title untouched and uses ordinary rumble. |
| `ENGINEHOOK_HAPTICS_GAIN_DB` | `-24`..`24`, default `+8` (or `-6` with PS5 feel enabled) | Actuator gain on channels 3/4. |
| `ENGINEHOOK_DS_PS5_FEEL` | `auto` (default), `on`, `off` | PS5 gain, engine lookup keys and pad shake feel; `auto` only installs when a DualSense is attached at startup. |
| `ENGINEHOOK_DS_SPEAKER` | `off` (default), `1`/`on`, `police` | Pad speaker on channels 1/2. `1` sends all route-6/pad sounds (phone, menus, radio) to the pad; `police` sends only the police radio to the pad and leaves the rest on the main output. |
| `ENGINEHOOK_DS_POLICE_RADIO` | `auto`/`on` (default), `off` | `off` keeps the police radio on the main output even when the speaker is enabled. |
| `ENGINEHOOK_DS_SPEAKER_GAIN_DB` | `-24`..`24`, default `0` | Speaker gain on channels 1/2. |
| `ENGINEHOOK_HAPTICS_LOG` | `1` | Logs the first PadHaptics/Pad frame and levels every 5 s (including `route6` dispatch count). |

Tequila v1.0.0 reference: `native/crates/tequila-input/src/haptics.rs` (`hook_pad_speaker`,
`make_pad_group`, `speaker_route`, `radio_update`, `selector_six`, `route_chooser`,
`dry_chooser`, `radio_stub`, `interleave`). The speaker needs the title's own `Pad` group
creation plus the route-table/rewrite/radio hooks; it is the USB route. With no 4-channel
endpoint or with speaker off, the title behaves as before.

## XStore DLC licences

By default EngineHook grants valid licences for the two add-ons in the release mod pack:
`9PN4LLBR8RCH` (Ultimate Edition Upgrade) and `9PLVSSH8849X` (Vintage Vice City Pack).
No setting is needed for those; the earlier default of none left DLC looking disabled
until a mod plugin or an environment variable supplied it.

Set `ENGINEHOOK_OWNED` to the comma-separated store IDs you want instead, for example:

```powershell
$env:ENGINEHOOK_OWNED = "9PN4LLBR8RCH,ANOTHERID"
```

`LARP_OWNED` is accepted as a fallback. When either variable is present, even empty, it
replaces the defaults: an empty list grants no add-ons. IDs are trimmed and compared
ignoring case. Nothing is granted by pattern or wildcard: only the IDs listed get a valid
durable licence, and every ID asked for is logged once with whether it was granted. The
launcher environment or a system/user environment variable both work; the process must
be restarted after changing it.

## Controller options added from Tequila

All are optional; absent or invalid values leave EngineHook's previous behaviour.

| Launcher option / environment variable | Values | Effect |
|---|---|---|
| Trigger strength — `ENGINEHOOK_PAD_TRIGGER_STRENGTH` | `strong` (default), `medium`, `weak`, `off` | Scales DualSense adaptive-trigger resistance, weapon and vibration strengths. Active zones stay active at `medium`/`weak`; `off` releases the triggers. |
| Trigger boost — `ENGINEHOOK_PAD_TRIGGER_BOOST` | `0`–`10`, `11`–`20` (menu scale), `max`/`full` (default off) | Extra push above the title's DualSense effect, up to full strength. Resistance/weapon can reach 8/8; vibration rises at half rate so it stays gentle. |
| Rumble strength — `ENGINEHOOK_PAD_RUMBLE_GAIN` | `0`–`2`, default `1` | Scales the grip motors after the title's levels. |
| Trigger rumble strength — `ENGINEHOOK_PAD_TRIGGER_RUMBLE_GAIN` | `0`–`2`, default `1` | Scales Xbox impulse/trigger motors and DualSense trigger-motor output. |

Fallbacks for Tequila users: `LARP_DS_TRIGGER_STRENGTH`, `LARP_DS_TRIGGER_BOOST`, and
`LARP_TRIGGER_RUMBLE_GAIN` are read when the `ENGINEHOOK_*` names are not set. The new
options also appear on the launcher's Controls page.

Tequila references used: `native/crates/tequila-input/src/ps5_trigger.rs` (`Intensity`,
`scale_encoded`, `parse_boost`, `boost`, `spread`) and `haptics.rs`
(`LARP_TRIGGER_RUMBLE_GAIN` handling); XStore behaviour from
`crates/larp-hle/src/modules/xstore.rs`.

## HDR grading options

HDR grading is off until F10 > HDR > Tone mapper or `ENGINEHOOK_HDR_TONEMAP` turns it on (accepts `photopic`, `renodx`,
`reno4`, `on`, `1`, `true`, `yes`, `2`; `off`/unset leaves the HDR10 path unchanged).
`LARP_HDR_TONEMAP` is accepted as a fallback. The pass decodes PQ to nits, applies the
PhotopicDRT grade, re-encodes PQ, and then composites the title's UI at the display's
white level as before.

| Environment variable | Default | Range / values | Effect |
|---|---|---|---|
| `ENGINEHOOK_HDR_GAME_NITS` (or `..._PAPER_WHITE`) | `203` | 48–500 | How bright the picture is; 203 is as the game has it. |
| `ENGINEHOOK_HDR_PEAK_NITS` | display max nits, else `1000` | 48–10000 | Grade peak; raised above game white if needed. |
| `ENGINEHOOK_HDR_EXPOSURE` | `1` | 0–4 | Exposure multiplier. |
| `ENGINEHOOK_HDR_CONTRAST` | `1` | 0.1–3 | Contrast around the grade anchor. |
| `ENGINEHOOK_HDR_SATURATION` | `1` | 0–2 | Saturation (combined with the DRT config). |
| `ENGINEHOOK_HDR_HIGHLIGHTS` | `1` | 0.05–2 | Highlight strength. |
| `ENGINEHOOK_HDR_SHADOWS` | `1` | 0–2 | Shadow strength. |
| `ENGINEHOOK_HDR_FLARE` | `0` | 0–1.5 | DRT flare. |
| `ENGINEHOOK_HDR_BLOWOUT` | `0` | 0–1 | DRT blowout. |
| `ENGINEHOOK_HDR_ROLLOFF` | `1.35` | 0.25–2.5 | Highlight rolloff. |
| `ENGINEHOOK_HDR_GAMUT` | BT.2020 | `p3` / `dci_p3` / `dci-p3` / `1` / `true` / `on` | Grade in DCI-P3 instead of BT.2020. |

Settings can be put in the launcher settings file as `ENGINEHOOK_*` entries or set in the
environment. Fixed constants like the 203-nit game white are EngineHook defaults, not
auto-detected from the title. This is a presentation-stage grade; it cannot access
per-object material data or replace title shaders/LUTs the way Tequila's RenoDX.4
injection does.

## Verification

- First enhancement pass:
  - `cargo test -p enginehook-pads --lib`: passed (now 73 passed, 2 ignored after the
    haptics-output test below).
  - `cargo test -p enginehook-hle --lib xstore`: 10 passed, 0 failed.
  - `cargo test -p enginehook --bin enginehook launcher::pads`: 4 passed, 0 failed.
  - `cargo check -p enginehook`: clean.
  - `cargo build --release -p enginehook --features nvidia`: succeeded (3m 27s). The built
    20,335,616-byte exe (SHA-256
    `0BB8D90274DCACC5A19DA828E0E50C0B77B522E39F9663198BAB36D24A4D8F2F`) is in
    `EngineHook\enginehook-tequila-enhanced.exe`; `--version` reports `enginehook 3.2.0`.
    (Superseded by the later builds below; that first exe predates the USB haptics and
    shadow tuning modules.)
- Second pass (USB haptics + shadow tuning):
  - `cargo test -p enginehook-pads --lib`: 73 passed, 0 failed, 2 ignored (includes the
    haptics-mode DualSense report test).
  - `cargo test -p enginehook-adapter --lib --features nvidia haptics`: 6 passed, 0 failed.
  - `cargo test -p enginehook-adapter --lib --features nvidia shadow_tuning`: 3 passed, 0 failed.
  - `cargo check -p enginehook-adapter --features nvidia`: clean.
  - Rebuilt with `cargo build --release -p enginehook --features nvidia` (5m 32s). The
    resulting 20,409,856-byte exe is `EngineHook\enginehook-tequila-enhanced.exe`
    (SHA-256 `8E72569C745EDD9D9AA9D8CEF9A1302E0E74939D70B4772A6C9D1D03FF86CD6E`,
    `--version` reports `enginehook 3.2.0`). This build contains the XStore, pad feel,
    USB haptics and shadow tuning changes. The installed `EngineHook\enginehook.exe` is
    still the untouched attached build.
- Final pass (automatic VRAM pressure reclaim + overlay tolerance):
  - `cargo test -p enginehook-d3d12 --lib memory_watch`: 10 passed, 1 ignored (benchmark).
  - `cargo test -p enginehook-d3d12 --lib overlay::panel`: 17 passed, 0 failed.
  - Rebuilt release with `cargo build --release -p enginehook --features nvidia` (5m 33s):
    `EngineHook\enginehook-tequila-enhanced.exe` is now 20,411,392 bytes, SHA-256
    `3ADF934D9927583C660D18FC381F54D5A8968FE215450A070E91E1B74D46415A`,
    `--version` = `enginehook 3.2.0`. (Superseded by the v1.0.0 port build below.)
- Tequila v1.0.0 port batch (PS5 feel, haptics band filter, 3840x1200, HDR DRT grade):
  - `cargo test -p enginehook-adapter --lib --features nvidia feel`: 4 passed.
  - `cargo test -p enginehook-adapter --lib --features nvidia haptics`: 8 passed
    (includes band-filter tests).
  - `cargo test -p enginehook-settings --lib wide`: 6 passed.
  - `cargo test -p enginehook-d3d12 --lib present::compose::tests::hdr`: 1 passed (GPU
    software-adapter test); grade parsing tests 3 passed; `cargo check -p enginehook-d3d12
    --tests` clean apart from a pre-existing warning.
  - Rebuilt release with `cargo build --release -p enginehook --features nvidia` (3m 11s);
    `cargo check -p enginehook --features nvidia` clean. That build was 20,467,200 bytes,
    SHA-256 `14B3D611C58977BEDC80D36722CAD8A2EED1491CE759B05962B964CFB2E33D62` (superseded
    by the USB pad-speaker / radio build below). The installed `EngineHook\enginehook.exe`
    was left untouched (SHA-256
    `C82389CA196422DB8F877CFED123B53F3DDBE07D657A3FBCA014ADD2B39724CE`), and no
    pipeline-cache set was deleted or re-keyed by this batch.
- USB pad speaker + police radio and haptics gain fix batch:
  - `cargo test -p enginehook-adapter --lib --features nvidia haptics`: 10 passed, 0 failed
    (speaker/haptics interleave, speaker/police settings, selector/radio stub layout).
  - `cargo test -p enginehook-adapter --lib --features nvidia feel`: 4 passed, 0 failed.
  - `cargo check -p enginehook --features nvidia`: clean.
  - Rebuilt release with `cargo build --release -p enginehook --features nvidia` (5m 59s):
    the current `EngineHook\enginehook-tequila-enhanced.exe` is 20,482,048 bytes, SHA-256
    `01E22F5D1FF47109BC8E2BD2FCC18734911E46D0DA770F9539585D92CA90A937`,
    `--version` = `enginehook 3.2.0`. Installed `EngineHook\enginehook.exe` still has
    SHA-256 `C82389CA196422DB8F877CFED123B53F3DDBE07D657A3FBCA014ADD2B39724CE`; the
    pipeline-cache set `8851c80930bc62515302c796560d9e8c.index` was not touched.
- All results so far are compile-time, unit-test and software-GPU shader-test results.
  Haptics, USB audio, PS5 feel, pad speaker/radio, shadow tuning, automatic VRAM reclaim
  and the HDR grade have not been tested inside a running game session; they carry in-game
  risk and all new hooks fail closed (skip themselves) when title bytes or an endpoint do
  not match.
- Bundled mod pack (30 December): `EngineHook\xinput1_4.dll` (SHA-256
  `df1aca8b6bb6733d72542dbafe472994790e359315be00e237b6d2f9d65203d9`) and
  `EngineHook\mods\` (69 files, 39,357,250 bytes, including `mods\licenses\`) copied
  unchanged from `EngineHook-RR-V1.0.zip`; all hashes match the upstream extraction.
  `scripts/Pack-Release.ps1` now copies both into every package and strips `*.log`
  from the staged `mods\` copy (running the game creates `mods\ViceHook.log`; logs
  must not ship).
- XStore DLC default (30 December): `crates/enginehook-hle/src/modules/xstore.rs`
  now grants `9PN4LLBR8RCH` (Ultimate Edition Upgrade) and `9PLVSSH8849X`
  (Vintage Vice City Pack) when neither `ENGINEHOOK_OWNED` nor `LARP_OWNED` is set;
  either variable, even empty, replaces the defaults. No wildcard.
  `cargo test -p enginehook-hle --lib xstore`: 11 passed, 0 failed.
- Release build after the XStore default (30 December): rebuilt all four NVIDIA
  exes with `cargo build --release -p enginehook --features nvidia` (AVX2 3m08s;
  Zen 3/4/5 3m14s/3m15s/3m15s each):
  - `EngineHook\enginehook-rr-avx2.exe` and `enginehook-rr.exe`: 21,492,736 bytes,
    SHA-256 `e765f223add2838cdafab64ec18c7360a8cf272de1bbb2c895f2ae7b486423c4`
  - `EngineHook\enginehook-rr-zen3.exe`: 21,733,888 bytes, SHA-256
    `a5609eadb0a2a4790c6a090f7438cb15cd7eaa158470ab315b1c926441411416`
  - `EngineHook\enginehook-rr-zen4.exe`: 21,777,920 bytes, SHA-256
    `5086a5526b8e7f0f38b1ce8ca1d64a6a4a720a9b95199684d5a2b724a7b02b4a`
  - `EngineHook\enginehook-rr-zen5.exe`: 22,040,064 bytes, SHA-256
    `8a00238f46671f700c69eb27cece568189a3b1f2e23bb484142cfa33c7624584`
  All four `github-release` zips were repacked and checked (96 entries each; all
  previous entries kept; only `enginehook.exe` changed; 69 mod files and
  `xinput1_4.dll` verify byte-for-byte; no `*.log` in any zip):
  - AVX2: 63,439,354 bytes, SHA-256 `df7b4f47c9ff00cb8ad28ae5dc2eb2f5b5317e6a3382fb5b81a71ad7704149af`
  - Zen3: 63,661,361 bytes, SHA-256 `dba677095133ea22b7caf6506f419215e5d8b430177680d5a7a1b4f55fddb418`
  - Zen4: 63,684,834 bytes, SHA-256 `326ad6c29008ecf2ae06da23ba10d651b1e588a644e067c92103af2df03159e9`
  - Zen5: 63,748,202 bytes, SHA-256 `fc476dcd4d15959e8ac59a5f4be88077e2266e962e2ad31b27de61abc4789a84`
  Not yet run in a game session. No shader-cache identity file was changed.
- Latest update (30 December, later afternoon): `main` fast-forwarded to the
  `engine-rr-merge` branch (PR #2 tree LOD/crossfade/streaming patches plus
  Sharper HUD, even DLSS render sizes, Frame maker NVIDIA DLSS choice, Developer
  Mode prompt and ultrawide Output resolution sizes). Rebuilt all four exes and
  repacked all four zips (96 entries each, 69 mod files and `xinput1_4.dll`
  unchanged, no `*.log`):
  - AVX2 exe 22,874,112 B SHA-256 `a9548f58b66f45cef67ee351219dcc0ae3dafb019402285c683f45895a959d6c`;
    zip 62,588,732 B SHA-256 `b7aba23b5bce276311c1db568635e7c24a2ac8898da27b4b4d4490ce3153991a`
  - Zen3 exe 23,201,280 B SHA-256 `289ac3501dd69ab4ef9520d8d1be3076ab8f7077c03114040c47a98e8de8d8cb`;
    zip 62,832,982 B SHA-256 `1ab1a4e18a14cd40d787e2e542ee415ea736878fe32433362b6efe00b0106bdc`
  - Zen4 exe 23,377,408 B SHA-256 `b57295ece34b9e4e9c258d1c5f970b0d51eda6923ab276c56e75b2eb568fd446`;
    zip 62,854,886 B SHA-256 `625030cfc30ecbbfa08723e6941408e4c217c039cd82847950fdd71b2d0305a0`
  - Zen5 exe 23,559,680 B SHA-256 `392f34ac292e3cc545d54fe3e137adc02b21dbb5588d14bed8e1c43f8d2f6cfe`;
    zip 62,902,316 B SHA-256 `5374646fc408c96014aa06009c9204179e97fc6e88ccfe759467ded3f0017e4e`
  `Run-Tests.cmd`: 775 passed, 5 failed (known launcher tests), 23 skipped; the
  present-compose group crashed with an access violation on the software
  graphics card and the Max Ray Tracing ray test could not run there. Start
  check (`config`) exited 0 for all four exes. Not yet run in a game session.
  No shader-cache identity file was changed.

## Remaining work for the unimplemented items

- **Ray Reconstruction / BeerRR:** release build and in-game test. Not ported from Tequila:
  water and object reflection motion (`rr/reflections.rs`, `rr/objects.rs`) and the bias mask.
- **Haptics fix (2026-12-30):** the mixer hook's byte check was copied wrong, so USB DualSense
  haptics, speaker and radio could not install; now Tequila's bytes. Pad "tracks" rumble is only
  silenced while USB haptics play, so Bluetooth keeps it. Needs an in-game test.
- **Path tracing:** a separate rendering project. It needs the Tequila PT engine and
  shaders adapted to EngineHook's D3D12 wrapper, plus its own scene and ray-tracing
  hooks, followed by GPU testing on the target game build.
- **DualSense haptics, speaker and radio (USB and Bluetooth), Xbox impulse triggers:** need a
  test with the pads themselves.
- **RenoDX controls inside the title's shaders:** need Tequila's injection framework built here
  first, and a full shader rebuild.
- **Shadow tuning:** implemented as above; needs in-game visual testing, especially at
  night and across graphics-quality changes. It is off by default;
  `ENGINEHOOK_SHADOW_FIX=1` switches the full preset on.

## On EngineHook 3.4.0 (31 December)

Since 3.3 (31 December) the main branch is this fork on EngineHook's source of 3.4.0. Everything of ours is
kept but for what that version now has itself:

- **One program for every card.** The build features `nvidia` and `amd` are gone. What is
  made for NVIDIA's cards asks `gpu_build::is_nvidia()` when it runs, not when it is built.
  `amd_ags_x64.dll` belongs in the package.
- **Replaced by EngineHook's own:** the speed limiter in R2, the room against two full object
  pools, giving memory back when Windows refuses some, the rays of large pictures. Our rows and
  limits on top of them stay (F10 "Speed limiter", four more job pools, the limits for cards of
  8 GB and less).
- **People and traffic** are our rows (0 to 150 %). `people_density` and `traffic_density` of a
  settings file of EngineHook's own are taken over.
- **The data folder** has new names (`data/assets`, `data/compiled`, `data/settings`). The first
  start renames, nothing is made twice; earlier versions do not start on it afterwards.
- **Shaders:** a player on an NVIDIA card keeps those our last 3.2 builds made
  (`build.rs`, `SAME_OUTPUT`). The pipelines are walked once more.
- **Keys:** F5 records frame times (F6 is Kerosene's menu).

- **Two tests wait for a crashed program** (`code_mods::…_end_by_name`, `prepare::child::…_are_not_repeated`)
  and can fail on a busy PC; alone they pass.

State: type-checked, tested on the software adapter; not seen in the game.

## Lighting on two threads (31 December, night)

| What | State |
| --- | --- |
| The lighting's recording job in two halves (`enginehook-adapter/src/light_halves`, from Xiaohu Native 4.2.4) | On by default since 1 January: a tester played it twice, about 2 FPS more. Off: launcher > Game > "Lighting on two threads", or `ENGINEHOOK_LIGHT_HALVES=0`; `cut1`, `cut2`, `cut3` name one cut, for trying |
| Where it stays whole by itself | Ray Reconstruction or Max Ray Tracing on, one recording thread, another build of the game, a place in the game's code that differs, or a first half that did not come within two seconds |
| What to look at | Shadows, reflections, mirrors, glass and water, each with the row on and off. The log's line of each minute begins `lighting on two threads in` |

## Players' reports of 1 January

| What | State |
| --- | --- |
| Input lag with a PlayStation controller | The pad's reader stood still while rumble or light went out to the pad, up to 100 ms where it did not take them. Now it reads on (`enginehook-pads/src/playstation.rs`, `Letter`). The log has a line a minute: `PlayStation pad, last 60 s`, with the longest gap. Tested with a pipe in the pad's place, **not with a pad** |
| `EngineHook-play` for a build from source | Made with the first choice in the launcher, which failed before; any name or place by `play-folder.txt` in the source code |
