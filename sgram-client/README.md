# sgram-client

This library is a higher-level interface to interact with Telegram's API.

It contains the code necessary to create a client, connect to the API and
make Remote Procedure Calls (RPC) to it, such as signing in or sending a
message.

The library is in development. Add it to your `Cargo.toml` as a dependency:

```toml
sgram-client = { git = "https://github.com/victor1mor/S-Gram", tag = "v1.2.0" }
```

Please note that traits across versions are not always compatible.
If you depend on other `sgram-` crates, be sure all of them use
the same Git tag. The example pins the release tag `v1.0.1`.
The repository is private and requires authorized Git access.
These crates are distributed through Git; the workspace does not publish to crates.io.

Session persistence methods now return `std::io::Result`. Handle those errors, as well as the
results from `client.stream_updates(...).await` and `updates.sync_update_state().await`.
Optional convenience peer lookups return `None` when the cache cannot be read; call
`Session::peer_ref` directly if you need the underlying storage error.
SQLite requires a private parent directory (0700 on Unix; current-user-only ACL on Windows).
Existing shared session paths are rejected, not silently modified.

Note that `sgram-tl-types` (needed to `client.invoke` "raw" functions)
is currently re-exported from within this crates, so it's easier to use the
re-export than to depend on the crate separatedly:

```rust
use sgram_client::sgram_tl_types as tl;
```

[dep-git]: https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#specifying-dependencies-from-git-repositories
