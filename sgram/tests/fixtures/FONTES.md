# Fontes das Fixtures de Teste

Arquivos gerados sinteticamente para os testes de mídia da fatia F6.
Gerados localmente via FFmpeg, de autoria própria e sem direitos de terceiros.

## Versão do FFmpeg

```
ffmpeg version 8.1-full_build-www.gyan.dev Copyright (c) 2000-2026 the FFmpeg developers
```

## Arquivos e Comandos de Geração

### 1. `voz_1s.ogg`

- **Descrição:** 1 segundo de silêncio sintético mono 48 kHz codificado em Opus.
- **Comando:**
  ```powershell
  ffmpeg -hide_banner -f lavfi -i anullsrc=r=48000:cl=mono -t 1 -c:a libopus -b:a 16k voz_1s.ogg
  ```
- **Tamanho:** 1156 bytes
- **SHA-256:** `a13206bd69cac613841a1d4f072d66b72e8fb39710b54a489306f65f510ca4ad`

### 2. `foto_64.png`

- **Descrição:** Imagem PNG 64×64 de cor uniforme sólida (#3366cc).
- **Comando:**
  ```powershell
  ffmpeg -hide_banner -f lavfi -i color=c=0x3366cc:s=64x64 -frames:v 1 foto_64.png
  ```
- **Tamanho:** 207 bytes
- **SHA-256:** `21257291a05dffad61988ac73a84d8f4a25c356f09156e663431bd4ad5840c0b`
