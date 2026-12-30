# Engine Hook Enhanced: downloads

**Update 3.2, new files from 30 December, with mods and DLC folder and default DLC entitlements built in. Latest build adds tree LOD/streaming patches, Sharper HUD, Frame maker NVIDIA DLSS choice and launcher updates. A test version.** NVIDIA builds of EngineHook 3.2 Enhanced.

| File | Processor |
|---|---|
| `Engine-Hook-Enhanced-AVX2.zip` | any AMD Ryzen, Intel from 2013 or newer |
| `Engine-Hook-Enhanced-Zen3.zip` | AMD Zen 3 or newer |
| `Engine-Hook-Enhanced-Zen4.zip` | AMD Zen 4 or newer (ROG Ally Z1 Extreme) |
| `Engine-Hook-Enhanced-Zen5.zip` | AMD Zen 5 |

Not sure? Take AVX2. A build for a newer processor than yours closes without a message.

Complete packages: unpack the whole folder, run `GET-FILES.cmd` for DLSS and Ray Reconstruction, then `enginehook.exe`. The built-in XStore hook now grants the pack's two add-ons (`9PN4LLBR8RCH` Ultimate Edition Upgrade and `9PLVSSH8849X` Vintage Vice City Pack) by default, with no mod or setting needed. Setting `ENGINEHOOK_OWNED` (or `LARP_OWNED`) replaces that default; an empty value grants none.
The zips come with `xinput1_4.dll` and a `mods` folder from EngineHook-RR V1.0 (ViceHook, Kerosene, `xstore-durables.dll` with `durables.txt`, GTA+/account plugins). Start `enginehook.exe --no-mods` or set `ENGINEHOOK_VICEHOOK=0` to leave mods out.
NVIDIA's files and game files are not included. Source: branch `main`. Licence: GPL-3.0-or-later; credits in NOTICE. Mod licences are in `mods\licenses\`.
