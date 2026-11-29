# Patch notes — stable 30 FPS / texture-safe profile

Date: 2026-11-29

## Permanent changes

- Added a literal `--quality <low|medium|high|ultra>` key to `victory play`.
  - `low`: 960x540 Series S scene + DLSS Performance, RT off, no frame generation, extra performance margin.
  - `medium` (**default**): stable 30 FPS target, Series S 1280x720 scene + DLSS Quality → 1920x1080 Full HD output, RT off, no frame generation, synchronized textures, GPU detiling, shader preload, strengthened VRAM/RAM/streaming defaults.
  - `high`: full-detail rendering + title ray tracing, no 30 FPS guarantee on an 8 GB GPU.
  - `ultra`: highest available image-quality profile + title ray tracing, no 30 FPS guarantee on an 8 GB GPU.
  - Explicit `--set KEY=VALUE` still wins over profile defaults; a non-default explicit `--dlss` still wins over `--quality` DLSS selection.
- Changed `victory play` defaults:
  - `--quality` default `medium`.
  - `--dlss` default `quality` (unless `--quality low` selects `performance`, or `--dlss` is explicitly set).
  - `--fps` default `30`.
- Stable pipeline/texture profile baked in:
  - `VICTORY_PIPELINE_COMPUTE_WAIT=0`.
  - `VICTORY_HELD_FRAME_MS=33`.
  - `VICTORY_PIPELINE_WAIT_MS=8`.
  - `VICTORY_COMPUTE_FIRST=1`.
  - `VICTORY_COMPUTE_AHEAD=16`.
  - `VICTORY_PIPELINE_NOW_FIRST=1`.
  - `VICTORY_TEXTURE_NO_WAIT=0`.
  - `VICTORY_EXACT_NO_WAIT=0`.
  - `VICTORY_GPU_DETILE=1`.
  - `VICTORY_TEXTURE_CATCHUP=1`.
  - `VICTORY_TEXTURE_STAGE_MS=24`.
  - `VICTORY_KEEP_RAM_GB=10`.
  - `VICTORY_CARD_ROOM_FOR_TARGETS_MB=768`.
  - `VICTORY_TEXTURE_FIRST_UPLOAD_MB=512`.
  - `VICTORY_TEXTURE_ROOM_PERCENT=94`.
  - `VICTORY_BVH_BUILDER=0` for `medium`/`low`; `1` for `high`/`ultra`.
  - `VICTORY_BVH_MISS=1` for `medium`/`low`; `0` for `high`/`ultra`.
  - `VICTORY_AMBIENT=0.8` for `medium`, `0.5` for `low`, `1` for `high`/`ultra`.
  - `VICTORY_AMBIENT_SPECULAR=0` for `medium`/`low`, `1` for `high`/`ultra`.
  - no `VICTORY_FRAMEGEN`, `VICTORY_FRAMEGEN_X`, or `VICTORY_FSR_FRAMEGEN` by default; `VICTORY_MFG_UNLOCKER=0`, `VICTORY_FORCE_MFG_RTX40=0`.
  - `VICTORY_DLSS_PRESET=default` for `medium`, `default` for `low`, `auto` for `high`/`ultra`.
  - `VICTORY_FULLSCREEN=1`.
- Frame pacing uses `VICTORY_FRAME_INTERVAL_US=33333` for `--fps 30` and patches the title's own frame-rate sites to 30 FPS when `VICTORY_TITLE_FPS` is not explicitly overridden.
- Quality profile selection is preserved across automatic F1 restarts (`--quality ...` is included in restart arguments).

## Recommended `medium` profile

```cmd
zane.exe play "D:\Games\americas\Game\game_scarlett_master.exe" --quality medium --fps 30 --preload
```

`medium` is the default, so `--quality medium` is optional. `zane.exe` with no command on a `game_scarlett_master.exe` beside it uses `victory play`; the profile still applies. F1/F3 remain available in game.

