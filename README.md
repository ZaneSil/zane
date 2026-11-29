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
- **`VICTORY_KEEP_RAM_GB=10`** — mantém a memória do jogo na RAM (anti-paging).
- **VRAM:** reserva de render-targets em placas de 8 GB reduzida (2,5 GB → 1 GB);
  `TEXTURE_ROOM_PERCENT` 90 → 94; `TEXTURE_FIRST_UPLOAD_MB` 128 → 384 (preenche a
  "vegetação branca" mais rápido).
- **Budgets de espera:** `HELD_FRAME_MS=33`, `PIPELINE_WAIT_MS=8`, `COMPUTE_FIRST=1`,
  `COMPUTE_AHEAD=16`, `PIPELINE_NOW_FIRST=1`.
- **Perfil padrão:** Series S (720p) + DLSS ultraperformance (cena 640×360).

## Como usar

📖 **Passo a passo completo (com a build já baixada): [GUIA-DE-USO.md](GUIA-DE-USO.md)**

```
zane.exe play game_scarlett_master.exe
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
