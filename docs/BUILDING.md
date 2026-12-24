# Building and staging

## Toolchain

- Rust toolchain pinned by `rust-toolchain.toml` (workspace uses edition 2024)
- Visual Studio Build Tools, Desktop C++ x64 workload, Windows SDK
- DirectX Shader Compiler. Set `DXC` to `dxc.exe` (or have it on `PATH`)
- Windows only for the full release build

```powershell
cargo build --release -p envira
```

The release exe lands at `target\release\envira.exe`. `.cargo/config.toml` sets
`target-cpu=x86-64-v3` (AVX2, BMI2, FMA); machines below that need the line
removed before building.

## Shop staging layout

Not part of the repo; local to the machine that runs the title:

```
EnviraGame\
  bin\Envira-Next.exe        staged runner (new test build)
  bin\Envira.exe             fallback runner
  bin\launch.ps1             reads options.ini, starts the runner
  bin\shader-replace\        replacement shaders (keep aligned to the official pack)
  options.ini                launcher options
  data\<title-id>\settings.ini
  cache\                     pipelines, blobs, shaders, dstorage, images
  logs\play.log              runtime log (per launch, then archived)
```

- `Envira\` holds the Electron launcher UI.
- Always back up the current `Envira-Next.exe` before staging a new one:
  `backups\Envira-Next-pre-<patch>-<timestamp>.exe`.
- The game must not be running while files in `bin\` change; its exe is locked.
- Do not run a staging build during a measured session (CPU contention).

## Shader cache notes

- `shader-replace` is the official pack for the merged upstream version: a mid-line
  set of 184 files at v0.9.1. Point at the pack directory directly (no copying
  inside `cache\shaders`).
- `crates\envira-formats\src\bcpack\bcpack.rs` is a cache key input: keep it
  byte-identical to the matching upstream release or the dstorage cache is
  invalidated. The fork keeps upstream's `LARP_BCPACK_OLD_BC7` spelling there for
  that reason.
- A translator change makes the first launch translate all profiles once and
  shed the old blobs; keep `cache\` between builds unless you intentionally want a
  cold cache. Removing old `blobs-windows-v1-*`, old shader generations and
  dead launcher image caches is safe and recovers tens of GB.

## Testing

```powershell
cargo test --release -p envira-shader
cargo test --release -p envira-gpu  --lib
cargo test --release -p envira-hle  --lib
cargo test --release -p envira-loader --lib
```

The shader crate is the fastest meaningful gate for translator and shader-pack
changes. GUI/D3D12 allocation tests are marked `ignored` and need a live device.

## PGO (optional)

`pgo.ps1` in the shop builds an instrumented `-C profile-generate` runner with
`--features pgo-flush` (flushes counters every 30 s), takes one training session,
then rebuilds with `-C profile-use` and stages it. `rustup component add
llvm-tools-preview` supplies `llvm-profdata.exe`. Judge nothing from the
instrumented session; the `-use` build is the one to measure.
