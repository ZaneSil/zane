# Patch notes - texture-safe profile and the late-FPS investigation

Date: 2026-11-30
This change locks `VICTORY_LATE_WAIT=2` into `play`; the previous `9504fa22` warmed `-mask` pixel shaders and pipelines before gameplay. A later long-world bench showed the bound flights fix short runs but does **not** hold 30 FPS in the open world. No stable-30 claim is made for gameplay.

## Bench reads the world again, and a clean `VICTORY_FLUSH_SIFT` A/B

Three defects in `scripts\bench.ps1` were hiding the world and killing runs
(commit `f0f47d61`):

- The frame-line regex still expected `dropped N without a host pipeline`;
  the runner now writes `dropped N draws or dispatches (...)`. No line
  matched, so every run reported "the world never started" even when it did.
  The regex now accepts both wordings.
- The summary read `victory.log` with `[System.IO.File]::ReadLines`, an
  exclusive reader, and threw "file in use by another process" when the
  title still held the log at the end (a crash leaves its handler holding
  it). It now opens with `FileShare.ReadWrite` and retries up to 40 × 250 ms.
- `Watch-Log` opened the log with `Open/Read/ReadWrite` and failed the whole
  run when the title held it between flushes; a locked read now skips a tick.

With the regex fixed the earlier `warm3` log (same diag build) showed the
world plainly: median `196.9 ms` / `5.1 fps`, `73` frame lines, GPU
`101.5 ms`, copying back `38.9 ms`, preparing `73.6 ms`, `7560` draws.

A clean A/B with one fixed route (`0-40:W`), same seed and diag build, both
entering the `2000-3000` draws band:

| run | median ms | fps | preparing | GPU | copying back | draws |
|---|---:|---:|---:|---:|---:|---:|
| `route-ctl` (none) | 143.5 | 7.0 | 58.2 | 70.5 | 27.9 | 2513 |
| `route-sift` (`VICTORY_FLUSH_SIFT=1`) | 140.7 | 7.1 | 53.2 | 74.6 | 27.0 | 2175 |

The medians differ by `2.8 ms` inside overlapping IQRs (`141.6-144.6` vs
`139.1-145.8`): `VICTORY_FLUSH_SIFT` is **rejected**, no real gain. The
per-frame layer cost is flat across scenes (GPU `~70 ms`, copying back
`~28 ms`, preparing `~55 ms` at only `~2500` draws), so the surviving target
is that fixed submit/replay overhead, not `FLUSH_SIFT` and not the draws.

## Launcher window (Foxhound's shape, `apps/victory/src/launcher.rs`)

A double click on `zane.exe` now opens a settings window in the shape of
Foxhound's launcher: game folder (with a folder chooser), Profile,
Resolution, DLSS, Frame Generation, Frame rate, Display, Texture loading,
VRAM limit, Process priority, Preload shaders, and a "Further switches"
box (`NAME=value` per line, `VICTORY_` added when missing). Recommended
settings resets to the tested profile: medium / 1440 / DLSS Quality / 30 FPS
/ textures Auto / VRAM Auto / Display default / Frame Generation off /
preload on.

Play does no work of its own: it saves the choices to
`%LOCALAPPDATA%\victory\launcher.ini`, starts this same program with
`play <exe> --quality ... --res ... --dlss ... --fg-type dlss --fps ...
[--framegen N] [--preload] [--set ...]`, applies the chosen priority to the
child, and closes. The window's choices are the only overrides; the
`medium` profile in `play.rs` stays the base and its texture-safe switches
(`VICTORY_TEXTURE_NO_WAIT=0`, `VICTORY_EXACT_NO_WAIT=0`,
`VICTORY_GPU_DETILE=1`, `VICTORY_PRELUDE_UPLOADS=1`, `VICTORY_SHOW_AFTER=1`,
`VICTORY_LATE_WAIT=2`, `VICTORY_BVH_BUILDER=0`, `VICTORY_BVH_MISS=1`,
`VICTORY_KEEP_RAM_GB=0`, `VICTORY_LEVELS_ON_DEMAND=0`) are untouched unless
a choice on the window asks for one. Unit tests assert that the default
choices name none of them.