- `medium`: Series S + DLSS Quality, 1280x720 scene → 1920x1080 output, 30 FPS cap, RT off, no frame generation, texture safe.
- `low`: 960x540 + DLSS Performance for additional performance.
- `high`/`ultra`: image quality + ray tracing; not a guaranteed 30 FPS profile.
- `--set VICTORY_TEXTURE_NO_WAIT=0` is the safe default; do not use `VICTORY_TEXTURE_NO_WAIT=1` when investigating texture corruption.
- `--set VICTORY_BVH_BUILDER=0` disables title ray tracing.
- `--set VICTORY_FRAMEGEN=0` leaves frame generation off.

DLSS requires NVIDIA Streamline/DLSS files. `VICTORY_STREAMLINE_DIR` can point to the signed SDK `bin\x64`. Without those files, `victory` falls back to title/own upscaling; DLSS-specific visuals cannot be claimed.

## Analysis performed

- REA CLI 6.10.1 inspected `game_scarlett_master.exe`, `victory.exe`, `victory-3d-rtx-pareto-residency.exe`, and FidelityFX Xbox DLLs.
- Ghidra 12.1.4 + JDK 25 verified healthy. `rea decompile-all` was attempted on the current `victory.exe` with `REA_GHIDRA_STARTUP_TIMEOUT_MS=1800000`; it did not complete and did not produce a `decompile-journal.jsonl`, so no claim of complete function-by-function decompilation is made.
- The source repository itself was analyzed; current source has the pipeline, texture, streaming, DLSS, RT, and frame-pacing code.
- `game_scarlett_master.exe` SHA-256 remains `E95020B2FA4A721DB3DF59FDECF75621730AC559D8835252F6C3B658D5A08993`; no game asset or original title executable is patched in the repository.

## Verification

- `cargo test -p victory --locked`: **81 passed, 0 failed** after adding `--quality`.
- `cargo build --release --locked -p victory`: **success**.
- Release `victory play --help`: `--quality` accepts `low`, `medium`, `high`, `ultra`; default `medium`; `--fps` default `30`.
- Final `D:\Games\americas\Game\zane.exe` `upscaler-check --device --validate --output 1920x1080`, `VICTORY_DLSS_MODE=quality`, signed NVIDIA Streamline 2.14.16 + DLSS 310.9.16 on RTX 4060: `Validated SR: mode=quality render=[1280, 720] output=[1920, 1080] iterations=12`, `Readback PASS: 2073600 finite RGB pixels`, `p50=1.649`, `p95=2.201`, `Streamline shut down: ok (0)`. This is a synthetic upscaler test, **not gameplay/FPS proof**.
- Local final game folder keeps original game assets + `game_scarlett_master.exe` + `zane.exe`; prior tests/launchers/REA outputs removed; one backup is `D:\Games\americas\Game-Backup-Once.zip`. The executable itself is not committed to this text-only Git repository.
- `cargo test --workspace --locked`: **not fully green**. `victory-formats` has three pre-existing BCPack BC7 parity failures (`oracle_parity_all_bc7_modes_rotations_subsets`, `oracle_parity_all_formats_and_strip_boundaries`, `oracle_parity_errors_and_noise`); this patch does not modify `crates/victory-formats`.
- `cargo xtask policy` (whole tree): **not green** due pre-existing `crates/victory-loader/src/heap_sites/frame_users.rs` `2022 hex digits in one run` violation; `cargo xtask policy --staged` is used for this patch.
- No real gameplay/60 FPS/Full HD screenshot validation was performed; 30 FPS stable/no visual artefacts is a target and requires an in-game test on the actual scene and hardware. Existing documented historical results are not proof for this new binary.

## Root causes addressed

The in-repo evidence identifies inline compute-pipeline creation as a major stall (`VICTORY_PIPELINE_COMPUTE_WAIT=0` + budgets), physical RAM/paging pressure, `VICTORY_TEXTURE_NO_WAIT=1` partial texture reads, `VICTORY_EXACT_NO_WAIT` semantics, `VICTORY_GPU_DETILE=1`, incomplete uploads/backlog, VRAM pressure, and the `HERO LEAD` aliasing case. `VICTORY_NAN_SCRUB=1`, `VICTORY_EARLY_DEPTH=1`, safe streaming, and complete synchronized uploads are enabled. Ray tracing and frame generation are disabled in `medium` because they are performance/visual-risk options.

No NVIDIA or AMD proprietary binaries, game assets, disassembly, shader dumps, or screenshots are committed to this repository.
