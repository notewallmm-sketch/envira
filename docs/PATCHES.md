# Patch ledger (public summary)`n`nEnvira own version: 0.3.1 (super alpha, runtime based on upstream VODKA v0.9.1).

Every Envira change gets a number. The full shop ledger lives with the private
working tree; this is the public summary of the current line.

## Lineage upgrades

| # | What |
|---|------|
| #0364 | Upgrade tree to upstream v0.7.7 (forward merge, rebrand, fork carries, tests) |
| #0367 | Upgrade tree to upstream v0.8.0 (runtime/stability/shader/settings taken; old Envira overlay/F10 menu kept) |
| #0369 | Upgrade tree to upstream v0.9.1 (same rule; DLSS INT8 RR, smooth pacing, streaming drain, script guards) |

Upstream releases absorbed several Envira fixes along the way: host zero on
promoted CBV rows (#0362 / upstream #3213), paired cascade shadow routes
(#0363 / upstream #1208), stacked feature reserve (#3351), VRAM/8 GB work.

## Stability / crash

- **#0361** upstream PR ports: VRAM feature reserve, local shadow isolation
  (`ENVIRA_LOCAL_SHADOW_ISOLATION=0` opt-out), root-binding invalidation, frame
  batch take recovery, suspend routine logging.
- **#0366** compaction governor: sparse texture heaps up to 65% full, under-pressure
  move budget 48 MiB / 72 textures, refusal cap 12 (`ENVIRA_COMPACT_GOVERNOR=0`
  restores upstream defaults; `ENVIRA_COMPACT_SPARSE_MILLI`,
  `ENVIRA_COMPACT_MOST_REFUSED`, `ENVIRA_COMPACT_MOST_TEXTURES`,
  `ENVIRA_COMPACT_MOST_MB` tune each).
- **#0369 crashfix** GameInput device id is 6 bytes (`envira`); a 4-byte slice
  caused a stack-buffer panic / `0xC0000409` during startup.
- Fork carries in the tree: null-entity guard, `SetErrorMode`, soft-memory relief,
  10 s suspend deadline, panic fences on execute/present, memory watchdog,
  `F3`/`F9` performance key, Ink overlay default, "Envira pipelines" row.
- v0.9.1 also brings upstream's script crash guards (`+0x3de5030`, `+0x4aad563`),
  DirectStorage barrier/storage protection, off-lock GPU cleanup and DRED
  improvements.

## Shader / visual

- **#0358** replacement-shader contract (0.7.6) — kept as bytes in later packs.
- **#0360 / #0365 / #0368 / #0370** shader-replace packs aligned to official
  0.7.6 / 0.7.7 / 0.8.0 / 0.9.1 (v0.9.1 pack: 184 files; NVIDIA program table
  unchanged, six replacement shaders rebuild).
- **#0362** host zero on promoted constant-buffer rows on NVIDIA graphics stages
  (clothing/plate flicker, upstream #2396).
- **#0363** five additional tiled cascade shadow routes moved to paired lanes.

## Runtime switches that measured good

- `ENVIRA_LIGHTING_SPLIT=0`, `ENVIRA_P11_SPLIT=0` — keep the 0.7.7 opt-in split
  defaults off (upstream 0.8.0 turned them on by default; on this card the
  highway/ shootout frame time got worse with them on).
- `ENVIRA_COMPACT_GOVERNOR` — on by default; see #0366.
- The six experimental GPU switches tried in 0.8.x (`ENVIRA_SCOPED_BARRIERS`,
  `ENVIRA_RT_SCOPED_BARRIERS`, `ENVIRA_RT_PREBUILD_MEMO`,
  `ENVIRA_ASYNC_COMPUTE`, `ENVIRA_CARD_PRELUDE`,
  `ENVIRA_TEXTURE_ASYNC_UPLOAD`) caused multi-second `envira-relay CardWait`
  stalls and were turned back off.
