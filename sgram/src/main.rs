// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

#![deny(unsafe_code)]

use std::env;
use std::error::Error;
#[cfg(test)]
use std::fs;
use std::io::{self, BufRead as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use sgram_client::media::Downloadable;
use sgram_client::message::InputMessage;
use sgram_client::{Client, SignInError};
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;
use sgram_session::types::PeerRef;
use tempfile::NamedTempFile;
use tokio::runtime;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const DEFAULT_SESSION: &str = "";
const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 100;
const HELP: &str = "\
S-Gram — motor Telegram mínimo

Usage:
  sgram [--session PATH] status
  sgram [--session PATH] login
  sgram [--session PATH] dialogs [--limit N]
  sgram [--session PATH] messages PEER [--limit N]
  sgram [--session PATH] download PEER MESSAGE_ID DESTINATION
  sgram [--session PATH] send-file PEER FILE

PEER: me, @username, or a numeric Bot API dialog ID printed by `dialogs`.
N must be between 1 and 100 (default: 20).
TG_ID must be a positive integer. TG_HASH is required only for login.
Default session: LOCALAPPDATA/S-Gram/sgram.session (Windows) or HOME/.sgram/sgram.session.
Explicit sessions require a private parent directory. RPC timeout: 60 seconds.
A timeout during send-file does not prove failure: check Saved Messages before retrying.
";

#[derive(Debug, PartialEq)]
struct Options {
    session: PathBuf,
    command: Command,
}

#[derive(Debug, PartialEq)]
enum Command {
    Help,
    Version,
    Status,
    Login,
    Dialogs {
        limit: usize,
    },
    Messages {
        peer: String,
        limit: usize,
    },
    Download {
        peer: String,
        message_id: i32,
        destination: PathBuf,
    },
    SendFile {
        peer: String,
        file: PathBuf,
    },
}

struct Config {
    api_id: i32,
    api_hash: String,
    session: PathBuf,
}

fn invalid(message: impl Into<String>) -> Box<dyn Error> {
    io::Error::new(io::ErrorKind::InvalidInput, message.into()).into()
}

fn parse_limit(args: &[String]) -> Result<usize> {
    match args {
        [] => Ok(DEFAULT_LIMIT),
        [flag, value] if flag == "--limit" => {
            let limit = value
                .parse::<usize>()
                .map_err(|_| invalid("--limit must be an integer between 1 and 100"))?;
            if !(1..=MAX_LIMIT).contains(&limit) {
                return Err(invalid("--limit must be between 1 and 100"));
            }
            Ok(limit)
        }
        _ => Err(invalid("expected optional `--limit N`")),
    }
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options> {
    let mut args: Vec<String> = args.into_iter().collect();
    let mut session = PathBuf::from(DEFAULT_SESSION);

    if args.first().is_some_and(|arg| arg == "--session") {
        if args.len() < 2 || args[1].is_empty() {
            return Err(invalid("--session requires a path"));
        }
        session = PathBuf::from(&args[1]);
        args.drain(..2);
    }

    let command = match args.first().map(String::as_str) {
        None => Command::Help,
        Some("help" | "--help" | "-h") if args.len() == 1 => Command::Help,
        Some("--version" | "-V") if args.len() == 1 => Command::Version,
        Some("status") if args.len() == 1 => Command::Status,
        Some("login") if args.len() == 1 => Command::Login,
        Some("dialogs") => Command::Dialogs {
            limit: parse_limit(&args[1..])?,
        },
        Some("messages") if args.len() >= 2 => Command::Messages {
            peer: args[1].clone(),
            limit: parse_limit(&args[2..])?,
        },
        Some("download") if args.len() == 4 => Command::Download {
            peer: args[1].clone(),
            message_id: args[2]
                .parse()
                .map_err(|_| invalid("MESSAGE_ID must be a 32-bit integer"))?,
            destination: PathBuf::from(&args[3]),
        },
        Some("send-file") if args.len() == 3 => Command::SendFile {
            peer: args[1].clone(),
            file: PathBuf::from(&args[2]),
        },
        Some(command) => {
            return Err(invalid(format!(
                "invalid arguments for `{command}`; run `sgram help`"
            )));
        }
    };

    Ok(Options { session, command })
}

fn load_config(session: PathBuf, login: bool) -> Result<Config> {
    let api_id = env::var("TG_ID")
        .map_err(|_| invalid("TG_ID is not set"))?
        .parse::<i32>()
        .map_err(|_| invalid("TG_ID must be a 32-bit integer"))?;
    if api_id <= 0 {
        return Err(invalid("TG_ID must be positive"));
    }
    let api_hash = env::var("TG_HASH").unwrap_or_default();
    if login && (api_hash.len() != 32 || !api_hash.bytes().all(|c| c.is_ascii_hexdigit())) {
        return Err(invalid("TG_HASH must contain 32 hexadecimal characters"));
    }
    let session = if session.as_os_str().is_empty() {
        #[cfg(windows)]
        let root = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("S-Gram"));
        #[cfg(not(windows))]
        let root = env::var_os("HOME")
            .map(PathBuf::from)
            .map(|p| p.join(".sgram"));
        root.ok_or_else(|| {
            invalid("home directory unavailable; provide --session in a private directory")
        })?
        .join("sgram.session")
    } else {
        session
    };
    Ok(Config {
        api_id,
        api_hash,
        session,
    })
}

async fn connect(config: &Config) -> Result<Client> {
    let session = Arc::new(SqliteSession::open(&config.session).await?);
    let SenderPool { runner, handle, .. } = SenderPool::new(session, config.api_id);
    drop(tokio::spawn(runner.run()));
    Ok(Client::new(handle))
}

async fn require_authorized(client: &Client) -> Result<()> {
    if !client.is_authorized().await? {
        return Err(invalid("session is not authorized; run `sgram login`"));
    }
    Ok(())
}

async fn resolve_peer(client: &Client, spec: &str) -> Result<PeerRef> {
    if spec == "me" {
        return client
            .get_me()
            .await?
            .to_ref()
            .await
            .ok_or_else(|| invalid("Saved Messages peer is unavailable"));
    }
    if let Some(username) = spec.strip_prefix('@') {
        if username.is_empty() {
            return Err(invalid("peer username must not be empty"));
        }
        let peer = client
            .resolve_username(username)
            .await?
            .ok_or_else(|| invalid(format!("peer `{spec}` was not found")))?;
        return peer
            .to_ref()
            .await
            .ok_or_else(|| invalid(format!("peer `{spec}` is not usable by this session")));
    }

    let id = spec
        .parse::<i64>()
        .map_err(|_| invalid("PEER must be `me`, @username, or a numeric dialog ID"))?;
    let mut dialogs = client.iter_dialogs();
    while let Some(dialog) = dialogs.next().await? {
        if dialog.peer_id().bot_api_dialog_id() == id {
            return Ok(dialog.peer_ref());
        }
    }
    Err(invalid(format!("peer `{spec}` was not found in dialogs")))
}

fn prompt_line(prompt: &str) -> Result<String> {
    eprint!("{prompt}");
    io::stderr().flush()?;
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let value = line.trim().to_owned();
    if value.is_empty() {
        return Err(invalid("input must not be empty"));
    }
    Ok(value)
}

fn finish_download(temporary: NamedTempFile, destination: &Path) -> Result<()> {
    temporary.as_file().sync_all()?;
    temporary
        .persist_noclobber(destination)
        .map_err(|e| e.error)?;
    Ok(())
}

// Keep user/server text on one terminal line; escape controls and bidi formatting.
fn safe_text(text: &str) -> String {
    text.chars().flat_map(|c| {
        if c.is_control() || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            c.escape_default().collect::<Vec<_>>()
        } else { vec![c] }
    }).collect()
}

