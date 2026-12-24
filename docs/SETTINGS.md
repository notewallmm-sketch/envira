# Settings

Envira has three places where choices live. Only the launcher writes them.

## Launcher options (`options.ini` beside the game)

| key | values | notes |
|-----|--------|-------|
| `resolution` | `1920x1080`, ... | output size passed at launch |
| `frame_rate` | `30`, `40`, `60`, `120` | cap; the launcher UI also reads this |
| `stream_budget` | `default` or MiB | streamed-texture budget |
| `runner` | `current` or `next` | `next` uses `Envira-Next.exe` |
| `timing` | `on` / `off` | adds card timing lines to `play.log` (~1 ms/frame) |

`launch.ps1` passes `--card-budget 7200` MB (8 GB cards; target is about 6.5 GiB
after margin and DLSS-FG headroom).

## Game settings (`data/<title-id>/settings.ini`)

Written by the game settings screen. Envira keeps the graphics choices the player
made; frame generation stays at 2x for base-frame stability on this card. Any
performance tuning done by Envira changes defaults/runtime only when stated in the
patch ledger.

## Runtime switches (environment, set in `launch.ps1` or per session)

Common Envira ones:

- `ENVIRA_LIGHTING_SPLIT=0`, `ENVIRA_P11_SPLIT=0` — keep the subrender lighting
  and phase-11 splits off (0.7.7 default; 0.8.0 turned them on).
- `ENVIRA_COMPACT_GOVERNOR=0` — restore upstream compaction thresholds;
  numeric overrides `ENVIRA_COMPACT_SPARSE_MILLI`, `ENVIRA_COMPACT_MOST_REFUSED`,
  `ENVIRA_COMPACT_MOST_TEXTURES`, `ENVIRA_COMPACT_MOST_MB`.
- `ENVIRA_LOCAL_SHADOW_ISOLATION=0` — opt out of private depth views for stray
  shadow-pass clears.
- `ENVIRA_DSTORAGE_CACHE_GB` (cap for the BCPack cache, default 256 GiB),
  `ENVIRA_DSTORAGE_ZLIB_CAP_MB` (default 8192).
- `ENVIRA_FRAME_RATE` — 1..1000 override.
- `ENVIRA_DEBUG*` style diagnostics: `ENVIRA_CARD_TIMES` (per-frame card timing
  breakdown, on with `timing = on`), `ENVIRA_MEM_LOG`, `ENVIRA_PSO_ACTIVITY`.

Do not turn on `ENVIRA_SCOPED_BARRIERS`, `ENVIRA_RT_SCOPED_BARRIERS`,
`ENVIRA_RT_PREBUILD_MEMO`, `ENVIRA_ASYNC_COMPUTE`, `ENVIRA_CARD_PRELUDE`,
`ENVIRA_TEXTURE_ASYNC_UPLOAD` on this line: they measured worse (CardWait
freezes between 3 and 20 s) and are off in the launcher.

## Reading a session

`logs/play.log` gets a summary once per second: fps, ms/frame, prep/copy time,
draw count, dropped draws. Every 32 s it adds a `card memory summary` (use, budget,
target, pools, copies/SLAB/RT, movement, drops, no-room, pressure level). With
`timing = on` it adds card time by zone. The launcher's History reads the same
numbers into FPS and frame-time graphs.