`play`, every other subcommand, `Run-Zane.ps1` and `scripts\play-foxhound.ps1`
are unchanged: they pass `play` explicitly, so no launcher appears.
`VICTORY_NO_LAUNCHER=1` makes a bare start run `play` directly, as before.
Verified on the installed `D:\Games\americas\Game\zane.exe` (15,799,296
bytes, SHA-256 `80CEC9A2038E5D1D51868FEBB26534F4BC9ED7D0059BC5002BF76FA3CD324CF1`):
Play spawned
`zane.exe play D:\Games\americas\Game\game_scarlett_master.exe --quality
medium --res 1440 --dlss quality --fg-type dlss --fps 30`, and the run's log
held the texture-safe profile above. `cargo test -p victory --locked`: 88
passed.

## Bounded flights (`VICTORY_LATE_WAIT=2`)

The 2026-11-30 01:36 gameplay run with the `-mask` warm build
(`victory-nvidia-play-20261130-013632-15808.log`) held 30 FPS at the start,
then regressed to 9-12 FPS after the world opened. The card was not out of
memory: `1441-2486 MB` of its own `7188 MB` budget at the collapse. The
regression was CPU/driver work per present. At `01:45:28` the log held
`12029` raw twins of buffer views, `267477` descriptor slots looked at,
`7437.9` new mirrored slots, `9141.2` new draw-table slots, `19.3`
submissions/frame, `36.9 ms` waiting for the card in submits, `79.9 ms` in
`229` lists, `304370` changed runs, and `2235.5` card steps in `2` threads.

The default without `VICTORY_LATE_WAIT` is stage 3 when `VICTORY_RELAY=2`
(`crates/victory-gpu/src/host.rs::late_stage`): every present becomes its own
flight. The number of lists and descriptor snapshots in the air grows until
the submitting thread, the relay thread and the card are all behind a rising
backlog. The masked-shader fix from `9504fa22` is still present and working
(`79` pixel `-mask` translations in the 01:36 run) but cannot hold this.

Fixed in `apps/victory/src/play.rs`:

- `SETTINGS` now sets `VICTORY_LATE_WAIT=2`. This keeps the relay and exact
  title/shader writes; only the present waits for its own card work before
  the next frame is sent.
- `MENU_LOCKED` includes `VICTORY_LATE_WAIT`, so an F1 saved value cannot
  restore stage 3. An explicit `--set VICTORY_LATE_WAIT=<n>` still wins.

Controlled validation with the installed `-mask` binary and
`--set VICTORY_LATE_WAIT=2`
(`victory-nvidia-play-20261130-015224-15920.log`): 45 frame windows,
`max 40.3 ms`, `min 30.4 ms`, `mean 33.2 ms`, `0` over 50 ms, `0` over 100 ms,
last 12 windows all `30.4-33.3 ms`. Card memory at the end was `1441 MB` of
`7188 MB`; descriptor work was `4.1` changed heap pages and `3482` slots
looked at per frame, with `0.0` new mirrored slots and `0.0` new draw-table
slots. The relay landed `3.0` flights/frame with `0.6 ms` card wait. The
run closed on `WM_CLOSE`, not a crash, with `0` pipeline failures.

Canonical validation with no extra `--set` was run twice.

`victory-nvidia-play-20261130-015929-16548.log`: 51 frame windows,
`max 51.2 ms`, `min 31.3 ms`, `mean 33.3 ms`, `1` over 50 ms, `0` over 100 ms,
last 15 windows all `32.3-33.3 ms`. Card memory at the end was `1457 MB` of
`7188 MB`; descriptor work was `4.9` changed heap pages and `4301` slots
looked at per frame, with `0.0` new mirrored slots and `0.0` new draw-table
slots; texture refresh was `2.3 ms/frame`. The relay landed `3.0`
flights/frame with `0.5 ms` card wait.

`victory-nvidia-play-20261130-020513-17412.log`, final installed binary: 51
frame windows, `max 111.9 ms`, `min 31.3 ms`, `mean 34.4 ms`, `1` over 50 ms,
`1` over 100 ms, last 15 windows all `31.3-33.3 ms`. The single long window
was at `02:05:31`, 18 seconds after launch, with `1 draw/frame` — a boot/menu
transition, not the world regression. Card memory at the end was `1440 MB` of
`7188 MB`; descriptor work was `5.1` changed heap pages and `5021` slots
looked at per frame, with `0.0` new mirrored slots and `0.0` new draw-table
slots. The relay landed `3.0` flights/frame with `0.6 ms` card wait. The run
closed on `WM_CLOSE` with `0` pipeline failures.

