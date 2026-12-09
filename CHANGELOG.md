# Changelog

## Unreleased

- Update the Telegram API schema to layer 237 from Telegram Desktop 7.5.2. A live test verified
  `help.getConfig` and `get_me` on an authenticated session.
- Public timestamps and the `min_date` and `max_date` message filters use UTC
  `time::OffsetDateTime`. Use `unix_timestamp()` for Unix seconds. Existing session snapshots
  retain their hexadecimal authentication-key format.
- Raw inline buttons now use `KeyboardInlineButton` and `InlineButtonType`. Raw join results
  use `messages.ChatInviteJoinResult` with `Ok` and `WebView` variants. High-level button
  builders and chat-join method signatures stay compatible.
- Raw poll types use boxing for recursive fields. High-level media and poll accessors
  retain their existing signatures.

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
