# Changelog

## Unreleased

- Update the Telegram API schema to layer 237 from Telegram Desktop 7.5.2. The schema matches the
  pinned upstream file declaration by declaration (1793 constructors, 913 methods).
- Raw inline buttons now use `KeyboardInlineButton` and `InlineButtonType`. Raw join results
  use `messages.ChatInviteJoinResult` with `Ok` and `WebView` variants. High-level button
  builders and chat-join method signatures stay compatible.
- Raw poll types use boxing for recursive fields. High-level media and poll accessors
  retain their existing signatures. Communities are mapped to channel peers.
- Docs: new [Telegram parity matrix](docs/PARIDADE-TELEGRAM.md) (P00), in Portuguese, with pinned
  references for each official client and the target schema, Telegram Desktop 7.5.2 (layer 237).
- `sgram-client`: new `Client::get_self_peer_ref`, which returns the logged-in user's reference
  from the session cache when it is unambiguous, and asks Telegram otherwise. The CLI uses it for
  `me` (Saved Messages), saving one `users.getUsers` request per run.
- `sgram-session`: the SQLite storage no longer guesses the current user when a reused database
  holds more than one "self" entry (for example, after logging in with another account).
- `sgram-session`: on Windows, opening an existing session checks the owner and access rules of
  the file and its directory with Win32 calls instead of starting PowerShell (median open time
  877.66 ms → 7.58 ms in the benchmark). New session paths still use the PowerShell provisioning.
- `sgram-client`: `download_message_media_from` (and `download_message_media_to`) fetch up to four
  512 KiB blocks at a time for documents of known size, and still write them in file order. Each
  block's length is checked; an expired file reference drops pending blocks and resumes at the
  first unwritten byte. Resuming a 100 MiB download from 50 MiB was 2.5–2.8× faster than Telethon.

## v2.0.0 — 2026-12-18

Major version: the public API of `sgram-client` changed (chrono → jiff).

- `sgram-client` 0.11.0: the `chrono` crate was marked unmaintained (RUSTSEC-2026-0543) and was
  replaced by `jiff` 1.1. These now return `jiff::Timestamp` (before, `chrono::DateTime<Utc>`):
  `Message::date`, `Message::edit_date`, `Media::creation_date`, `Participant::date` and
  `Permissions::due`. The search filters `min_date` and `max_date` now take `&jiff::Timestamp`
  (before, `&DateTime<FixedOffset>`).
- Migrating: depend on `jiff` and use `Timestamp` where you used `DateTime<Utc>`. To convert,
  `Timestamp::from_second(dt.timestamp())?`; to format, `ts.strftime("%Y-%m-%d %H:%M:%S UTC")`.
- The `messages` command of the CLI prints dates exactly as before (`2023-11-14 22:13:20 UTC`).
- Dependencies at their newest major versions: Rust toolchain 1.100.1 (minimum supported stays 1.95),
  `aes` 0.9 + `ctr` 0.10, `sha1` 0.11, `sha2` 0.11 + `hmac` 0.13 + `pbkdf2` 0.13,
  `num-bigint` 0.5 + `glass_pumpkin` 2.0.0, `getrandom` 0.4, `libsql` 0.10, `html5ever` 0.40,
  `toml` 1.2. MTProto cryptography is proven byte-for-byte equal with recorded vectors
  (SHA-1, SHA-256, AES-IGE, AES-256-CTR, 2FA PBKDF2) and a 2048-bit safe-prime test.
- Internal crates without API changes: `sgram-crypto` 0.8.1, `sgram-mtproto` 0.8.1,
  `sgram-mtsender` 0.8.3, `sgram-tl-gen` 0.8.1.
- `cargo deny check advisories` passes with no exceptions.

## v1.2.0 — 2026-11-11

- `sgram-client` 0.10.0: new `Client::download_message_media_from(message, offset, writer)` resumes a
  download from any 512 KiB boundary.
- An expired file reference (`FILE_REFERENCE_*`, `FILEREF_UPGRADE_NEEDED`) is now refreshed **at any
  point** of a download (up to 3 times), continuing at the exact byte where it stopped. Proven with a
  simulated Telegram (`download_resuming` + `ChunkSource`).
- CDN probe on a large public channel: 0 CDN redirects in 21 downloads (media up to 20 MiB) while
  requesting `cdn_supported: false`. CDN download is not implemented.
- Benchmark against Telethon 1.45.0 (+ cryptg): S-Gram ~2.2–2.4× faster, with less memory and CPU.
  See [bench/RESULTS.md](bench/RESULTS.md).

## v1.1.0 — 2026-11-10

- Live proofs on a dedicated test account: receive and reply, edit and `refetch`, photo and voice,
  channel and group download.
- `MemorySession::snapshot()` so a consumer can store the session with its own (encrypted) storage.
- 0 known advisories with all features; CI checks advisories with `--all-features`. The `proxy`
  feature now resolves the proxy host with the system resolver (`hickory-resolver` removed).
- No more `todo!()` panics: `Message::refetch` returns an error for a deleted message; banned or
  departed non-user participants are supported (`Participant.peer`).
- API changes (`sgram-client` 0.9.0): `Participant.user` → `Participant.peer`;
  `Message::refetch(&mut self) -> Result`; `get_messages_by_id` returns `None` for deleted messages;
  new `download_message_media_to` with file reference refresh.

## v1.0.x — 2026-10

- Minimal Telegram engine: CLI `sgram` (status, login, dialogs, messages, download, send-file) and the
  MTProto crates (fork of grammers).
