# zane

Fork pessoal do runner VIctory (Xbox Scarlett → PC) com **gestão de VRAM, streaming de
texturas e desempenho otimizados** para rodar GTA VI (Xbox Series) em GPUs de 8 GB
(ex.: RTX 4060 Laptop) a ~27–30 FPS com texturas corretas.

## O que este fork muda (embutido como padrão no executável)

Tudo abaixo já vem ligado por padrão no `zane.exe` — não precisa de flags:

- **`VICTORY_PIPELINE_COMPUTE_WAIT=0`** — o quadro não bloqueia inline compilando pipelines
  compute (era a causa do congelamento a ~0,1 FPS com tela cinza).
- **`VICTORY_GPU_DETILE=1`** — detiling de texturas na GPU: elimina o aliasing de formato
  (texturas embaralhadas) e alivia a CPU.
- **`VICTORY_TEXTURE_NO_WAIT=0`** + `PRELUDE_UPLOADS=1` — texturas completas, menos flicker.
- **`VICTORY_KEEP_RAM_GB=0`** — sem mínimo de working set. O valor antigo (10 GB) deixava
  só 16 MB de RAM livre e o compilador da NVIDIA devolvia `0x8007000E`: tela preta, 0 draws.
- **VRAM:** `CARD_BUFFERS_MB=512`, `FACE_HEADROOM_MB=384`, `COMMIT_FLOOR_MB=1024`,
  `TEXTURE_ROOM_PERCENT=94`, `TEXTURE_FIRST_UPLOAD_MB=512` — pico estável em 8 GB.
- **Budgets de espera:** `HELD_FRAME_MS=0`, `PIPELINE_WAIT_MS=500`, `PIPELINE_COMPUTE_WAIT=0`,
  `COMPUTE_FIRST=1`, `COMPUTE_AHEAD=16`, `PIPELINE_NOW_FIRST=1`.
- **Perfil padrão:** `medium` → Series S (cena 1280×720) + DLSS Quality → 1920×1080,
  30 FPS, RT e frame generation desligados.
- **Upstream `v2026.11.29.05`:** preload curto aquece todos os pipelines, clamp de monitor
  ímpar para 2560×1440, e os ganhos de CPU em cópia, sombras, descritores e write-watching.

## Como usar

📖 **Passo a passo completo (com a build já baixada): [GUIA-DE-USO.md](GUIA-DE-USO.md)**

```
.\Run-Zane.ps1
```

Ou, direto:

```
zane.exe play game_scarlett_master.exe --quality medium --series-s --res 1440 --dlss quality --fg-type dlss --fps 30 --preload
```

Os arquivos NVIDIA Streamline/DLSS devem estar em `%LOCALAPPDATA%\VIctory\nvidia-sdk\Streamline\bin\x64`
(ou aponte `VICTORY_STREAMLINE_DIR`). Cache/dados isolados por `VICTORY_CACHE_DIR`/`VICTORY_DATA_DIR`.

## Compilar

Requer Rust 1.98.1 (MSVC) + Windows SDK:

```
cargo build --release -p victory --locked
```

O binário sai em `target/release/victory.exe` (renomeado para `zane.exe` na release).

## Licença e créditos

GPL-3.0-or-later (ver `LICENSE`). Este é um fork do projeto VIctory; os créditos aos
autores originais da build estão na **descrição da release** e em `docs/ORIGINAL-README.md`.
