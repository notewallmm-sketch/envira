# Envira runtime source

Envira 0.3.1-alpha runtime source, built off the GTA 6 PC port community line (GTA 6 ports / VODKA).
This directory is a snapshot of the Envira fork tree (branch `envira-0.9.1`, commit 7543b314) that the
alpha `Envira-Next.exe` was built from. It is not the upstream VODKA history; the upstream base is
v0.9.1 — see `docs/UPSTREAM-CHANGELOG.md` and the main repo `CREDITS.md`.

Layout: `apps/envira` (front end), `crates/envira-*` (runtime crates), `shaders/` (replacement shader
sources + pack README), `docs/`, `scripts/`, `linux/`, `third-party/`.

Build (Windows x64, AVX2): install the pinned Rust toolchain, VS Build Tools C++ x64, Windows SDK and
DXC, set `DXC` to `dxc.exe`, then from this folder:

```
cargo build --release -p envira
```

The runner is `target/release/envira.exe`. Dependencies: see `Cargo.toml` / `Cargo.lock`.
License: GPL-3.0-or-later (see `LICENSE`).

Not included here: game files, the Electron launcher UI source (separate, pending license header
cleanup), build outputs, caches, logs, keys, or any local shop scripts.

Alpha differences from upstream are listed in the main repository `docs/PATCHES.md` and
`RELEASE-NOTES.md`.