The bound did not survive a long world session. The 2026-11-30 08:01 soak
(`victory-nvidia-play-20261130-080155-7912.log`) ran for 71 frame windows and
held `30-34 ms` for several minutes, then ended in `192.2 ms`, `217.5 ms` and
`208.5 ms` windows. At the collapse the card held `6366 MB` of `7103 MB`,
committed memory was `21550 MB`, descriptors reached `764723` slots per frame,
texture refresh took `21.7 ms/frame` with `9.7 ms` waiting on remap, and the
relay held `37.0` flights with `136.1 ms` of wait. Eviction found only `6`
textures to release because `21831` idle-looking textures were pinned by
`a slot shaders pick by index shows them`. The run closed with `WM_CLOSE` and
`0 pipeline failures`.

The `VICTORY_TEXTURE_ROOM_PERCENT=88` variant
(`victory-nvidia-play-20261130-080946-19220.log`) is rejected: 73 windows,
`max 352.9 ms`, `mean 111.8 ms`, `65` windows over `50 ms`, `32` over `100 ms`,
and a tail around `89-93 ms`. It caused `368` texture searches per release at
`15.70 ms` each with `6561 MB` of `7169 MB` in use. The safe switches stay as
they are (`VICTORY_TEXTURE_ROOM_PERCENT=94`).

Checks: `cargo test -p victory --locked` **83 passed, 0 failed** plus `1` and
`2` in the other two harnesses; `cargo build --release --bin victory --locked`
finished. The build is clean of errors; warnings noted in this build are
pre-existing unused imports/variables/dead code in `victory-shader`,
`victory-loader`, `victory-gpu` and `victory`. Final installed `zane.exe`
SHA-256: `7086DF60A7A2549D90C6D86C682CA5E3E1FE906BCD304337F7D3B75D9103AAF3`
(the earlier `815B7168...` binary differed only in debug info after a test was
added to `play.rs`). The canonical launch path has no extra `--set`; the
profile carries the switch itself. No screenshot-by-screenshot visual review
was performed; the texture-safe switches are unchanged.

## Long-world diagnosis (2026-11-30 08:20-09:36 UTC)

The short canonical runs were menu/transition runs, not world runs. A bench
script was changed to choose the world's draw threshold and to drive the menus
into the boat scene (commit `92c002a0`, “Let bench choose the world's draw
threshold”). The world begins around `3480-4261` draws/frame and runs at
`9-12 FPS` in every switch variant tried. Raw log comparison used only lines
with `>=500` draws/frame.

| run | world windows | median ms | last 8 windows (ms) | result |
|---|---:|---:|---|---|
| `20261130-083142-late2-world2` (baseline) | 162 | 94.2 | `91.7,92.7,89.9,91.1,94.9,137.4,108.3,118.7` | late regression reproduced |
| `20261130-084829-noraw` (`VICTORY_RAW_VIEWS=0`) | 70 | 126.8 | `95.6,94.4,91.5,95.8,93.8` | worse; rejected |
| `20261130-085638-room92` (`VICTORY_TEXTURE_ROOM_PERCENT=92`) | 69 | 127.6 | `93.4,100.1,95.3,98.7,94.4,94.6,98.9,96.4` | worse; rejected |
| `20261130-090452-noheapsync` (`VICTORY_HEAP_SYNC=0`) | 69 | 122.6 | `93.1,93.1,89.1,93.2,89.6,92.4,95.0,90.3` | no gain; rejected |
| `20261130-091311-perf540` (DLSS Performance) | 71 | 116.5 | `85.5,82.3,83.5,84.7,82.7,86.6,82.6,83.7` | ~8 ms better only; bottleneck is CPU/landing |
| `20261130-092122-nocsteps` (`VICTORY_CARD_STEPS=0`) | 70 | 143.9 | `109.1,111.8,106.3,106.9,103.0,107.6,105.3,108.0` | worse; rejected |
| `20261130-092944-frontsift` (`VICTORY_FRONT_SIFT=1`) | 69 | 118.3 | `95.3,96.5,98.0,97.4,97.2,92.3,92.6,97.5` | no gain; rejected |

`VICTORY_LIGHT_REFRESH` is on. A representative submission at `08:46:40` shows
`24.5 ms` in list steps (`15.4 ms` in `57` flushes of `8866` spans, `7889` of
them known to copy nothing), `12.3 ms` in snapshots, `23.0 ms` in card-memory
copies, and `37.3` relay flights/frame. Lowering DLSS scene scale does not
move the frame rate with the described magnitude, so the remaining work is in
the layer's submit/landing path, not the GPU. No switch from this table was
added to the profile.

