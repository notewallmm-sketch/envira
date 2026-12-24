# Architecture

Envira is a native Windows runtime that hosts the GTA VI PC port and layers its
own stability and performance work over the upstream VODKA stack. The launcher is
an Electron app; the game itself is started as `Envira-Next.exe` by `launch.ps1`.

## Runtime flow (high level)

1. **launcher** (`C:\xtrace\Envira` in the shop) imports the game into the Envira
   folder, writes `options.ini`, then starts `launch.ps1`.
2. **launch.ps1** reads `options.ini`/settings, builds the argument line (card
   budget, resolution, stream budget, timing switch, env switches) and starts the
   runner with stdout/stderr going to `logs\play.log`.
3. **loader** (`envira-loader`) maps the title image, installs guards/crash helper,
   and prepares the runtime.
4. **hle** (`envira-hle`) emulates the platform: DirectStorage reads/stores,
   GameInput, kernel/display, saves, lifecycle/suspend, menu settings.
5. **gpu** (`envira-gpu`) is the D3D12 host: command list recording and submit,
   barrier management, heaps/card memory/pager, descriptor and pipeline caches,
   DLSS/FSR/XeFG/Streamline/Reflex integration, ray tracing, and Envira's own
   overlay + F10 menu.
6. **shader** (`envira-shader`) translates the title's HLSL to DXIL and keys the
   on-disk shader cache; `shader-replace` allows byte-exact replacement shaders.
7. **engine glue** (`envira-pipeline`, `envira-game`, `envira-formats`,
   `envira-core`, `envira-ultrawide`, `envira-deflate`, `envira-opus`,
   `envira-pe`, `envira-tracy`) supports caching, settings, formats, audio,
   PE loading and diagnostics.

## Design rules

- **Forward only.** Upstream releases are merged into the Envira line; fixes are
  never reverted to old versions.
- **No unapproved graphics-setting changes.** Render-setting changes are proposed
  and A/B'd separately from code fixes.
- **One change at a time, measured.** Every change gets a patch number in the
  ledger so it can be discussed, kept or cut without affecting the rest.
- **Keep the Envira UI.** The launcher, overlay, F10 menu, naming and look are
  Envira's own; upstream UI rewrites are not taken wholesale.
