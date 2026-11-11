# Benchmark — S-Gram 1.2.0 vs Telethon 1.45.0 (download)

Measured on 2026-11-11.

## Setup

- **S-Gram:** `sgram/examples/medir_download.rs`, built with `--release`; `download_message_media_to`
  (512 KiB parts, one at a time).
- **Telethon 1.45.0 + cryptg 0.6.0** (C accelerator active in every run):
  `bench/telethon/medir.py`; `client.download_media(msg, file=bytes)` with default options.
- Same account, same public test channel, same files, same wired network, one Windows 11 notebook.
- Files: 10 MiB and 100 MiB of known bytes (`(i * 31) % 251`), uploaded by S-Gram (110 MiB in 12 s,
  4 parallel workers). Every download was checked byte for byte in both programs.
- Runs alternated (S/T, T/S, S/T, S/T) so both saw the same network conditions.
- Both programs keep the downloaded file and its check copy in memory, so the memory figures include
  about 2× the file size in both.

## Speed (MiB/s, higher is better)

| Round | 10 MiB S-Gram | 10 MiB Telethon | 100 MiB S-Gram | 100 MiB Telethon |
|---|---|---|---|---|
| 1 | 1.17 | 0.45 | 2.21 | 0.82 |
| 2 | 1.62 | 0.81 | 2.17 | 0.81 |
| 3 | 1.35 | 0.32 | 0.81 | 0.68 |
| 4 | 1.02 | 0.69 | 1.41 | 0.64 |
| **Median** | **1.26** | 0.57 | **1.79** | 0.75 |

S-Gram was faster in all 8 side-by-side comparisons: about **2.2×** (10 MiB) and **2.4×** (100 MiB).

## Memory and CPU (round 4; lower is better)

| | Peak memory | CPU time |
|---|---|---|
| 10 MiB — S-Gram | **32 MiB** | **0.52 s** |
| 10 MiB — Telethon | 108 MiB | 2.06 s |
| 100 MiB — S-Gram | **212 MiB** | **2.42 s** |
| 100 MiB — Telethon | 378 MiB | 6.77 s |

On Windows, the `python.exe` inside a virtual environment is only a launcher that starts another
process, so Telethon's memory and CPU in rounds 1–3 measured the launcher and were discarded. Round 4
ran the real interpreter with the environment's packages.

## Limits

- One machine, one network, one day, four rounds.
- Absolute speeds were low for both (≈1–2 MiB/s); the cause is unknown. The comparison holds because
  both ran under the same conditions.
- S-Gram's round 3 at 100 MiB (0.81) was well below its other runs; it was kept.
- Not measured: parallel download (neither library does it), Telethon's upload speed, 1 GiB files.