## Sample-mask pipeline warm-up (performance)

The 2026-11-29 23:57 gameplay run (`victory-nvidia-play-20261129-235736-9916.log`)
had 305 frame-time windows: 86 at `<=35 ms`, 126 at `50-100 ms`, 93 above
`100 ms`. The slowdown is not the texture path: at 00:04:05 the card reported
`2724 MB` of its own memory in use against a `7188 MB` budget, with
`median 33.4 ms`. The sustained regression starts when the world opens. The
binding event is the host pipeline variant whose pixel shader hash ends in
`-mask`: the first masked draws at `frame=2049` made 199 lists over 27.274
calls per list and spent about `842 ms` compiling thin variants in gameplay.
The plain pipeline was warmed; the `-mask` twin was not.

Fixed in two places, without touching the texture-safe switches:

- `crates/victory-gpu/src/shader_cache.rs`: `precompile` now translates the
  `HwStage::Ps` shader's `-mask` twin as well. Compute and other stages are
  left alone.
- `crates/victory-gpu/src/pipeline/known.rs`: `known::make` now also builds the
  `-mask` host pipeline for every known pipeline with a pixel shader. The
  `victory preload` pass that fills the host pipeline library therefore stores
  the twin before the title reaches the world.

Installed `zane.exe` SHA-256:
`94A41765AE382BCE4025ADAA1A93899DD8BEF0662A10AE4D583C2B54BDEB1F68`.

Checks: `cargo test -p victory-gpu pipeline::known` 5/5,
`cargo build --release --bin victory` finished. The full `victory-gpu` suite
was 921 passed, 60 ignored, 1 failed in the existing hardware-timing case
`host::card_steps::tests::shared_scratch_eliminates_flight_settle_end_to_end`
(`refused=7`, expected `8`); it does not exercise shaders or pipelines.
`cargo fmt --all -- --check` still reports pre-existing formatting drift in
unrelated files. No stable-FPS claim is made until a new gameplay run lands.

## Permanent changes

- Added a literal `--quality <low|medium|high|ultra>` key to `victory play`.
  - `low`: 960x540 Series S scene + DLSS Performance, RT off, no frame generation, extra performance margin.
  - `medium` (**default**): 30 FPS cap target, Series S 1280x720 scene + DLSS Quality → 1920x1080 Full HD output, RT off, no frame generation, synchronized textures, GPU detiling, shader preload, strengthened VRAM/RAM/streaming defaults. Long-world stability is not proven.
  - `high`: full-detail rendering + title ray tracing, no 30 FPS guarantee on an 8 GB GPU.
  - `ultra`: highest available image-quality profile + title ray tracing, no 30 FPS guarantee on an 8 GB GPU.
  - Explicit `--set KEY=VALUE` still wins over profile defaults; a non-default explicit `--dlss` still wins over `--quality` DLSS selection.
- Changed `victory play` defaults:
  - `--quality` default `medium`.
  - `--dlss` default `quality` (unless `--quality low` selects `performance`, or `--dlss` is explicitly set).
  - `--fps` default `30`.
- Stable pipeline/texture profile baked in:
  - `VICTORY_PIPELINE_COMPUTE_WAIT=0`.
  - `VICTORY_HELD_FRAME_MS=0` (a frame is never held to stop pipeline waits; explicit `--set` still wins).
  - `VICTORY_PIPELINE_WAIT_MS=500`.
  - `VICTORY_COMPUTE_FIRST=1`.
  - `VICTORY_COMPUTE_AHEAD=16`.
  - `VICTORY_PIPELINE_NOW_FIRST=1`.
  - `VICTORY_TEXTURE_NO_WAIT=0`.
  - `VICTORY_EXACT_NO_WAIT=0`.
  - `VICTORY_GPU_DETILE=1`.
  - `VICTORY_TEXTURE_CATCHUP=1`.
  - `VICTORY_TEXTURE_STAGE_MS=24`.
  - `VICTORY_KEEP_RAM_GB=0` (sem piso de working set; o valor antigo, 10, deixou 16 MB de RAM livre e `0x8007000E` no compilador da NVIDIA).
  - `VICTORY_COMMIT_FLOOR_MB=1024`, `VICTORY_CARD_BUFFERS_MB=512`, `VICTORY_FACE_HEADROOM_MB=384`; `VICTORY_CARD_ROOM_FOR_TARGETS_MB` removido.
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

