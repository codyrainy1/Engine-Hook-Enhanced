# Building

This page describes the build options, the caches and the tests. What to install
and how to build and play is in [Getting started](getting-started.md).

## Commands

Everything is plain cargo, from the folder of the source code:

| Command | What it makes |
|---|---|
| `cargo build --release` | the product, `target/release/enginehook.exe`: fully optimised, a few minutes for every build |
| `cargo build` | the everyday build, `target/debug/enginehook.exe`: optimised too, a change to one file takes seconds; not for frame rate figures |
| `cargo check` | nothing: it only checks the code. Run it before you propose a change |

The settings of the builds are the profiles in `Cargo.toml` and the processor
(`x86-64-v3`, which means AVX2) in `.cargo/config.toml`. On a processor without AVX2 the
program shows a message and ends before anything else runs. Where AVX-512 helps, the program
has a second form of that code and chooses at the start: no build option is needed. A
`RUSTFLAGS` variable of your own replaces the second file; the build then stops and says
which flag is missing.

The log names the build in its first line and in its `start:` line:
`build=release options=none` is the product.

## Libraries

The build needs six libraries of Microsoft, AMD and NVIDIA: the D3D12 Agility SDK, the
DXC shader compiler, DirectStorage, the FidelityFX SDK, AMD GPU Services, and Streamline with
DLSS. Their versions, addresses, hashes and licences are in one list, `crates/enginehook-d3d12/build_vendor.rs`.

What is missing from `vendor/` is downloaded, checked against its SHA-256 and
unpacked. What is there is used without the network, and `cargo clean` leaves it.
An interrupted download goes on at the next build. To build without a network, copy
`vendor/` from another computer.

The download uses `curl` and `tar`, which are part of Windows.

The DLSS 5 file `nvngx_dlssnr.dll` comes the same way, from a release page of this project. The
build goes on without it when it cannot be had. One of your own goes into the folder
[`dlss5`](../dlss5/README.md).

## Options

Add options with `--features`, to `cargo build` or `cargo build --release`.
Several go after a comma:

```powershell
cargo build                                        # everyday build
cargo build --release                              # the product, for every card
cargo build --features telemetry                   # with performance counters
cargo build --features telemetry-full              # with every draw and bind
cargo build --features intel                       # runs on Intel Arc B cards too, experimental
cargo build --features diagnostics                 # with the Direct3D debug layer
```

