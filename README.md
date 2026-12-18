<p align="center">
  <img src="assets/mascot.png" alt="Mascote mensageiro" width="280">
</p>

# S-Gram

A set of Rust crates to interact with Telegram's API (MTProto).

The `sgram` binary is the minimal Telegram engine in this repository. It owns direct Telegram
authentication, session persistence, conversation/message reads, media download and file send.
Orchestration, acquisition workflows and chat cloning are intentionally outside its scope.

## S-Gram vs Telethon (Python): measured, not claimed

We compared S-Gram with **Telethon 1.45.0**, a widely used Python Telegram client, in its **best
setup** (with the `cryptg` C accelerator active). Same account, same channel, same files, same
wired network, runs **alternated** so both saw the same conditions; every download was checked
byte for byte.

| Download | S-Gram (Rust) | Telethon (Python) | S-Gram advantage |
|---|---|---|---|
| 10 MiB — speed (median of 4) | **1.26 MiB/s** | 0.57 MiB/s | **2.2× faster** |
| 100 MiB — speed (median of 4) | **1.79 MiB/s** | 0.75 MiB/s | **2.4× faster** |
| 10 MiB — peak memory | **32 MiB** | 108 MiB | **3.4× less** |
| 100 MiB — peak memory | **212 MiB** | 378 MiB | **1.8× less** |
| 100 MiB — CPU time | **2.4 s** | 6.8 s | **2.8× less** |

**S-Gram was faster in all 8 side-by-side comparisons.** Uploading is also parallel in S-Gram
(4 workers: 110 MiB in 12 s); Telethon uploads one part at a time (per its source code; its upload
speed was not measured).

How it was measured (and its limits): one Windows 11 notebook, one wired network, one day,
10 and 100 MiB files, 4 alternated rounds. Absolute speeds were low for both (≈1–2 MiB/s, cause
unknown); the comparison holds because both ran under the same conditions. Memory includes the
downloaded file and its check copy in both programs. Parallel download and 1 GiB files were not
measured. Full data and method: [`bench/RESULTS.md`](bench/RESULTS.md);
tools: [`sgram/examples/medir_download.rs`](sgram/examples/medir_download.rs) and
[`bench/telethon/medir.py`](bench/telethon/medir.py).

Beyond speed, S-Gram 1.2.0 closes the download gaps found in a code comparison with Telethon:
it resumes a download from any 512 KiB boundary and refreshes an expired file reference at any
point of the download, continuing at the exact byte where it stopped.

### Download resumption

On 2026-12-08, the S-Gram 1.2.1 candidate resumed known-size documents with up to four
512 KiB requests in flight and wrote blocks in file order. Telethon 1.46.0 ran with
`cryptg` 0.6.1. Both clients reused their authorized sessions from the previous run
and used the same documents. Each fresh process
finished a download from a durable half-file checkpoint. Recovery includes opening
the session, reconnecting, locating the document and syncing the finished file.

| Platform | File / checkpoint | S-Gram remainder | Telethon remainder | S-Gram recovery | Telethon recovery | Faster recovery |
|---|---|---:|---:|---:|---:|---|
| Windows 11 | 10 MiB / 5 MiB | 1.65 s | 3.32 s | 2.71 s | 4.65 s | S-Gram 1.72× |
| Windows 11 | 100 MiB / 50 MiB | 7.35 s | 23.11 s | 8.59 s | 24.39 s | S-Gram 2.84× |
| Ubuntu 24.04 (WSL2) | 10 MiB / 5 MiB | 1.94 s | 3.61 s | 3.34 s | 4.98 s | S-Gram 1.49× |
| Ubuntu 24.04 (WSL2) | 100 MiB / 50 MiB | 10.55 s | 28.17 s | 11.81 s | 29.37 s | S-Gram 2.49× |