- `cargo test -p victory --locked`: **81 passed, 0 failed** (`78` unit + `1` cache-path + `2` census).
- `cargo test -p victory-shader --locked`: **462 passed, 0 failed, 9 ignored** after the `.05` port.
- `cargo test -p victory-gpu --locked -- --test-threads=1`: **922 passed, 0 failed, 60 ignored** (the earlier 914+1 flaky case is green in the full serial run after `.05`).
- `cargo test -p victory-hle --locked`: **423 passed, 0 failed, 5 ignored** + `2` no-DLL-planting + `1` filtered child case.
- `cargo build --release --locked -p victory`: **success**.
- Final `D:\Games\americas\Game\zane.exe`: `15,721,984` bytes, SHA-256 `C9D2899E8BBC10087D5A6E96E5CD813B0CF3CA8CB5916F5B98ABC66375209CC2`. The pre-`.05` binary was `15,700,992` bytes, `25492DA5074A8FCE20AED8FA9F606C30FFDEC9E97BC9A09A457AC3131FB36E6D`.
- Release `victory play --help`: `--quality` accepts `low`, `medium`, `high`, `ultra`; default `medium`; `--fps` default `30`.
- Final `D:\Games\americas\Game\zane.exe` `upscaler-check --device --validate --output 1920x1080`, `VICTORY_DLSS_MODE=quality`, signed NVIDIA Streamline 2.14.16 + DLSS 310.9.16 on RTX 4060: `Validated SR: mode=quality render=[1280, 720] output=[1920, 1080] iterations=12`, `Readback PASS: 2073600 finite RGB pixels`, `Streamline shut down: ok (0)`. On the final rebuild the synthetic timing was `synchronized_host_ms p50=1.784 p95=2.438 samples=9`. This is a synthetic upscaler test, **not gameplay/FPS proof**.
- Local final game folder keeps original game assets + `game_scarlett_master.exe` + `zane.exe`; prior tests/launchers/REA outputs removed; one backup is `D:\Games\americas\Game-Backup-Once.zip`. The executable itself is not committed to this text-only Git repository.
- `cargo test --workspace --locked`: **not fully green**. `victory-formats` has three pre-existing BCPack BC7 parity failures (`oracle_parity_all_bc7_modes_rotations_subsets`, `oracle_parity_all_formats_and_strip_boundaries`, `oracle_parity_errors_and_noise`); this patch does not modify `crates/victory-formats`.
- `cargo xtask policy` (whole tree): **not green** due pre-existing `crates/victory-loader/src/heap_sites/frame_users.rs` `2022 hex digits in one run` violation; `cargo xtask policy --staged` is used for this patch.
- The controlled 180 s run cited above was with the pre-`.05` binary. The `.05` binary, and then the `VICTORY_LATE_WAIT=2` binary, were installed after it. Short canonical runs on the final binary held `31.3-33.3 ms`, but the long-world bench above did not: it sat around `90-130 ms` in the boat scene. The `.05` changes are CPU-side and do not write the texture/memory profile. 30 FPS stable and no visual artefacts still need a validated long gameplay session.

## Root causes addressed

The in-repo evidence identifies inline compute-pipeline creation as a major stall (`VICTORY_PIPELINE_COMPUTE_WAIT=0` + budgets), physical RAM/paging pressure, `VICTORY_TEXTURE_NO_WAIT=1` partial texture reads, `VICTORY_EXACT_NO_WAIT` semantics, `VICTORY_GPU_DETILE=1`, incomplete uploads/backlog, VRAM pressure, and the `HERO LEAD` aliasing case. `VICTORY_NAN_SCRUB=1`, `VICTORY_EARLY_DEPTH=1`, safe streaming, and complete synchronized uploads are enabled. Ray tracing and frame generation are disabled in `medium` because they are performance/visual-risk options.

No NVIDIA or AMD proprietary binaries, game assets, disassembly, shader dumps, or screenshots are committed to this repository.

## Performance profile — what actually moves the frame rate