| Feature | What it does |
|---|---|
| none | the program for every card. See [One program for every card](#one-program-for-every-card) |
| `intel` | does not refuse Intel cards of the Arc B series and newer, experimental |
| `telemetry` | performance counters. See [Architecture, "Measurement"](architecture.md#measurement) |
| `telemetry-full` | also each draw and bind. It costs GPU time: no frame times from it |
| `telemetry-memory` | also who holds the memory. It stalls frames |
| `diagnostics` | the Direct3D debug layer and longer crash reports |

There are more, each for one investigation, described in `apps/enginehook/Cargo.toml`:
`shader-capture`, `eager-variants`, `camera-bench` and the three `chunk-probe` ones.

### One program for every card

The program finds at its start which card the game would run on, before anything else
looks at it, and takes the facts of that kind of card
(`crates/enginehook-d3d12/src/device/recognise.rs`). The launcher, the preparation and
the game do the same.

| `flavour=` in the log | Card | Device | Translated shaders |
|---|---|---|---|
| `amd-ags` | AMD, on Windows | through AMD GPU Services (`amd_ags_x64.dll` beside the program) | the forms AMD's compiler is known to take |
| `standard` | AMD under Wine, or on Windows with a driver that has no AGS | `D3D12CreateDevice`; under Wine the library is not even loaded | the same |
| `nvidia (experimental, not tested)` | NVIDIA, **experimental**: may not work correctly yet | `D3D12CreateDevice` | plain DXIL forms for waves of 32 lanes |
| `intel (experimental, not tested)` | Intel, only in a build with `--features intel` | `D3D12CreateDevice` | plain DXIL forms for waves of 8 to 32 lanes |

- **With or without AGS** is a fact asked before the choice: `agsInitialize`, once. Its
  answers 5 and 6 (the driver is older than AGS, or not AMD's) give `standard`, and the
  start line then has `ags=none code=..`. Every other fault stops by name:
  `ags-library-missing`, `ags-library-export`, `ags-initialize-failed`, and
  `ags-device-create-failed` for a device AGS does not make. There is no second way.
- **A card without a column** is refused at the start: `intel-not-supported`,
  `card-not-supported`. A device on another card than the one found at the start, or
  one that names another maker by then, is `device-not-the-settled-card`; a fact asked before the card was looked for is
  `card-not-settled`.
- **The stores have the kind's name in their identity**: each kind has its own set of
  translated shaders and its own mark of what is prepared. A PC whose card changes
  kind prepares once more and leaves the other sets as they are.
- `prewarm --fresh-driver-cache` works where the device is made through AGS only
  (elsewhere `fresh-driver-cache-needs-amd`).
- **A maker in one place.** The facts are the columns `AMD_AGS`, `AMD_PLAIN`, `NVIDIA` and
  `INTEL` of the table `Card` in `crates/enginehook-d3d12/src/gpu_build.rs`, each fact with
  its reason and source written once. Everywhere else the code asks `gpu_build::card()` a
  named fact (`stand_ins`, `mask_in_every_stage`, `root_data_volatile`, `view_slots`,
  `compile_stack`), never whose card it is: another maker is one more column. What a frame
  does many times takes the fact into its object when that is made. Code only one maker
  has is a module of its own behind one call that every card makes (`card_probe.rs`,
  `pipeline/make/first_bind.rs`, `pipeline/prepare/compile_stack.rs`). Only
  `device/recognise.rs` chooses the column. `tools/check_card.py` refuses a column or a
  feature of a maker named anywhere else, and a comparison of the kind's name
  (`card-maker`).
- **A test names its column** (`gpu_build::with_card`, `with_each_card`): one build tests
  them all, and none depends on the PC's card.
- **`--features amd-plain`** puts AMD's cards on the column `standard` on Windows too. It is
  for trying that column on Windows and for
  vkd3d-proton, never for a release.

The log says once at the device open which kind of card, build and GPU it is, and every stop
repeats it as `STRICT STOP start`:
`start: flavour=.. commit=.. build=.. options=.. windows=.. gpu=".." id=vendor:device driver version=.. lanes=min..max
descriptors=view/sampler/rtv/dsv uses=..` (`uses`: what the title needs and no device open checks, 1 yes, 0 no;
`points_cut` is no need: 1 is a device whose point samplers cut a place where the console's round it).
`tight_buffers=width>size/alignment,..`: what the device takes for a tightly placed buffer of five widths, `none` without the tier.
On an NVIDIA card it adds `formats_refused=..`: which uses of the title's target formats the card refuses, and the
format made instead (`86:uav+load>28`), or `none`; and `card=..`: the card's tiers and heap sizes (`?` for no answer).
On an Intel card it adds both too. `card=..` has the resource heap tier and whether the card has doubles.
On an NVIDIA card it writes a few seconds later `card probe`, the time of a small known piece of work.
Under Wine the line also names Wine, its Direct3D 12 layer and the launch variables.

#### NVIDIA cards (experimental)

EngineHook on these cards is experimental and may not work correctly yet. It is written from what
other projects saw on those cards, and has the fixes for them that Vodka found and
that fit here. Logs from people who try it are welcome.

What the card and Windows need:

- Resizable BAR on, in the firmware and in the driver. Without it the start
  stops with `gpu-upload-required`. GTX 16 and RTX 20 cards do not have it.
  Windows 10, and Windows 11 before 24H2, also need Developer Mode on.
- Other projects report that the title loses the device (`0x887A0005`) until
  the driver's own shader heap for the program is set to 2048 MiB: driver
  profile setting `0x001ABC0F`, a size in bytes, so `0x80000000` (`0x40000000`
  is 1024 MiB, for cards of 8 to 10 GB). The loss comes right after the loading screen, when the
  driver's default of 512 MiB is full. This needs a driver profile
  editor run as administrator, with a profile for `enginehook.exe`. EngineHook
  does not touch driver settings; the log says the size it finds
  (`driver's heap of compiled programs`).
- The driver's shader cache (NVIDIA settings, "Shader Cache Size") is best left at "Driver Default",
  which is [16 GB](https://x.com/nvidiacc/status/2022096208987304343) with today's drivers. An older driver has a
  smaller one: there choose 10 GB or more. Other projects saw a cache of 2 GB fill up, and then the pipelines
  compile again at each start. EngineHook does not read or change this size.

What to send: the line that starts with `start:`, the whole
`STRICT STOP` report if there is one, the log file, and a picture if something
is drawn wrong. Lines with `the driver refused a pipeline` in the log name shaders the
card's driver does not take; a crash report is as useful as a stop. Say if Resizable BAR is on and if the shader heap was set.

#### Intel cards (experimental)

Only a build with `--features intel` starts on them; the product says that it does not
support the card and ends. This build is experimental. It has never run on an Intel card, and today it cannot
reach the game: it stops with `descriptor-increment` when the game creates its
device, because Intel's driver keeps a view in 64 bytes where the game counts 32
. It exists so that a
start on such a card says what the card is and where it stops.

Which cards:

- Arc B series (B570, B580), the Xe2 chips of Core Ultra 200V and the Xe3 ones
  after them: their drivers report everything the game's shaders use.
- Arc A series (A310 to A770) and the chips before Xe2 (those of Core Ultra
  100, for one): the start stops with
  `intel-card-without-64-bit-atomics-on-typed-views`, which some of the game's
  shaders use. The Arc A also lacks the second resource heap tier.

What the card and Windows need: Resizable BAR on, in the firmware (without it
the start stops with `gpu-upload-required`), and a current driver.

What to send: the line that starts with `start:`, the whole `STRICT STOP`
report, and the log file.

### Special builds

`RUSTFLAGS` must repeat `-C target-cpu`. In PowerShell, for this computer's
processor only (do not give such a build to others):

```powershell
$env:RUSTFLAGS = "-C target-cpu=native"; cargo build --release
```

A profile-guided build (PGO) needs `rustup component add llvm-tools`. Build with
`-C target-cpu=x86-64-v3 -C profile-generate=<folder>`, play a normal session,
merge the files with `llvm-profdata merge -o merged.profdata <folder>`, then build
with `-C target-cpu=x86-64-v3 -C profile-use=<full path>/merged.profdata`. Do not
measure the frame rate with the first of the two.

## Warming the shader and pipeline caches after a translator change

A change to the code in `crates/enginehook-decompiler/src`, other than to comments,
makes the next start translate every shader again. Pipelines whose shaders came
out different are compiled again too. This takes minutes. A change to a row of
`crates/enginehook-shader-tuning/src` redoes the shaders the row is for and no
other: seconds. You can do either ahead of time, without starting the game:

```powershell
cargo build --release
target\release\enginehook.exe prewarm <game folder>\game_scarlett_master.exe
target\release\enginehook.exe prewarm <game exe> --limit 200   # a quick test
```

`prewarm` does the same work as the first start and shows the same progress, in the
same order (the launcher's **Prepare now** runs it too):
archives, textures, shaders, then the pipelines that the game asked for in earlier sessions. It
loads no game code. At the end it prints what was compiled, what was already
there and what was skipped, with the reason.

- It needs the game closed: only one of the two runs at a time on the same data.
- Use the same `enginehook.exe` that you play with: the driver keeps a separate
  cache for each program.
- `--limit N` takes only the first `N` pipelines and their shaders. The next start
  still does the rest.
- `--dry-run` only counts the textures that are missing.
- `--fresh-driver-cache` starts an empty driver cache and compiles every pipeline
  again (this can take 15 minutes or more). This frees the space taken by old
  builds.
- `enginehook repack` is a command of its own, without the game's path: it puts what an earlier version
  converted into today's form, in place. It can be stopped at any time and run again.
- The last lines say how many entries the driver's cache files hold. The list a
  release brings fills about 70,000 in one. Past 131,072 the driver takes 256 MB more
  RAM. That is only said, but after `--fresh-driver-cache` it ends as the error
  `driver-cache-over-index`.

## Tests

Run the tests of the crate you changed, for example:

```powershell
cargo test -p enginehook-core
cargo test -p enginehook-seam
cargo test -p enginehook
```

`cargo test` replaces `target/debug/enginehook.exe` with a build of its own, which
refuses to play or prepare (`test-build`). Run `cargo build` afterwards.

All of them run on the software adapter of Windows. No test, example or bench
opens the graphics card, whatever the command: the few that need it are listed as
`ignored, needs the card`, and even with `--ignored` they fail by name until
`ENGINEHOOK_CARD_TEST` names that one test.

```powershell
cargo test -p enginehook-d3d12
```

Tests marked `#[ignore]` are run on purpose, one at a time, with
`-- --exact --ignored <name>`. They are benchmarks, or they set something for the
whole process. For one that needs the card, close the game first and do not stop it
in the middle: this has left the driver in a state that only a restart cleared.

With `cargo-nextest` each test runs in a process of its own
(`cargo nextest run -p enginehook-seam`).

## Configuration

Everything has a place beside the program. To keep something elsewhere, name it in
`enginehook.toml` beside the program (`enginehook.example.toml` is an example) or
in an environment variable. The first one that is set counts:

| Folder | Order |
|---|---|
| data, everything the program writes | `ENGINEHOOK_HOME`, `data_dir`, `data/` beside the program |
| game data: the converted game and what is prepared for this PC | `ENGINEHOOK_GAME_DATA_DIR`, `game_data_dir`, the data folder |
| game, only read | the command's argument, `ENGINEHOOK_GAME_DIR`, `game_dir`, `game/` beside the program |

The keys are under `[paths]`. A relative path starts at the folder of
`enginehook.toml`. `ENGINEHOOK_CONFIG` names another settings file. The command
`enginehook config` says what chose each folder and changes nothing.

The game data folder holds `assets` (`textures`, `world`, `shaders`, `program`),
`compiled` (`pipelines`, `pipeline-lists`) and `temp`. Earlier versions called it the cache:
`cache/` in the data folder, `cache_dir` and `ENGINEHOOK_CACHE_DIR`. The first start of
this version renames those folders in place, without a copy, and writes
`game_data_dir` in `enginehook.toml`. The old names are still read, but never together
with the new ones. A file `enginehook` stays where the old folder was: it keeps an
earlier version from converting the whole game a second time. That version stops and
cannot create its folder. Delete the file when you do not use one any more.

| Refusal at that move | Meaning |
|---|---|
| `game-data-move-in-use` | a game or a preparation still uses the old folders |
| `game-data-in-two-places` | the same store is in the old place and in the new one; nothing was moved |
| `game-data-old-folder-is-a-link` | the old folder leads to another place: name that one with `game_data_dir` |
| `game-data-not-moved` | a rename failed; the next start goes on from there |
| `game-data-elsewhere` | the named folder's data went to the data folder, or the other way round |

For a program in cargo's `target`, "beside the program" is the folder
`EngineHook-play` beside the source code, because `cargo clean` deletes `target`.
A program anywhere else uses its own folder. To play from another folder, copy
`enginehook.exe`, the DLLs, `D3D12/` and `licenses/` there from `target/release/`.

### The list of pipelines of a release

`pipelines.list` beside `enginehook.exe` is what a new player's first preparation
compiles. It is not in the
repository. Make it anew for each release, last of all:

1. Let the program that is to be released finish a preparation on the data folder of
   the test runs. Its answers say which listed pipelines are of this build.
   Do it with every screen effect on (`effect_* = on`): a preparation without one makes other
   shaders of the final image, and the list would come out without those pipelines. Step 2
   refuses such a folder (`shipped-list-screen-effect-off`): turn the effects on and prepare again.
2. Close the game and:
   ```powershell
   cargo run --release -p enginehook-d3d12 --example pipeline_list -- `
     make amd-ags <BLAKE3 of the title's executable> pipelines.list <game data folder>
   ```
   `amd-ags` is the kind of card the folder was prepared on, as the `start:` line has it
   (`standard` for one of a Linux PC). More game data folders may follow: their lists are joined. They are only read.
3. Read the counts it prints (`show amd-ags <file>` prints those of a file) and put the file
   beside `enginehook.exe` in the archive: one list serves every kind of card.

An old list does no harm but helps less: a change of the shader translator, of the
way linked mesh shaders are named, of the root signatures EngineHook derives or of the
source key's format leaves records in it that nothing asks for, or whose shader is
not found and is skipped by name. A list made for another build of the game is not
taken.

If the data folder cannot be written, the program stops and says so; it never
uses another place instead. It also refuses a data folder inside the source code
or a build folder, and a data or game data folder inside the game folder
(`data-folder-in-game-folder`), where it writes nothing. To go on, move EngineHook's
own files (`saves`, `settings`, `assets`, `compiled`, `logs`) to another folder, leave the
game's, and name that folder; when the program itself is in the game folder, move
the program out with them. The folder names are in `crates/enginehook-host/src/layout.rs`.

`[shaders.savings]` in the same file turns single passes of the shader translator on
or off, for tests: `neighbours = false`. Only passes that make a shader cheaper and
leave its values alone can be named; the list, with the drivers each is on for, is
`crates/enginehook-decompiler/src/savings.rs`, and a wrong name stops the start and
lists them. Each choice keeps a set of translated shaders of its own.

The tunings of single shaders (`crates/enginehook-shader-tuning`) are named in the same
table. A change of one translates only its own shaders again. Three are off unless asked for,
because they gained nothing on the card: `sun-march`, `step-reads-cloud` and
`step-reads-clear`, all for the march through the fog. A fourth, `moving-light`, is off because
it changes the picture: the fog in lights that move, with less of its pattern. The log says at the
start which tunings run (`shader tunings in force`).

`gpu_events = true` under `[diagnostics]` names the game's passes and EngineHook's own
work for a GPU profiler ([GPU events](gpu-events.md)). `gpu_validation = true` there is
for a diagnostics build.

The site tables are data: `crates/enginehook-adapter/sites/<seam>.toml`,
compiled into the binary; there is no override file or environment variable.

## Linux

EngineHook works on Linux through Proton.

The build needs a few more tools:
[`cargo-xwin`](https://github.com/rust-cross/cargo-xwin) (the Windows libraries and
the linker), `clang`, Wine (it runs the shader compiler), `curl` and `unzip`.

```bash
cargo install --locked cargo-xwin
rustup component add llvm-tools
cargo xwin build --release --target x86_64-pc-windows-msvc
```

Add options with `--features`, as on Windows. A build without `--target` stops,
because it would be for Linux.

The program is `target/x86_64-pc-windows-msvc/release/enginehook.exe`. Start it with
Proton; nothing else is needed. Plain Wine does not do: it has another Direct3D 12. A
Linux path is written `Z:\home\...` in `enginehook.toml`.
