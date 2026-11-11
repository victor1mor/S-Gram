//! Example demonstrating the S-Gram Event Dispatcher.
//!
//! The `TG_ID` and `TG_HASH` environment variables must be set.
//!
//! Then, run it as:
//!
//! ```sh
//! cargo run --example event_dispatcher -- BOT_TOKEN
//! ```
//!
//! Send the message "ping" to the bot. Also try adding the bot to a group
//! to see the `ChatAction` in action!

use std::env;
use std::sync::Arc;

use sgram_client::Client;
use sgram_client::events::Dispatcher;
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;
use simple_logger::SimpleLogger;
use tokio::runtime;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

const SESSION_FILE: &str = "dispatcher.session";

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
        println!("Connected! Send 'ping' to the bot or add it to a group.");
    }

    // Create the Dispatcher
    let mut dispatcher = Dispatcher::new(client.clone());

    let client_clone = client.clone();

    // Register NewMessage handler
    dispatcher.on_new_message(move |msg| {
        let client = client_clone.clone();
        async move {
            if !msg.outgoing() && msg.text().to_lowercase() == "ping" {
                println!("Received ping! Sending pong...");
                let peer = msg.peer().unwrap();
                let _ = client
                    .send_message(peer.to_ref().await.unwrap(), "Pong! The Dispatcher works!")
                    .await;
            }
        }
    });

    let client_clone2 = client.clone();

    // Register ChatAction handler
    dispatcher.on_chat_action(move |action| {
        let client = client_clone2.clone();
        async move {
            if let Some(user_id) = action.user_joined() {
                println!("User {:?} joined the chat!", user_id);
                let peer = action.message.peer().unwrap();
                let _ = client
                    .send_message(
                        peer.to_ref().await.unwrap(),
                        format!("Welcome, user {:?}!", user_id),
                    )
                    .await;
            } else if action.pinned_message() {
                println!("A new message was pinned!");
                let peer = action.message.peer().unwrap();
                let _ = client
                    .send_message(
                        peer.to_ref().await.unwrap(),
                        "Oh, I see you pinned a message!",
                    )
                    .await;
            }
        }
    });

    let client_edit = client.clone();
    dispatcher.on_message_edited(move |msg| {
        let client = client_edit.clone();
        async move {
            println!("A message was edited! ID: {}", msg.id());
            let peer = msg.peer().unwrap();
            let _ = client
                .send_message(peer.to_ref().await.unwrap(), "I saw you edit that message!")
                .await;
        }
    });

    dispatcher.on_callback_query(move |query| async move {
        println!("Received callback query: {:?}", query.data());
    });

    let dispatcher_task = tokio::spawn(async move {
        println!("Dispatcher is starting...");
        if let Err(e) = dispatcher.start(updates).await {
            println!("Dispatcher error: {}", e);
        }
    });

    tokio::select! {
        _ = tokio::signal::ctrl_c() => println!("Got SIGINT; quitting early"),
    }

    drop(client);
    let _ = dispatcher_task.await;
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