The upstream `victory.exe` test at 23:10 was not this profile: its own log records
`console=series-x`, `VICTORY_MENU_FPS=1000`, `VICTORY_FRAME_INTERVAL_US=1000`,
`VICTORY_TEXTURE_NO_WAIT=1`, `VICTORY_GPU_DETILE=0`, native `2560x1440`, and an
18.3 GB working set on the RTX 4060 Laptop. At 23:31 its own frame line was
`median 100.5 ms, p95 310.8, 5 over 100 ms` in a 8-frame window (about 10 FPS),
the card meter showed `105.9 ms` in 263 title lists, and memory showed
`9840 MB in use of a budget of 7157 MB` — the card was over its budget. Our
controlled 180 s run with this fork's `play` profile was `median 33.3-33.5 ms`,
`p95 33.7-34.4`, `0 over 50 ms`, budget 7188 MB, own peak 1579 MB. The runner and
the switches, not the texture fixes, were the difference.

`Run-Zane.ps1` starts this fork with the measured profile:

```powershell
.\Run-Zane.ps1
# zane.exe play game_scarlett_master.exe --quality medium --series-s --res 1440 --dlss quality --fg-type dlss --fps 30 --preload
```

It removes stale `VICTORY_*` switches before the start (only path variables survive),
sets `VICTORY_HOME`, points `VICTORY_STREAMLINE_DIR` at the signed NVIDIA SDK when
present, and prints the runner hash and the newest log. `Play-VIctory.cmd` and
`scripts\play.ps1` now call `play` with the same profile; the old `run` launcher's
`VICTORY_TEXTURE_NO_WAIT=1` was removed from both.

CPU-side speedups from upstream `.05` are in the binary: `parallel_copy_work` in
`host/send.rs`, SSE2 small copies in `safecopy.rs` (`VICTORY_SMALL_COPY`, 1024 bytes),
coalesced descriptor remaps in `descriptor/host.rs`, run-grouped shadow updates in
`shadow.rs`, `writes_since` in `texture.rs`/`watch.rs`, and the cached kernel refusals
in `watch.rs`. The fork keeps `scratch_at_landing()` off by default and gates it with
`scratch_shared()`; `.05` does not change those two lines.

## Merged from Victory `v2026.11.29.05`

Source release `trustno1-coder/VIctory-NVIDIA` tag `v2026.11.29.05`, commit
`41adb55167fa778fcaa5dc36fa18a1fa8dacd657`. `D:\Games\America\victory.exe` SHA-256
`80612B22A3CB76503A361CAF241AFD54D110C64FFC2A6E0EFD9B7EDB30415A3F` was verified and
left untouched. The `v2026.11.29.04..v2026.11.29.05` diff was read in full (12 files,
982 insertions, 170 deletions). All 11 runtime files were taken from `.05`; the two
fork-specific lines in `host.rs` were restored. `.github/workflows/game-requests.yml`
does not exist in this fork and was not added.

Ported, with the safe profile preserved:

- `warm.rs`/`main.rs`: `VICTORY_PRELOAD_USED_MIN` (1000). A short list no longer warms
  one pipeline out of 60,000 and leaves the rest for gameplay; `--preload` warms all.
- `native_1440p.rs`: odd monitor shapes (for example 2560x1080 or 1920x1200) clamp to
  2560x1440; ultrawide 16:9-or-wider shapes at 1440 lines or more keep their size.
- `copystat.rs`: heap logs print MiB.
- `descriptor/host.rs`: overlapping/touching remaps coalesce; unpublished suffix is
  compacted before published history is evicted; cursor advances before an empty-slot
  rescan.
- `host.rs`: `self::timing()` in diagnostics blocks.
- `host/send.rs`: parallel copy work for scattered or large runs.
- `safecopy.rs`: 4th ABI argument for SSE2 small copies; `VICTORY_SMALL_COPY=0` restores
  the old `rep movsb` path.
- `shadow.rs`: run-grouped `part_runs`, `wide_each_scoped`, pending/counter batching.
- `texture.rs`/`watch.rs`: `writes_since`, single-pass `ask_once`, cached refusals,
  `wait_open_done` without `Instant` on the hot path.

Nothing in `.05` writes `VICTORY_TEXTURE_NO_WAIT`, `VICTORY_EXACT_NO_WAIT`,
`VICTORY_GPU_DETILE`, `VICTORY_KEEP_RAM_GB`, `VICTORY_CARD_BUFFERS_MB`,
`VICTORY_BVH_BUILDER`, `VICTORY_BVH_MISS`, the frame cap, or the F1/F3 bindings.

