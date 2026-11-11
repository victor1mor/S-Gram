//! Example demonstrating the RichTextBuilder feature.
//!
//! The `TG_ID` and `TG_HASH` environment variables must be set.
//!
//! Then, run it as:
//!
//! ```sh
//! cargo run --example rich_text -- BOT_TOKEN
//! ```
//!
//! Send the message "rich" to the bot to see it in action!

use std::env;
use std::sync::Arc;

use sgram_client::Client;
use sgram_client::client::UpdatesConfiguration;
use sgram_client::message::{InputMessage, RichTextBuilder};
use sgram_client::update::Update;
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;
use simple_logger::SimpleLogger;
use tokio::runtime;
use tokio::task::JoinSet;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

const SESSION_FILE: &str = "rich_text.session";

async fn handle_update(client: Client, update: Update) {
    match update {
        Update::NewMessage(message) if !message.outgoing() => {
            let peer = message.peer().unwrap();

            if message.text().to_lowercase() == "rich" {
                println!("Sending rich message to {}", message.peer_id());

                let builder = RichTextBuilder::new()
                    .text("Hello! This is a ")
                    .bold("Rich Message")
                    .text(" created with the native Builder.\n\n")
                    .italic("No Markdown or HTML parsing was needed! ")
                    .text("This avoids syntax bugs.\n\n")
                    .text("Here is a secret: ")
                    .spoiler("S-Gram is awesome")
                    .text(".\n\n")
                    .expandable_blockquote("And this is an expandable blockquote with lots of technical details inside that you might not want to see by default unless you click on it!");

                let msg = InputMessage::new().rich_text(builder);

                if let Err(e) = client.send_message(peer.to_ref().await.unwrap(), msg).await {
                    println!("Failed to send rich message! {e}");
                };
            } else {
                let _ = client
                    .send_message(
                        peer.to_ref().await.unwrap(),
                        "Send 'rich' to test the Rich Text Builder.",
                    )
                    .await;
            }
        }
        _ => {}
    }
}

async fn async_main() -> Result {
    SimpleLogger::new()
        .with_level(log::LevelFilter::Info)
        .init()
        .unwrap();

    let api_id = env!("TG_ID").parse().expect("TG_ID invalid");
    let token = env::args().nth(1).expect("token missing");

    let session = Arc::new(SqliteSession::open(SESSION_FILE).await?);
    let SenderPool {
        runner,
        updates,
        handle,
        ..
    } = SenderPool::new(Arc::clone(&session), api_id);
    let client = Client::new(handle);
    let pool_task = tokio::spawn(runner.run());

    if !client.is_authorized().await? {
        println!("Connecting to Telegram...");
        client.bot_sign_in(&token, env!("TG_HASH")).await?;
        println!("Connected! Send 'rich' to the bot.");
    }

    let mut join_set = JoinSet::new();

    let updates_task = {
        let client = client.clone();
        let mut updates = client
            .stream_updates(updates, UpdatesConfiguration::default())
            .await?;
        tokio::spawn(async move {
            while let Ok(update) = updates.next().await {
                join_set.spawn(handle_update(client.clone(), update));
            }
        })
    };

    tokio::select! {
        _ = tokio::signal::ctrl_c() => println!("Got SIGINT; quitting early"),
    }

    drop(client);
    let _ = updates_task.await;
    let _ = pool_task.await;

    Ok(())
}

fn main() -> Result {
    runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async_main())
}
