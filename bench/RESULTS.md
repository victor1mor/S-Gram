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

## Download resumption after the Saved Messages lookup fix

Measured on 2026-12-08 with the S-Gram 1.2.1 candidate and Telethon 1.46.0 with
`cryptg` 0.6.1 enabled, on the same machine, with the same documents and still-authorized
test sessions. Windows and WSL2 ran sequentially. These runs measured the 1.2.1
maintenance candidate, before the v2.0.0 dependency updates.
Each client resumed from a durable half-file checkpoint in a fresh process, using 512 KiB
requests. The eight rounds per platform alternated clients and verified every finished
file byte for byte after timing.

A four-run Windows diagnostic found that the old Saved Messages lookup needed one
`users.getUsers` request after authorization. Its median was 181 ms, compared with
0.183 ms to read the matching reference from SQLite. Both fixtures were on the home
datacenter. The S-Gram CLI and the benchmark now reuse the cached identity when it
uniquely identifies the current user. An absent or ambiguous cache entry triggers the
server lookup. Authorization is still checked with Telegram.

The diagnostic also measured a median of 1.025 s to open the SQLite session on Windows.
Running the same permission check in Windows PowerShell on the existing test session
in isolation took a median of 0.729 s over four additional samples. That check still
runs before opening the database. The same-day lookup measurements isolate the removed
request. The day-to-day end-to-end measurements also include variation in network and
local execution times.

| Platform | File / checkpoint | S-Gram remainder | Telethon remainder | S-Gram recovery | Telethon recovery | Faster recovery |
|---|---|---:|---:|---:|---:|---|
| Windows 11 | 10 MiB / 5 MiB | 3.53 s | 3.09 s | 5.36 s | 4.33 s | Telethon by 1.03 s |
| Windows 11 | 100 MiB / 50 MiB | 23.97 s | 25.83 s | 27.43 s | 27.20 s | Telethon by 0.23 s |
| Ubuntu 24.04 (WSL2) | 10 MiB / 5 MiB | 3.58 s | 3.21 s | 4.78 s | 4.46 s | Telethon by 0.32 s |
| Ubuntu 24.04 (WSL2) | 100 MiB / 50 MiB | 28.54 s | 28.69 s | 29.91 s | 29.98 s | S-Gram by 0.07 s |

Setup is recovery minus remainder time for each trial. The table reports the medians
of those differences in seconds.

| Platform | File | S-Gram setup before | S-Gram setup after | Telethon setup before | Telethon setup after | S-Gram recovery rounds won |
|---|---|---:|---:|---:|---:|---:|
| Windows 11 | 10 MiB | 1.840 | 1.889 | 0.984 | 1.242 | 0/4 |
| Windows 11 | 100 MiB | 1.849 | 2.118 | 0.996 | 1.347 | 2/4 |
| Ubuntu 24.04 (WSL2) | 10 MiB | 1.066 | 1.220 | 1.018 | 1.205 | 0/4 |
| Ubuntu 24.04 (WSL2) | 100 MiB | 1.086 | 1.184 | 0.948 | 1.294 | 2/4 |

S-Gram wrote the 100 MiB file's remainder faster by median on both platforms. Total
recovery for that size was within 0.24 s between clients on both platforms, with two
wins each in the four rounds per platform. On WSL2 the S-Gram recovery for 100 MiB
ranged from 28.48 s to 39.71 s. At 10 MiB, Telethon had faster recovery in all four
rounds on both platforms. The test measures a process restart from a checkpoint with
a fresh document lookup.

### Windows 11

Started at 2026-12-08T12:27:19.075786+00:00. `Windows-11-10.0.26300-SP0`, AMD64, Python 3.14.3.

| File | Round | S-Gram remainder (s) | S-Gram recovery (s) | Telethon remainder (s) | Telethon recovery (s) |
|---|---:|---:|---:|---:|---:|
| 10 MiB | 1 | 3.337 | 5.076 | 2.970 | 4.153 |
| 10 MiB | 2 | 3.186 | 5.048 | 3.472 | 4.907 |
| 10 MiB | 3 | 3.722 | 5.638 | 2.994 | 4.173 |
| 10 MiB | 4 | 5.036 | 7.101 | 3.183 | 4.484 |
| 100 MiB | 1 | 22.797 | 24.826 | 24.560 | 25.852 |
| 100 MiB | 2 | 22.898 | 27.999 | 27.094 | 28.545 |
| 100 MiB | 3 | 25.037 | 26.862 | 23.055 | 24.272 |
| 100 MiB | 4 | 26.863 | 29.070 | 27.349 | 28.751 |

