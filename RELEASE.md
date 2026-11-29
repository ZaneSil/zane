# zane — v1.0 (fork de desempenho/VRAM do VIctory)

Executável único (`zane.exe`) com todas as melhorias comprovadas embutidas como padrão.
Testado em GTA VI (Xbox Series Scarlett), RTX 4060 Laptop 8 GB, 32 GB RAM, Windows 11:
**de ~0,1 FPS com tela cinza congelada → ~27–30 FPS com texturas corretas.**

## Melhorias embutidas (sem precisar de flags)
- Fim do congelamento por compilação inline de pipelines compute (`COMPUTE_WAIT=0`).
- Detiling de texturas na GPU (`GPU_DETILE=1`): fim das texturas embaralhadas + menos CPU.
- Texturas completas (`TEXTURE_NO_WAIT=0`, `PRELUDE_UPLOADS=1`).
- Anti-paging (`KEEP_RAM_GB=10`).
- Gestão de VRAM para placas de 8 GB: reserva de targets 2,5 GB → 1 GB; `TEXTURE_ROOM_PERCENT` 94;
  `TEXTURE_FIRST_UPLOAD_MB` 384 (reduz a "vegetação branca").
- Budgets de espera curtos + prioridade de compute; perfil padrão Series S 720p + DLSS ultraperformance.

## Créditos da build original
Este executável é um fork do projeto **VIctory** (runner Xbox Scarlett → PC). Crédito aos
autores originais da build e do fork:
- **DoubleGhosty / cool_fox** — base do runner VIctory.
- **trustno1-coder / victory-nvidia** — fork NVIDIA (DLSS/Streamline/menu F1) usado como base.
- **fxceless / victory-fork** — contribuições de streaming/contenção.
- NVIDIA Streamline / DLSS SDK; AMD FidelityFX; mod MFG Unlocker (dashdogy).

Licença GPL-3.0-or-later (ver `LICENSE` no repositório). O README original da build está
preservado em `docs/ORIGINAL-README.md`. As modificações deste fork (gestão de VRAM/streaming/
desempenho) são de **zane**.

## Anexo
- `zane.exe` — executável único (Windows x64).