async fn run(options: Options) -> Result<()> {
    if options.command == Command::Help {
        print!("{HELP}");
        return Ok(());
    }

    if options.command == Command::Version {
        println!("sgram {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let config = load_config(options.session, options.command == Command::Login)?;
    let client = connect(&config).await?;

    match options.command {
        Command::Help | Command::Version => unreachable!(),
        Command::Status => println!(
            "{}",
            if client.is_authorized().await? {
                "authorized"
            } else {
                "unauthorized"
            }
        ),
        Command::Login => {
            if client.is_authorized().await? {
                println!("already authorized");
                return Ok(());
            }
            let phone = prompt_line("Phone (international format): ")?;
            let token = client.request_login_code(&phone, &config.api_hash).await?;
            let code = rpassword::prompt_password("Login code: ")?;
            if code.trim().is_empty() {
                return Err(invalid("login code must not be empty"));
            }
            match client.sign_in(&token, code.trim()).await {
                Ok(_) => {}
                Err(SignInError::PasswordRequired(password_token)) => {
                    let hint = safe_text(password_token.hint().unwrap_or("none"));
                    let password =
                        rpassword::prompt_password(format!("2FA password (hint: {hint}): "))?;
                    if password.is_empty() {
                        return Err(invalid("2FA password must not be empty"));
                    }
                    client.check_password(password_token, password).await?;
                }
                Err(error) => return Err(error.into()),
            }
            println!("authorized");
        }
        Command::Dialogs { limit } => {
            require_authorized(&client).await?;
            let mut dialogs = client.iter_dialogs().limit(limit);
            while let Some(dialog) = dialogs.next().await? {
                let peer = dialog.peer();
                println!(
                    "{}\t{}\t{}",
                    peer.id().bot_api_dialog_id(),
                    peer.username()
                        .map(|name| format!("@{}", safe_text(name)))
                        .unwrap_or_default(),
                    safe_text(peer.name().unwrap_or_default())
                );
            }
        }
        Command::Messages { peer, limit } => {
            require_authorized(&client).await?;
            let peer = resolve_peer(&client, &peer).await?;
            let mut messages = client.iter_messages(peer).limit(limit);
            while let Some(message) = messages.next().await? {
                println!(
                    "{}\t{}\t{}\t{}",
                    message.id(),
                    message.date().format(time::macros::format_description!(
                        "[year]-[month]-[day] [hour]:[minute]:[second] UTC"
                    ))?,
                    safe_text(message.text()),
                    if message
                        .media()
                        .is_some_and(|m| m.to_raw_input_location().is_some())
                    {
                        "media"
                    } else {
                        ""
                    },
                );
            }
        }
        Command::Download {
            peer,
            message_id,
            destination,
        } => {
            require_authorized(&client).await?;
            if destination.exists() {
                return Err(invalid(format!(
                    "destination `{}` already exists",
                    destination.display()
                )));
            }
            let peer = resolve_peer(&client, &peer).await?;
            let message = client
                .get_messages_by_id(peer, &[message_id])
                .await?
                .pop()
                .flatten()
                .ok_or_else(|| invalid(format!("message `{message_id}` was not found in peer")))?;
            let media = message.media().ok_or_else(|| {
                invalid(format!("message `{message_id}` has no downloadable media"))
            })?;
            let parent = destination
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let temporary = NamedTempFile::new_in(parent)?;
            let mut writer = tokio::fs::File::from_std(temporary.as_file().try_clone()?);
            client.download_media_to(&media, &mut writer).await?;
            writer.sync_all().await?;
            drop(writer);
            finish_download(temporary, &destination)?;
            println!("{}", safe_text(&destination.to_string_lossy()));
        }
        Command::SendFile { peer, file } => {
            require_authorized(&client).await?;
            if !file.is_file() {
                return Err(invalid(format!(
                    "file `{}` does not exist or is not a file",
                    file.display()
                )));
            }
            let peer = resolve_peer(&client, &peer).await?;
            let uploaded = client.upload_file(&file).await?;
            let message = client
                .send_message(peer, InputMessage::new().document(uploaded))
                .await?;
            println!("{}", message.id());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let options = match parse_args(env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("error: {}", safe_text(&error.to_string()));
            return ExitCode::from(2);
        }
    };
    let runtime = match runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("error: cannot start runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(run(options)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {}", safe_text(&error.to_string()));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_and_rejects_bad_limits() {
        assert_eq!(
            parse_args(["messages", "@alice", "--limit", "3"].map(str::to_owned)).unwrap(),
            Options {
                session: DEFAULT_SESSION.into(),
                command: Command::Messages {
                    peer: "@alice".into(),
                    limit: 3,
                },
            }
        );
        assert!(parse_args(["dialogs", "--limit", "0"].map(str::to_owned)).is_err());
        assert!(parse_args(["download", "@alice", "bad", "file"].map(str::to_owned)).is_err());
    }

    #[test]
    fn finalizes_without_overwriting() {
        let root = tempfile::tempdir().unwrap();
        let destination = root.path().join("download.bin");
        let mut temporary = NamedTempFile::new_in(root.path()).unwrap();
        temporary.write_all(b"new").unwrap();
        finish_download(temporary, &destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"new");

        let mut temporary = NamedTempFile::new_in(root.path()).unwrap();
        temporary.write_all(b"replacement").unwrap();
        assert!(finish_download(temporary, &destination).is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"new");
    }

    #[test]
    fn escapes_terminal_controls() {
        assert_eq!(
            safe_text("a\x1b[2J\n\t\u{202e}b"),
            "a\\u{1b}[2J\\n\\t\\u{202e}b"
        );
    }
}
