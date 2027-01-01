# Engine Hook Enhanced 3.3

**This is a test version.** It moves the whole fork onto the newest original EngineHook (3.4.0) and keeps our own features. Players have started it by now, but what is new in the newest zips was hardly played yet. If 3.2 runs well for you, copy your saves before you try this one.

**Zips replaced on 1 January.** To update, close the game and unpack the new zip over the old folder. Keep `data`.
- **New: DLSS 5 with the open-source file** ("Cleaned CUDA NR"), on RTX 20 cards and newer. How to turn it on is under "DLSS 5" below. Its settings are in F10 > Display: strength, clarity, contrast, colours, working size, and new **style**, **skin detail** and **auto mask**. They start at the values its developer recommends. The three new ones were not tried in the game yet.
- **PlayStation controllers:** the program stopped reading the controller while it sent rumble or light to it, for up to 0.1 seconds. It now keeps reading. Not confirmed by a player yet: if you had input lag, please say whether it is better.
- **Lighting on two threads**, on by default. It helps a little where the processor is the limit: about 2 FPS for one tester. Off: launcher > Game.
- **Building from source:** the build gets NVIDIA's DLSS files and the DLSS 5 file by itself, and makes the folder `EngineHook-play`. A file `play-folder.txt` gives that folder another name.
- A collab with **Volteone**, who helps develop Engine Hook Enhanced and makes EngineHook Revamped.

**In the zips since 31 December, evening:**
- **Fixed: the game stopped at its start** with `fsr4-patch-failed` (0xC0000409) on some PCs. It depended on where Windows put the game in memory, so with an older zip it can take several restarts of the PC until it works.
- **Fixed: "Smoother LOD changes" stopped the game at its start** with `title-fixes-site-bytes` (0xC0000409), on every PC. It and the fix "Trees at every distance" changed the same place in the game. With an older zip, leave the setting off.
- **Fixed: the RenoDX rows in HDR.** They put a second tone mapping over a picture the game had already finished: dark parts went black and bright parts lost half their light. Now nothing changes until you move a row.
- **HDR looks washed out?** The game is now told a real black, and your screen is told how bright the picture gets. If it still looks flat: F10 > HDR > **Tone mapper** to RenoDX, then raise **Black depth (flare)**. Not confirmed by a player yet, so please write what you see and add your log.
- **Fixed: ray traced sun and lamp shadows went back to the preset's** at the next start when you set them to High over Low with the PS5 Pro preset. Your choice now stays.
- **Fixed: DualSense and DualShock 4 did nothing in the game** although the PlayStation buttons showed. It happened when Windows had another controller too, also a virtual one that a program left behind. If yours stays dead at first, press a few of its buttons: after three presses that no other controller follows, it is taken. Not confirmed by a player yet. With an older zip: launcher > Controls > **PlayStation controllers** > Always.
- **DLSS preset "Auto" is lighter below 100 %:** Auto now picks the preset NVIDIA recommends for each quality: K from 57 % render scale up, M at 50 %, L below. Before, it took the heavier M everywhere under 100 %. It should cost less, most of all on RTX 20 and 30; how much was not measured. If you like M better, choose it under **DLSS preset**.
- **New: Telemetry log**, Full, Basic or Off, in the launcher under Game. The log stays on your PC, nothing is sent. Basic leaves out the speed and memory figures, Off keeps warnings and errors alone. Set it to Full before you report a problem.
- **3840 x 2160 is in the list on every monitor.** Before, only when the main monitor was 4K. On a smaller monitor it is sharper and slower.
- **New: Third person field of view**, 90 to 120 degrees, on foot and in vehicles: F10 > Game, or the launcher.
- **Gone: the PS5 Pro (Feroz) preset.** Who had it starts with Xbox Series X; what you changed by hand stays.
- The first start asks how to keep the game's files (since the afternoon's zips).

> **Warning: only the Xbox Series X graphics preset was tested.** Every other preset and graphics setting can break the picture, cost many frames or crash the game. The launcher says so before it starts the game, and has a button that puts only those settings back. Change one thing at a time.