### Ubuntu 24.04 (WSL2)

Started at 2026-12-08T12:32:54.428829+00:00. `Linux-6.18.58.1-microsoft-standard-WSL2-x86_64-with-glibc2.39`, x86_64, Python 3.12.3.

| File | Round | S-Gram remainder (s) | S-Gram recovery (s) | Telethon remainder (s) | Telethon recovery (s) |
|---|---:|---:|---:|---:|---:|
| 10 MiB | 1 | 3.524 | 4.765 | 3.356 | 4.579 |
| 10 MiB | 2 | 3.594 | 4.794 | 3.182 | 4.511 |
| 10 MiB | 3 | 3.572 | 4.684 | 3.231 | 4.417 |
| 10 MiB | 4 | 5.193 | 6.476 | 3.116 | 4.267 |
| 100 MiB | 1 | 27.338 | 28.538 | 30.011 | 31.353 |
| 100 MiB | 2 | 38.544 | 39.712 | 27.362 | 28.608 |
| 100 MiB | 3 | 29.734 | 31.285 | 26.329 | 27.497 |
| 100 MiB | 4 | 27.330 | 28.484 | 30.079 | 31.438 |

## Download resumption after native Windows permission checks

Measured on 2026-12-08 with the S-Gram 1.2.1 candidate and Telethon 1.46.0 with
`cryptg` 0.6.1 enabled. The same machine ran Windows and WSL2 sequentially and reused
the authorized test sessions and 10 and 100 MiB documents from the
[previous run](#download-resumption-after-the-saved-messages-lookup-fix).
Each fresh process resumed at a durable half-file checkpoint with 512 KiB requests.
Four paired rounds per size alternated the clients. Verification of every completed
file byte for byte followed the clocks.

On Windows, S-Gram reads the owner and discretionary access rules from handles to
the existing directory and file. The policy still accepts grants only for the current
user, Local System or built-in Administrators. The existing PowerShell script
provisions missing paths, followed by the native validation. See the
[Windows security descriptor API](https://learn.microsoft.com/en-us/windows/win32/api/aclapi/nf-aclapi-getsecurityinfo).

In four alternating pairs of fresh Windows processes on the same session, the median
for `SqliteSession::open` fell from 877.66 ms to 7.58 ms. The probe timed the
open separately from the authorization RPC and message lookup.

| Pair | PowerShell open (ms) | Native open (ms) |
|---|---:|---:|
| 1 | 953.814 | 7.688 |
| 2 | 796.881 | 9.682 |
| 3 | 884.683 | 7.465 |
| 4 | 870.637 | 7.202 |

| Platform | File / checkpoint | S-Gram remainder | Telethon remainder | S-Gram recovery | Telethon recovery | Faster recovery |
|---|---|---:|---:|---:|---:|---|
| Windows 11 | 10 MiB / 5 MiB | 3.45 s | 3.19 s | 4.58 s | 4.48 s | Telethon by 0.10 s |
| Windows 11 | 100 MiB / 50 MiB | 26.84 s | 23.66 s | 28.00 s | 24.88 s | Telethon by 3.12 s |
| Ubuntu 24.04 (WSL2) | 10 MiB / 5 MiB | 3.54 s | 3.57 s | 5.12 s | 5.09 s | Telethon by 0.04 s |
| Ubuntu 24.04 (WSL2) | 100 MiB / 50 MiB | 26.71 s | 26.73 s | 27.81 s | 27.92 s | S-Gram by 0.11 s |

Setup is the difference between recovery and remainder for each trial. The table
reports the medians of that difference and the count of paired rounds with a shorter
S-Gram recovery. The previous and current transfer series were run at different times.
The opening probe isolates the permission-check change.

| Platform | File | S-Gram setup before (s) | S-Gram setup after (s) | Telethon setup before (s) | Telethon setup after (s) | S-Gram recovery rounds won |
|---|---|---:|---:|---:|---:|---:|
| Windows 11 | 10 MiB | 1.889 | 1.067 | 1.242 | 1.286 | 1/4 |
| Windows 11 | 100 MiB | 2.118 | 1.164 | 1.347 | 1.272 | 1/4 |
| Ubuntu 24.04 (WSL2) | 10 MiB | 1.220 | 1.532 | 1.205 | 1.515 | 3/4 |
| Ubuntu 24.04 (WSL2) | 100 MiB | 1.184 | 1.105 | 1.294 | 1.188 | 2/4 |

At 10 MiB on Windows, the S-Gram setup median fell from 1.889 s to 1.067 s and the
recovery median from 5.36 s to 4.58 s. Telethon recovered in 4.48 s. At 100 MiB on
Windows, S-Gram's median setup was shorter and Telethon transferred the remainder faster.
The WSL2 executable uses the Unix permission check. In this run, the median recovery
margins on WSL2 were 0.04 s in Telethon's favor at 10 MiB and 0.11 s in S-Gram's favor
at 100 MiB. S-Gram led in three of four WSL2 10 MiB rounds despite the slightly higher
median. The small median gaps are within the observed trial-to-trial variation.

### Windows 11

Started at 2026-12-08T13:16:09.418643+00:00. `Windows-11-10.0.26300-SP0`, AMD64, Python 3.14.3.

| File | Round | S-Gram remainder (s) | S-Gram recovery (s) | Telethon remainder (s) | Telethon recovery (s) |
|---|---:|---:|---:|---:|---:|
| 10 MiB | 1 | 3.147 | 4.170 | 3.485 | 4.901 |
| 10 MiB | 2 | 3.551 | 4.623 | 3.183 | 4.455 |
| 10 MiB | 3 | 3.347 | 4.540 | 3.206 | 4.506 |
| 10 MiB | 4 | 5.039 | 6.099 | 2.981 | 4.204 |
| 100 MiB | 1 | 37.446 | 38.788 | 27.113 | 28.534 |
| 100 MiB | 2 | 22.908 | 23.936 | 22.634 | 23.946 |
| 100 MiB | 3 | 26.591 | 27.762 | 24.520 | 25.752 |
| 100 MiB | 4 | 27.091 | 28.248 | 22.792 | 24.015 |

### Ubuntu 24.04 (WSL2)

Started at 2026-12-08T13:21:55.810748+00:00. `Linux-6.18.58.1-microsoft-standard-WSL2-x86_64-with-glibc2.39`, x86_64, Python 3.12.3.

| File | Round | S-Gram remainder (s) | S-Gram recovery (s) | Telethon remainder (s) | Telethon recovery (s) |
|---|---:|---:|---:|---:|---:|
| 10 MiB | 1 | 3.671 | 5.158 | 3.644 | 5.227 |
| 10 MiB | 2 | 4.309 | 5.886 | 3.266 | 4.628 |
| 10 MiB | 3 | 3.407 | 4.743 | 3.502 | 4.949 |
| 10 MiB | 4 | 3.407 | 5.091 | 3.839 | 5.506 |
| 100 MiB | 1 | 25.345 | 26.422 | 27.904 | 29.133 |
| 100 MiB | 2 | 25.161 | 26.247 | 25.517 | 26.680 |
| 100 MiB | 3 | 30.543 | 31.758 | 26.164 | 27.331 |
| 100 MiB | 4 | 28.074 | 29.198 | 27.292 | 28.502 |

## Download resumption with ordered prefetch

Measured on 2026-12-08 with the S-Gram 1.2.1 candidate and Telethon 1.46.0 with
`cryptg` 0.6.1 enabled. The same machine ran Windows and WSL2 sequentially and reused
the same authorized sessions and documents from the
[previous run](#download-resumption-after-native-windows-permission-checks).

Both clients used 512 KiB requests. S-Gram kept up to four requests in flight for
documents with a known size and more than one block left. It consumed the responses
in offset order and validated the length of each block before writing it. If a file
reference expires, the client drops pending results, refreshes the reference and
resumes at the first unwritten byte. The aligned end-of-file check is part of the
request sequence. See the [Telegram file API](https://core.telegram.org/api/files).

Each fresh process resumed from a checkpoint at 5 or 50 MiB. Four paired rounds per
size alternated the clients. The remainder clock includes the file sync. The recovery
clock also includes opening the session, authorization and the document lookup. Each
finished file was verified byte for byte after timing. The recovery factor divides
the slower client's median time by the faster client's median time.

| Platform | File / checkpoint | S-Gram remainder | Telethon remainder | S-Gram recovery | Telethon recovery | Faster recovery |
|---|---|---:|---:|---:|---:|---|
| Windows 11 | 10 MiB / 5 MiB | 1.65 s | 3.32 s | 2.71 s | 4.65 s | S-Gram 1.72× |
| Windows 11 | 100 MiB / 50 MiB | 7.35 s | 23.11 s | 8.59 s | 24.39 s | S-Gram 2.84× |
| Ubuntu 24.04 (WSL2) | 10 MiB / 5 MiB | 1.94 s | 3.61 s | 3.34 s | 4.98 s | S-Gram 1.49× |
| Ubuntu 24.04 (WSL2) | 100 MiB / 50 MiB | 10.55 s | 28.17 s | 11.81 s | 29.37 s | S-Gram 2.49× |

S-Gram led in all 16 paired recovery rounds. The comparison with the previous S-Gram
run uses separate series on the same machine.

| Platform | File | S-Gram remainder before (s) | S-Gram remainder after (s) | S-Gram recovery before (s) | S-Gram recovery after (s) | S-Gram recovery rounds won |
|---|---|---:|---:|---:|---:|---:|
| Windows 11 | 10 MiB | 3.45 | 1.65 | 4.58 | 2.71 | 4/4 |
| Windows 11 | 100 MiB | 26.84 | 7.35 | 28.00 | 8.59 | 4/4 |
| Ubuntu 24.04 (WSL2) | 10 MiB | 3.54 | 1.94 | 5.12 | 3.34 | 4/4 |
| Ubuntu 24.04 (WSL2) | 100 MiB | 26.71 | 10.55 | 27.81 | 11.81 | 4/4 |

### Windows 11

Started at 2026-12-08T13:58:22.663103+00:00. `Windows-11-10.0.26300-SP0`, AMD64, Python 3.14.3.

| File | Round | S-Gram remainder (s) | S-Gram recovery (s) | Telethon remainder (s) | Telethon recovery (s) |
|---|---:|---:|---:|---:|---:|
| 10 MiB | 1 | 1.560 | 2.538 | 3.510 | 4.936 |
| 10 MiB | 2 | 1.933 | 2.993 | 3.135 | 4.370 |
| 10 MiB | 3 | 1.553 | 2.600 | 3.622 | 5.246 |
| 10 MiB | 4 | 1.750 | 2.814 | 2.970 | 4.226 |
| 100 MiB | 1 | 12.246 | 13.451 | 22.855 | 24.079 |
| 100 MiB | 2 | 6.477 | 7.472 | 22.699 | 24.115 |
| 100 MiB | 3 | 7.561 | 8.761 | 23.367 | 24.664 |
| 100 MiB | 4 | 7.132 | 8.426 | 23.413 | 24.784 |

### Ubuntu 24.04 (WSL2)

Started at 2026-12-08T14:02:42.126666+00:00. `Linux-6.18.58.1-microsoft-standard-WSL2-x86_64-with-glibc2.39`, x86_64, Python 3.12.3.

| File | Round | S-Gram remainder (s) | S-Gram recovery (s) | Telethon remainder (s) | Telethon recovery (s) |
|---|---:|---:|---:|---:|---:|
| 10 MiB | 1 | 1.989 | 3.230 | 3.137 | 4.366 |
| 10 MiB | 2 | 2.199 | 3.775 | 3.824 | 5.248 |
| 10 MiB | 3 | 1.894 | 3.458 | 3.903 | 5.342 |
| 10 MiB | 4 | 1.892 | 3.094 | 3.396 | 4.717 |
| 100 MiB | 1 | 10.657 | 11.907 | 31.117 | 32.332 |
| 100 MiB | 2 | 10.452 | 11.708 | 30.531 | 31.749 |
| 100 MiB | 3 | 10.980 | 12.251 | 25.807 | 26.984 |
| 100 MiB | 4 | 9.075 | 10.253 | 25.222 | 26.366 |
