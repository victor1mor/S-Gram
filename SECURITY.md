# Security and supported scope

S-Gram is a pre-release Rust Telegram client and CLI, distributed from this Git repository.
It has not received an independent cryptographic audit. Automated checks and this remediation
do not constitute a guarantee against all vulnerabilities. See CHANGELOG.md for release notes and bench/RESULTS.md for measurements.

Treat session databases and their SQLite sidecars as account credentials. Do not upload them,
attach them to issues, store them in shared directories, or print authentication data in logs.
The default CLI session lives in a private per-user directory. Explicit paths must meet the same
access-control requirements; storage rejects shared ACLs, symlinks and unsupported schema versions.
Local administrators and processes running as your user remain inside the trust boundary.
If an old session was exposed, restricting its ACL cannot revoke copies: review active sessions
in Telegram and revoke/re-authorize as appropriate. The migration script preserves the original
under a private ACL rather than deleting authorization material.

Network inputs have bounded factorization work, validated encrypted envelopes and session IDs,
a bounded replay window, limited nesting, and a 16 MiB gzip expansion ceiling. Protocol checks
follow https://core.telegram.org/mtproto/security_guidelines. Server clock correction messages
are exceptions to the freshness window. Keep your system clock synchronized.
2FA uses an operating-system-generated private exponent; malformed or unsupported SRP
parameters fail explicitly. See https://core.telegram.org/api/srp.

File transfers are bounded to 4 GiB. Downloads are sequential; known sizes must match exactly.
Use directories you control for downloaded files. No resumable transfer or CDN implementation
is promised. Timeouts do not imply that Telegram failed to deliver a message. Do not blindly retry
mutating RPCs. Account creation and paid-login flows require an official client.

Report vulnerabilities privately to the repository owner; never include a session file, phone
number, API hash, token, password or login code in a public issue. No paid bounty or response SLA
is implied. Dependency advisories are checked by CI without an ignore list.

The automated production-license gate covers normal/build dependencies with all features.
The test-only `socks5-server` and `socks5-proto` dependencies declare GPL-3.0-or-later;
they are not part of the CLI/runtime dependency graph. Do not redistribute test executables
as if every included dependency used this project's dual license. This is dependency inventory,
not a legal opinion or a replacement for reviewing licenses before redistribution.