## Merged from Victory `v2026.11.29.04`

Source release `trustno1-coder/VIctory-NVIDIA` tag `v2026.11.29.04`, commit `f72cec7714aa6d6e274b761fb6fa40bfcf44243b`, was inspected separately. The upstream `victory.exe` SHA-256 is `853765913a8a6c1ca32c00f6c35a56742f657be4ae5f620dc41b594d92cb9721`. REA/Ghidra was used; a complete `rea decompile-all` attempt on that binary did **not** complete (Ghidra `Java heap space` / startup deadline), so no complete upstream function-by-function decompilation is claimed. We merged only source-verified changes that do not weaken this fork's safe `medium` defaults:

- `XMemVirtualAlloc`: reserve 8 GiB of the title's address-space window first, release it on refusal, retry, and log `largest_free_mb`, `free_runs`, and `spare_given_back`; `VICTORY_TITLE_SPARE_MB`, default 8192, `0` disables.
- Series-X UI pool sizing no longer depends on output size.
- Descriptor dynamic-slot handling: larger portable default (`393,216`) and plain scan by default; `VICTORY_SLOTS_BITMAP=1` opts into the two-level bitmap.
- Transient RT aliasing off by default; `VICTORY_ALIAS_TARGETS=1` opts in.
- `VICTORY_LAZY_TWINS=1` opts into lazy depth-colour twins; default creates/synchronizes twins to avoid stale blocks.
- `VICTORY_GPU_DETILE=0`/unset correctly disables GPU detiling; `medium` explicitly sets `VICTORY_GPU_DETILE=1`. No change to `VICTORY_TEXTURE_NO_WAIT=0`, `VICTORY_EXACT_NO_WAIT=0`, RT-off, or frame-generation-off requirements.
- Foliage/visual-shader fallback: `VICTORY_WAVE_FOLDED` no longer forces folding by default; last-resort folding still translates otherwise unsupported programs. `VICTORY_SCALAR_SPLITS` was not added to cache keys because this tree's translator does not read that switch.
- Memory reclaim: `VICTORY_IDLE_RECLAIM` (default on), pressure-only idle-list trim, scratch reclaim, fetch-buffer shrink; `VICTORY_SCRATCH_AT_LANDING=1` opts into releasing scratch at submission landing in this tree.
- Pipeline stability: `VICTORY_HELD_FRAME_MS=0`, `VICTORY_PIPELINE_WAIT_MS=500`, while keeping explicit `VICTORY_PIPELINE_COMPUTE_WAIT=0`, `VICTORY_COMPUTE_FIRST=1`, `VICTORY_COMPUTE_AHEAD=16`, and `VICTORY_PIPELINE_NOW_FIRST=1`. We did not adopt upstream's unsafe `VICTORY_TEXTURE_NO_WAIT=1`, `--fps 1000`, Series-X default, 1440p default, or its removal of this fork's safe `medium` profile.
- We did not merge upstream input recording/replay, F1 reordering/additions, `VICTORY_LAZY_TWINS` defaults, `VICTORY_ALIAS_TARGETS=1`, `VICTORY_GPU_DETILE=0`, `VICTORY_TEXTURE_FIRST_UPLOAD_MB=128`, `VICTORY_TEXTURE_ROOM_PERCENT=90`, or `VICTORY_KEEP_RAM_GB` changes; those conflict with this fork's tested texture-safe/memory profile or are unrelated.

## Microsoft GDK / Xbox PC conversion

The user requested `https://github.com/microsoft/GDK` and an Xbox development kit. `https://github.com/microsoft/GDK` was cloned to a temporary directory; it documents installation and PC Game Pass/Win32 tooling but contains no title source or Scarlett-to-PC recompilation path. The original `MicrosoftGame.Config` still names `TargetDeviceFamily="Scarlett"`; it was not modified. `winget install Microsoft.Gaming.GDK --accept-package-agreements --accept-source-agreements` found `Microsoft.Gaming.GDK` `2610.0.9661`, but installation failed with exit `2010` requiring administrator; an elevated retry did not complete. No GDK installation or GDKX was verified. No physical Xbox development kit was available. Public GDK does not replace source-level title conversion or a licensed GDKX + Xbox devkit path; this fork's native `zane.exe` HLE/PC loader remains the working conversion path. Original `game_scarlett_master.exe` and all game assets remain unchanged.