S-Gram recovered faster in all 16 paired rounds. The table shows medians of four
rounds per size and platform. All 32 finished files matched the fixture bytes.
See the [per-round results](bench/RESULTS.md#download-resumption-with-ordered-prefetch) and the
[previous run](bench/RESULTS.md#download-resumption-after-native-windows-permission-checks).

## CLI quick start

```sh
cargo install --git https://github.com/victor1mor/S-Gram --tag v2.0.0 sgram --locked
export TG_ID=12345
export TG_HASH=your_api_hash
sgram login
sgram dialogs --limit 20
```

On PowerShell, set variables with `$env:TG_ID = "12345"` and
`$env:TG_HASH = "your_api_hash"`. See [the binary documentation](sgram/) for every command,
accepted peer format, security notes and troubleshooting.

## Current status

Release notes are in [CHANGELOG.md](CHANGELOG.md).
Use Rust 1.100.1 (pinned in `rust-toolchain.toml`; the minimum supported is 1.95). The supported distribution is Git, not crates.io.
The command above pins the release tag `v2.0.0` (on `main`, with live proofs on a dedicated test
account: receive and reply, edit and refetch, photo and voice, channel and group download, resuming
a download; 0 known advisories with all features).
The repository is public: install directly from Git, as above.
To test a local candidate: `cargo install --path sgram --locked`.

For an up-to-date taste of how the library looks, refer to the [client examples] folder.

Build the API reference with `cargo doc --workspace --all-features --no-deps --locked`.
For library consumption, see [sgram-client](sgram-client/README.md). Pin all S-Gram Git dependencies
to the same reviewed commit for reproducibility; commit the consumer's lockfile.

## Validation

Run `cargo fmt --all -- --check`, `cargo test --workspace --all-features --locked`,
`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`,
`cargo build --release --locked` and `cargo deny --locked check advisories`.
Check production dependency licenses with `cargo deny --locked --all-features --exclude-dev check licenses`.
`pwsh -File scripts/check-consumer.ps1` verifies a separate Git snapshot and installs the CLI.
The snapshot excludes ignored session files and contains the current source changes, not just HEAD.
CI runs on Windows and Ubuntu and uploads the release binary. Live Telegram tests are opt-in;
they are not part of an offline test pass. See [SECURITY.md](SECURITY.md) for session handling.

## Crates

![Diagram depicting the crate hierarchy](assets/crate-hierarchy.svg)

* **[sgram-client]**: high-level API. Depends on:
  * `sgram-tl-types` to both [invoke requests] and wrap [raw types].
  * `sgram-session` to persist home [datacenter], logged-in user and [cache peers].
  * `sgram-mtsender` to connect to Telegram's servers and exchange messages.
  * `sgram-crypto` to support [Two-Factor Authentication] logins.
* **[sgram-mtsender]**: network connection to Telegram. Depends on:
  * `sgram-tl-types` to initialize the connection and offer an ergonomic [RPC interface].
  * `sgram-session` to persist the DC configuration and corresponding [Authorization Key]s.
  * `sgram-mtproto` to serialize messages and manage the connection state.
  * `sgram-crypto` for efficient buffer usage.
* **[sgram-session]**: session storages for the client. Depends on:
  * `sgram-tl-types` to provide a more ergonomic interface over peers.
* **[sgram-mtproto]**: implementation of the [Mobile Transport Protocol]. Depends on:
  * `sgram-tl-types` to invoke and parse the core messages of the protocol.
  * `sgram-crypto` to encrypt the communication with Telegram.
* **[sgram-tl-types]**: generated Rust types for a certain layer. Depends on:
  * `sgram-tl-gen` to generate the Rust code that makes up the crate itself.
  * `sgram-tl-parser` to parse the TL files with all definitions used by Telegram.
* **[sgram-crypto]**: cryptography-related methods.
* **[sgram-tl-gen]**: Rust code generator from TL definitions. Depends on:
  * `sgram-tl-parser` to compose functions referencing the parsed definition types.
* **[sgram-tl-parser]**: a [Type Language] parser.

## Security

It is recommended to always use [cargo-crev] to verify the trustworthiness of each of your
dependencies, including this one.

This code has not been independently audited. If you're using these crates where security is
critical, you are strongly encouraged to review at least `sgram-crypto` and the authentication
part of `sgram-mtproto`. If you know of a published audit, please open an issue so it can be
linked here.

## License

All the libraries and binaries contained in this repository are licensed under either of

* Apache License, Version 2.0 ([LICENSE-APACHE] or
  http://www.apache.org/licenses/LICENSE-2.0)

* MIT license ([LICENSE-MIT] or http://opensource.org/licenses/MIT)

at your option.

## Contribution

Contributions are welcome via issues and pull requests.

It is recommended to run these commands to make the Git experience a bit nicer:

```sh
git config --local blame.ignoreRevsFile .git-blame-ignore-revs
cp pre-commit .git/hooks/
```

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

[client examples]: sgram-client/examples
[Mobile Transport Protocol]: https://core.telegram.org/mtproto
[Type Language]: https://core.telegram.org/mtproto/TL
[sgram-client]: sgram-client/
[sgram-crypto]: sgram-crypto/
[sgram-mtproto]: sgram-mtproto/
[sgram-mtsender]: sgram-mtsender/
[sgram-session]: sgram-session/
[sgram-tl-gen]: sgram-tl-gen/
[sgram-tl-parser]: sgram-tl-parser/
[sgram-tl-types]: sgram-tl-types/
[invoke requests]: https://core.telegram.org/methods
[raw types]: https://core.telegram.org/schema
[datacenter]: https://core.telegram.org/api/datacenter
[cache peers]: https://core.telegram.org/api/peers
[Two-Factor Authentication]: https://core.telegram.org/api/srp
[RPC interface]: https://core.telegram.org/api/invoking
[Authorization Key]: https://core.telegram.org/mtproto/auth_key
[cargo-crev]: https://github.com/crev-dev/cargo-crev
[LICENSE-APACHE]: LICENSE-APACHE
[LICENSE-MIT]: LICENSE-MIT
