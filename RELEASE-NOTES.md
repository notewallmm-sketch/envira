## Envira 0.3.1-alpha - Super Alpha

First public alpha of **Envira 0.3.1**, built off the GTA 6 PC port community line
(GTA 6 ports / VODKA). Windows x64. Expect bugs.

### Download

- **Envira-Setup.exe** (about 303 MB) - installer with the new Envira launcher UI:
  presets, History graphs (FPS + frame times), in-game overlay and crash popups.

### What it installs

- `C:\xtrace\Envira` - Envira launcher (Electron UI)
- `C:\xtrace\EnviraGame` - runtime based on upstream VODKA v0.9.1: `Envira-Next.exe` (verified
  `a05c7ff5...`), default configs, `shader-replace` pack (184 files)
- setup asks for your game folder (the one holding `game_scarlett_master.exe`)
  and never modifies game files. No game assets, saves, caches or keys are
  included.

### Alpha defaults

- 1920x1080, 30 fps cap, stream budget default, card budget 7200 MB
- lighting and phase-11 splits off (kept at the 0.7.7 defaults; measured better)
- DLSS frame generation 2x, DLSS Quality; the confirmed setup for 8 GB cards
- `timing = off`; use `timing = on` in `options.ini` for card timing lines
- experimental GPU switches (`SCOPED_BARRIERS`, `RT_SCOPED_BARRIERS`,
  `RT_PREBUILD_MEMO`, `ASYNC_COMPUTE`, `CARD_PRELUDE`, `TEXTURE_ASYNC_UPLOAD`)
  are OFF - they caused multi-second freeze stalls on this line

### Included from upstream v0.9.1

- smooth frame pacing, FIFO streamed-texture draining + streaming guard
- Ray Reconstruction water/night fixes, DLSS INT8 RR path
- script crash guards, DRED/device-removal improvements, 8 GB VRAM work
- rebuilt replacement shaders (official v0.9.1 pack)

### Envira carries

- stability: null-entity guard, crash helper / frame-batch-take recovery,
  `SetErrorMode`, soft-memory relief watchdog, 10 s suspend grace with routine
  logging, panic fences, GameInput id fix (`0xC0000409` stack-buffer crash fixed)
- VRAM/streaming: stacked feature reserve, local shadow isolation, texture-heap
  compaction governor (`#0366`; `ENVIRA_COMPACT_GOVERNOR=0` for upstream defaults)
- NVIDIA shader fixes kept from the fork line; F3/F9 performance panel, black
  and white (Ink) overlay, F10 menu, "Envira pipelines" row, nvprofile CLI,
  compile governor
- launcher: 120 fps cap option, History, overlay, presets, crash popup

### Known limitations

- super alpha: potential crashes/freezes; logs + crash archives are saved in
  `C:\xtrace\EnviraGame\logs`
- unsigned exe; SmartScreen/Defender may warn. The bundle does not ship the
  unsigned `dxgi.dll` trainer proxy or Menyoo, so no antivirus exclusion is
  needed for the base alpha.
- requires Windows x64 with AVX2 (x86-64-v3). Needs Visual C++ runtime
  (`msvcp140.dll`, `vcruntime140*.dll` are bundled in `bin\`)
- first start prepares shaders and takes longer; the cache in
  `C:\xtrace\EnviraGame\cache` can be kept between runs
- no game files included; single-player use only; GPL-3.0-or-later (see repo
  LICENSE/CREDITS/NOTICE)
- not affiliated with Rockstar Games / Take-Two

### Verify

`Envira-Setup.exe` sha256: `7d1ee92316c9790258de2c120834f54da3ad240ac992c312f58691e35729c78f`