Something wrong? Please write it under [Issues](https://github.com/codyrainy1/Engine-Hook-Enhanced/issues/new/choose) with your newest file from `data\logs`. Look into it first: it can hold your Windows name.

## Which zip do I need?

You need **one** zip. It goes by your **processor (CPU)**, not by your graphics card.

| Your processor | Download |
|---|---|
| **Any Intel** Core from 2013 (4th generation) or newer | `Engine-Hook-Enhanced-AVX2.zip` |
| **AMD Ryzen 1000, 2000, 3000, 4000** | `Engine-Hook-Enhanced-AVX2.zip` |
| **AMD Ryzen 5000** desktop, for example 5600X, 5800X3D, 5950X | `Engine-Hook-Enhanced-Zen3.zip` |
| **AMD Ryzen 6000** laptop | `Engine-Hook-Enhanced-Zen3.zip` |
| **AMD Ryzen 7000** desktop, for example 7600X, 7800X3D, 7950X | `Engine-Hook-Enhanced-Zen4.zip` |
| **AMD Ryzen 8000**, and **Ryzen 200** laptop | `Engine-Hook-Enhanced-Zen4.zip` |
| **ROG Ally, Legion Go** and others with **Ryzen Z1 or Z1 Extreme** | `Engine-Hook-Enhanced-Zen4.zip` |
| **AMD Ryzen 9000** desktop, for example 9600X, 9800X3D, 9950X3D | `Engine-Hook-Enhanced-Zen5.zip` |
| **AMD Ryzen AI 300, AI 400, AI Max** laptop | `Engine-Hook-Enhanced-Zen5.zip` |
| **Not sure, or not in this list** | `Engine-Hook-Enhanced-AVX2.zip` |
| **DLSS 5 ready to go**, AMD Ryzen 5000 and newer | `Engine-Hook-Enhanced-Zen3-DLSS5.zip` |

- **AVX2 works on every processor in this table.** The others are the same program, made for newer AMD processors. We have not measured how much faster they are.
- **It closes at once without a message?** The zip is for a newer processor than yours. Take AVX2.
- **Laptops with Ryzen 5000 or 7000:** the number can hide an older processor. If Zen 3 or Zen 4 closes at once, take AVX2.
- **Where do I see my processor?** Press Ctrl+Shift+Esc > **Performance** > **CPU**. The name is at the top right.

You also need Windows 11 64-bit, an NVIDIA RTX card with a recent driver, 32 GB of memory and your own copy of the game.

## DLSS 5

1. Take `Engine-Hook-Enhanced-Zen3-DLSS5.zip`, which has the file inside. Or, for any other version, unpack `DLSS5-file.zip` into your EngineHook folder, beside `enginehook.exe`.
2. Get NVIDIA's DLSS files: choose DLSS in the launcher, or run `GET-FILES.cmd`.
3. In the game: F10 > Display > upscaler **DLSS**.
4. **Ctrl+F3** turns DLSS 5 on and off. It is off until you do.
5. **F9** says how it stands: `+ DLSS 5` it runs; `DLSS 5 waits` there is no game picture yet, or no upscaler is on; `DLSS 5 refused` it failed, and the log says why.

- **It costs FPS:** about 6 to 10 ms a frame at 1080p on an RTX 3080, more at higher resolutions. A lower **DLSS 5 working size** makes it cheaper.
- **It needs graphics memory.** With 8 GB expect it to be tight.
- **Overclocked card?** Set it back to normal first. DLSS 5 works the card hard, and an overclock that holds in other games can crash the PC here.
- DLSS 5 together with frame generation was not tested.

## New install

1. Download your zip and unpack the **whole** folder, not into the game's folder.
2. Open `enginehook.exe`, choose the folder with `game_scarlett_master.exe` in it and follow the steps. It asks how to keep the game's files: **Full copy** (190 GB, recommended) or **Save space** (8 GB). Press **Go to Settings** if you want to set everything up first.
3. For DLSS, Ray Reconstruction and frame generation, choose them in the launcher. It gets the files from the makers' own GitHub pages and checks them.

The first start prepares the shaders. That takes a while and happens once.

## Update from 3.2

**Read this first: 3.3 gives the folders inside `data` new names. After its first start, 3.2 and older versions no longer start on that `data` folder.**

**To keep 3.2 as well (recommended):**

1. Unpack 3.3 into a **new folder on the same drive** as the old one.
2. Make a text file named `start-from.txt` beside the new `enginehook.exe`. Write the path of your old folder in it, for example `D:\Games\Engine-Hook-Enhanced-AVX2`.
3. Close the old version, then start the new one. It copies your settings, keys and saves, and uses the converted game files without taking up the 190 GB again. The old folder is not changed. You choose the folder of your game once more, and the launcher gets NVIDIA's files again.

From then on the two versions have separate saves.

**To replace 3.2:** close the game, copy `data\saves` somewhere safe, unpack over the old folder and **keep `data`**.

The converted game files stay. On NVIDIA cards the shaders of the last 3.2 build should stay too, so the first start only has a shorter preparation. Coming from an older build, it takes longer.

## What changed since the last 3.2 build

### From the original EngineHook 3.4.0

**Crashes and freezes repaired**
- Possible crashes when a script moves you somewhere else, when objects are placed, and after a change in the settings menu
- A possible freeze with more than 256 doors and windows near you, and one when a body falls in the middle of an animation

**Things that ran wrong at high frame rates**
- Ropes, waves in shallow water, raindrops on cars and people, and the game's countdowns now run at the right speed at any frame rate
- Phone photos no longer keep a white veil from the flash

**Picture**
- With trees at High or Ultra there is no empty ring any more between full trees and far ones
- Two lamps no longer draw their shadows into the same map
- Objects at the edge of the screen no longer go missing for a frame
- With ray tracing, the shadow on something that just appeared is smooth at once

Each of these has its own switch under **Fixes**.

**Launcher and settings**
- New page **Achievements**, and a **Mods** page with a switch for each mod
- **Low video memory** for cards with 8 GB and less, on by itself at a first start on such a card
- **Grass distance** and **Ground and surroundings**, for slower PCs
- F10 says for each graphics row what it costs, and marks what was never tested
- EngineHook's own keys can be changed or taken away under **Keys**
- The first start shows what holds it up, and how much of the processor it may use
- The settings files explain every line, and one wrong line no longer spoils the others

### New in this fork

**Game files**
- **You choose how the game's files are kept** (the DirectStorage cache). The first start asks, and you can change it later under Launcher > Settings > Preparation > **Game files**. Switching deletes nothing.
  - *Full copy, 190 GB (recommended):* least work for the processor in the game, but a lot of space and a long first start.
  - *Save space, 8 or 32 GB:* little space and a shorter first start, but more work for the processor, and textures can get sharp later when you drive fast.

**Launcher**
- Gets the files for DLSS, frame generation and FSR itself when you choose them
- **Custom resolution:** type a size of your own

**Picture**
- **Calmer tree shadows with DLSS** (F10 > Graphics > **Steady sun shadows**, on)
- **Fewer cars appearing on top of others:** the smoother change between near and far objects is now **off**, because players saw cars pop in with it. Switch: **Smoother LOD changes**. Not confirmed by a player yet.
- F9 shows real frames and displayed frames apart when frame generation is on

**Controls**
- **Button pictures follow what you use:** keys, Xbox or PlayStation, by what you pressed last. Or choose one kind in the launcher.
- The PlayStation pictures are drawn anew
- **F6** opens the Kerosene menu. Recording frame times moved to **F5**.

**Memory and crashes**
- More room in lists that could fill up and stop the game
- Cards with 8 GB and less: textures come down to what fits when the card is full, instead of slowing everything down
- A damaged VISE file no longer opens a Windows error box; the log says it

**Also different**
- One program for every graphics card. It accepts AMD cards too, but **we have not tested this fork on AMD**.
- F9 and the log show **Enhanced 3.3**

### Still here from 3.2

DLSS and DLAA, frame generation (NVIDIA, SM86, XeMFG), Ray Reconstruction, Max Ray Tracing (Beer RR), DLSS 5 sliders, Reflex, HDR with the RenoDX controls, console profiles, finer hair, sharper HUD, DualSense haptics and adaptive triggers, the R2 speed limiter, rumble strength, ultrawide, VISE, and the mods folder with ViceHook and Kerosene.

## Known problems

- Little played yet: anything can be worse than in 3.2
- On some Xbox pads a motor keeps running. Set F10 > Game > **Controller rumble** to Off and please send the log.
- Ray Reconstruction and Max Ray Tracing cost many frames, most of all on RTX 20 and 30
- Path tracing is not included
- A grainy picture after a long session was reported in 3.2. Film grain is off by default, but the cause is not confirmed.

Six of the automatic tests fail on the build PC every time, and one more now and then. Four need files that are not there and one trips over a long folder name. The other two make a small test program crash and wait 2 or 3 seconds for it to end; Windows seems to take longer than that on this PC.

## Check your download (SHA-256)

| Zip | SHA-256 |
|---|---|
| `Engine-Hook-Enhanced-AVX2.zip` | `0abb25b7e19d61c898223995a2e781a4eb1bd6e1274356afb7f2c98e5cb186e4` |
| `Engine-Hook-Enhanced-Zen3.zip` | `b5797909bac36d043a70861bc4620608cecf0fdf64293feedab5dd63a0d4f4c6` |
| `Engine-Hook-Enhanced-Zen4.zip` | `1d240c1d1cd06cedf34605d2d27474a1cb27077f237f9f12c7982ef9e1edaadd` |
| `Engine-Hook-Enhanced-Zen5.zip` | `e1b536233853f239eb51f3cfc59ded6886f6f8e02080ab02a0dbce2d4aebb805` |
| `Engine-Hook-Enhanced-Zen3-DLSS5.zip` | `c3aace2ba276a99fb0f6c60130cbfd41235931643618a8e07163e8364e2f86c1` |
| `DLSS5-file.zip` | `97db059bca818378e6eb294a22f2b0ee3a2ec12ffa212727c6e2c276ba1661f1` |
| `Engine-Hook-Enhanced-Zen3-DLSS5-Source.zip` | `5300582a9c646602563cb0b30bccad2815019a92f5ef77921e2d8cf2d33cb071` |

NVIDIA's files and game files are not included. `Engine-Hook-Enhanced-Zen3-DLSS5-Source.zip` is the source of these zips with the DLSS 5 file and a build script, for people who want to build it themselves. The mods folder holds programs of other people; `--no-mods` starts without them.

**Thanks** to the EngineHook team, to Volteone and everyone behind EngineHook Revamped, Darner, the makers of "Cleaned CUDA NR", nevardasilva (EngineHook-RR), Tequila, larp, ittrrr, Kam471, and all who send logs. Full credits: NOTICE. Licence: GPL-3.0-or-later. The source of this version is the branch `main` of this repository; GitHub's own "Source code" files below are of the first 3.3.
