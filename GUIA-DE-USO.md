# Guia de uso — zane.exe (com a build do jogo já baixada)

Passo a passo para rodar GTA VI (build Xbox Series Scarlett) no PC usando o **zane.exe**,
supondo que você **já tem a build do jogo baixada** (a pasta com `game_scarlett_master.exe`
e os arquivos `.rpf`).

## 1. Requisitos
- **GPU NVIDIA GeForce RTX** (série 20/30/40/50). Otimizado e testado em RTX 4060 Laptop 8 GB.
- **Windows 10 ou 11** x64.
- **RAM:** 32 GB funciona (~27–30 FPS); o título pede ~48 GB, então deixe o **page file
  gerenciado pelo sistema** (ou ≥ 24 GB). 64 GB é o ideal.
- A **build do jogo já baixada e extraída**: uma pasta contendo `game_scarlett_master.exe`,
  `levels.rpf`, `shaders.rpf`, `streaming.rpf`, `textures_*.rpf`, etc. (os `.rpf` devem estar
  íntegros — o zane verifica isso no início).
- Os arquivos **NVIDIA Streamline / DLSS** (passo 3).

## 2. Baixar o zane.exe
Baixe o `zane.exe` da última release:
https://github.com/ZaneSil/zane/releases/latest

Coloque o `zane.exe` **dentro da pasta do jogo** (ao lado de `game_scarlett_master.exe`).
Assim ele encontra o título automaticamente.

## 3. Obter os arquivos NVIDIA Streamline / DLSS
O zane precisa das DLLs do Streamline/DLSS (não vêm embutidas por licença). Duas opções:

**Opção A (automática):** rode o script que acompanha o repositório:
```
Get-NVIDIA-DLSS.cmd
```
Ele baixa e verifica as DLLs para `%LOCALAPPDATA%\VIctory\nvidia-sdk\Streamline\bin\x64`.

**Opção B (manual):** baixe o NVIDIA Streamline SDK e coloque as DLLs
(`sl.interposer.dll`, `sl.dlss.dll`, `nvngx_dlss.dll`, etc.) em:
```
%LOCALAPPDATA%\VIctory\nvidia-sdk\Streamline\bin\x64
```
(ou aponte a variável `VICTORY_STREAMLINE_DIR` para essa pasta).

> Sem esses arquivos o jogo roda, mas **sem DLSS** (upscaling do próprio título).

## 4. Rodar
Abra um terminal (PowerShell ou CMD) **na pasta do jogo** e execute:
```
zane.exe play
```
ou, de qualquer lugar, apontando o título:
```
zane.exe play "C:\caminho\da\build\game_scarlett_master.exe"
```

**Não precisa de flags** — o zane.exe já vem configurado com o perfil otimizado:
Series S (720p) + DLSS ultraperformance, RT off, texturas completas, gestão de VRAM
para placas de 8 GB, anti-paging. Tudo embutido.

## 5. Primeiro início (preload de shaders)
No **primeiro start**, o zane traduz/aquece os shaders e pipelines antes do jogo abrir.
**Isso demora** (minutos, dependendo do PC) e usa bastante CPU — é normal. Deixe terminar.
Nas próximas vezes o cache já está pronto e o início é rápido.

## 6. Durante o jogo
- **F1** — menu de configurações (DLSS, resolução, frame generation, etc.).
- **F3** — painel de estatísticas (FPS, GPU, VRAM, ray tracing).
- O jogo roda a ~27–30 FPS em cenas pesadas numa RTX 4060 + 32 GB.

## 7. Se algo der errado
- **Tela cinza / 0 FPS:** confira se os `.rpf` estão íntegros e se o preload terminou.
- **Texturas brancas/faltando:** deixe o preload completar; feche outros apps para liberar RAM.
- **"Failed to allocate" / travamento:** aumente o page file (gerenciado pelo sistema) e
  feche navegador/Discord/etc. O título precisa de muita memória.
- **Sem DLSS:** confira o passo 3 (DLLs do Streamline no lugar certo).
- Logs em `%LOCALAPPDATA%\victory\logs\` (ou em `VICTORY_HOME\logs`). Anexe o log ao reportar.

## 8. Variáveis úteis (opcionais)
| Variável | Para quê |
|---|---|
| `VICTORY_GAME_DIR` | Pasta da build do jogo |
| `VICTORY_STREAMLINE_DIR` | Pasta das DLLs Streamline/DLSS |
| `VICTORY_CACHE_DIR` / `VICTORY_DATA_DIR` | Isolar cache/save (não mistura com outros runners) |
| `VICTORY_HOME` | Pasta base de logs/config |

---
Créditos da build original VIctory na [release](https://github.com/ZaneSil/zane/releases/latest).
Licença GPL-3.0-or-later.
