# sgram

`sgram` is a small command-line Telegram engine built directly on the workspace's client,
sender and SQLite session crates. It is not a daemon, server, GUI, job runner or cloning tool.

## Install

Build or install from the repository root:

```sh
cargo build --release --locked
cargo install --path sgram --locked
```

The local release binary is `target/release/sgram` (`sgram.exe` on Windows).

## Configure

Create a Telegram API application at <https://my.telegram.org/> and set its numeric API ID and API
hash at runtime. Do not put either value in source code.

```sh
# Linux/macOS
export TG_ID=12345
export TG_HASH=your_api_hash

# PowerShell
$env:TG_ID = "12345"
$env:TG_HASH = "your_api_hash"
```

The default session is `%LOCALAPPDATA%/S-Gram/sgram.session` on Windows and
`$HOME/.sgram/sgram.session` on Unix. The private directory is created automatically.
`TG_ID` must be positive; `TG_HASH` (32 hexadecimal characters) is needed only for login.
Override the session with `--session PATH`, for example:

```sh
sgram --session C:\private\account.session status
```

## Commands

Help never needs credentials:

```sh
sgram help
```

Login persists the authorization in the session file. The login code and 2FA password are read
without terminal echo.

```sh
sgram login
sgram status
```

List conversations and recent messages. Limits are 1 through 100 and default to 20.

```sh
sgram dialogs --limit 20
sgram messages me --limit 10
sgram messages @public_username --limit 10
sgram messages -1001234567890 --limit 10
```

Each message line contains its ID, date, text and an optional final `media` marker.

`PEER` accepts exactly:

- `me` for Saved Messages;
- `@username` for a public Telegram username;
- a numeric Bot API dialog ID printed by `dialogs`.

Numeric IDs are resolved from the account's dialogs so the cached access hash is reused. A peer
that is neither public nor present in dialogs is rejected.

Download media from one message. The destination must not exist.

```sh
sgram download @public_username 123 ./photo.jpg
```

The download is written through a retained temporary-file handle in the destination directory.
On success it is persisted without overwriting an existing file; on failure the temporary file
is cleaned up. Use a destination directory controlled by your account, not an untrusted shared path.
Offset resume and overwrite mode are intentionally not implemented.

Upload and send a file as a document:

```sh
sgram send-file me ./fixture.txt
```

The command prints the sent message ID. It does not queue, cache or delete the message.

## Output and exit status

Successful results go to stdout. Prompts and diagnostics go to stderr. Invalid arguments exit
with code 2; configuration, session, network, peer, media and file failures exit nonzero.

## Security

- Protect the session file like a password: it contains Telegram authorization material.
- Keep `TG_HASH`, login codes and 2FA passwords out of shell history, logs and bug reports.
- The CLI never prints those secrets. Password/code input uses `rpassword` to disable echo.
- Downloads never overwrite an existing destination.
- Session parents must be private: Unix mode 0700 and file mode 0600, or a Windows ACL
  allowing only your account, Administrators and SYSTEM. Shared paths and reparse points are rejected.
- On Windows migrate an old session with `powershell -NoProfile -File scripts/migrate-session.ps1
  -Source <old.session> -Destination <private-directory>/sgram.session`. Close all clients first.
  The script verifies byte equality and retains the original with a private ACL for recovery.
- This project has not received an independent security audit; see the repository security note.

## Limitations

- User login only; bot-token login is not exposed by this binary.
- No download resume, overwrite flag, progress UI, JSON/IPC contract or background service.
- Peer lookup is limited to Saved Messages, public usernames and numeric IDs already in dialogs.
- Telegram actions require network access and may return flood-wait or permission errors.
- RPCs have a 60-second response deadline; initialization is limited to 30 seconds and
  the high-level retry loop to 120 seconds. A send timeout can mean delivery is unknown;
  inspect the destination before retrying. Cancellation cannot recall already sent data.
- Sequential downloads use at most 512 KiB per network chunk; files are limited to 4 GiB.
  Premium/account limits still apply. Known-length downloads and uploads reject truncation.
- CDN redirects and paid-login responses fail explicitly; their flows are not implemented.

## Troubleshooting

- `TG_ID is not set`: set the positive numeric application ID in the same shell.
- `TG_HASH must contain 32 hexadecimal characters`: supply the application hash for login.
- `session is not authorized`: run `sgram login` with the same `--session` path.
- `peer ... was not found`: run `sgram dialogs` and use its numeric ID, or use `@username`.
- `message ... has no downloadable media`: choose a message containing downloadable media.
- `destination ... already exists`: choose a new path; overwrite is deliberately disabled.
