# Envira

Built off the **GTA 6 PC port** community line (GTA VI PC ports / VODKA):
a community fork and tuning shop for the GTA VI PC port on Windows — an
Envira-named runtime (Rust) with stability fixes, VRAM and streaming tuning,
NVIDIA-focused shader fixes, and an Electron launcher with its own black-and-white
overlay, performance panel and session History.

Envira is built on top of upstream [VODKA](https://github.com/skuza-oss/vodka) by
skuza-oss (mirror: https://git.vodka.build/skuza/vodka) and the forks it credits. It is not an official Rockstar build, contains no game files,
and is meant for single-player modding only.

## Download the alpha

Grab **Envira-Setup.exe** from the repository Releases (**v0.3.1-alpha**, Super Alpha).
It installs the new Envira launcher UI + Envira runtime (upstream base v0.9.1) into `C:\xtrace` and asks
for your game folder; no game files are included. Read RELEASE-NOTES.md
for defaults, known issues and the verification hash.

## Status

- Envira version: **0.3.1 super alpha**; runtime base: upstream VODKA v0.9.1, rebased forward each upstream release (never reverted)
- lineage: v0.7.1 -> v0.7.3 / v0.7.6 -> v0.7.7 -> v0.8.0 -> v0.9.1
- launcher: Envira Electron app (its own UI, presets, History view, pipeline strip)
- in-game overlay: Envira's own old-style overlay and F10 menu (kept intentionally)
- patch ledger: `#0358` to `#0370` (see `docs/PATCHES.md`)

## What Envira adds

- **Stability:** crash helper (null-entity guard, frame-batch-take recovery,
  inactive-queue fences), `SetErrorMode`, soft-memory relief watchdog, 10 s
  suspend grace with per-routine logging, unstoppable-panic fences on execute/present,
  GameInput id fix.
- **VRAM / streaming:** header feature reserve (`#3351`), local shadow isolation
  (`#3392`), texture-heap compaction governor (`#0366`), tuned card budget in the
  launcher, streaming drain and fan-out guards from upstream v0.9.x.
- **NVIDIA shader fixes:** host zero on promoted constant-buffer rows (`#0362`,
  clothing/plate flicker), paired-lane cascade shadow routes (`#0363`), six
  upstream-blessed replacement shaders per v0.9.x pack.
- **Controls:** F3 / F9 performance panel, black & white (Ink) overlay, F10 menu,
  launcher 120 fps cap option, menus and settings shown as readable panels.
- **Observability:** `logs/play.log` with hitch breakdowns, card memory summaries,
  card timing, and pipe/relay diagnostics; plus the launcher's session History.

## Source

The published runtime source for the alpha is in `source/README.md` (Envira runtime tree, upstream v0.9.1 base). Build outputs, caches, logs, game files and local shop scripts are not included.

## Layout

```
crates/
  envira-core      shared helpers, config, policy
  envira-deflate   zlib / deflate helpers
  envira-formats   BCn / bcpack / texture formats
  envira-game      title-facing settings and prompts
  envira-gpu       D3D12 host: queues, heaps, memory, overlay, DLSS/FSR/RT plumbing
  envira-hle       high-level emulation: DirectStorage, GameInput, storage, saves
  envira-loader    title loader, crash handler, guards, stacks
  envira-opus      Opus audio (AVX2 SILK)
  envira-pe        PE mapping helpers
  envira-pipeline  pipeline blob / manifest cache
  envira-shader    HLSL -> DXIL translator, shader cache keys
  envira-tracy     tracing glue
  envira-ultrawide resolution patches
apps/envira        Envira front end (run, translate, inspect)
shaders/           replacement shader sources and packs
launcher/          Electron app (the Envira launcher UI)
```

## Build (Windows)

Requirements: Rust toolchain pinned by `rust-toolchain.toml`, Visual Studio Build
Tools (C++ x64), Windows SDK, and a DXC compiler.

```powershell
cargo build --release -p envira
```

The runner is `target\release\envira.exe`; it is staged beside the game as
`Envira-Next.exe` and only started through the Envira launcher.

See `docs/BUILDING.md` for the staging layout and cache notes.

## Start here

- `docs/ARCHITECTURE.md` - crate map and runtime flow
- `docs/PATCHES.md` - why each Envira patch exists and what it touches
- `docs/SETTINGS.md` - launcher options and runtime switches
- `docs/BUILDING.md` - build, stage, test, shader pack
- `CREDITS.md` - upstream and third-party credits

## Credits and license

Envira is a modified version of VODKA (skuza-oss/vodka) and includes work credited
in `CREDITS.md`. Upstream and this fork are distributed under the GNU GPL, version 3
or later; see `LICENSE` and `NOTICE.md`.
