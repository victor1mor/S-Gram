//! Example demonstrating Multi-Agent Coordination.
//!
//! The `TG_ID` and `TG_HASH` environment variables must be set.
//!
//! Then, run it as:
//!
//! ```sh
//! cargo run --example multi_agent -- BOT_TOKEN
//! ```
//!
//! Send the message "delegate" to the bot. It will simulate sending a command
//! to a worker bot (in this case, itself, to demonstrate the pub/sub loop).

use std::env;
use std::sync::Arc;

use sgram_client::Client;
use sgram_client::client::{AgentCoordinator, UpdatesConfiguration};
use sgram_client::update::Update;
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;
use simple_logger::SimpleLogger;
use tokio::runtime;
use tokio::task::JoinSet;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

const SESSION_FILE: &str = "multi_agent.session";

async fn handle_update(client: Client, coordinator: AgentCoordinator, update: Update) {
    // 1. Check if it's a structural command from another bot
    if let Some((cmd, payload)) = AgentCoordinator::parse_command(&update) {
        if cmd == "process_image" {
            println!(
                "[Worker Agent] Received command 'process_image' with payload: {}",
                payload
            );

            // Simulating work...

            println!("[Worker Agent] Finished processing.");
        }
        return; // Handled as an agent command
    }

    // 2. Handle normal user messages
    if let Update::NewMessage(message) = update
        && !message.outgoing()
    {
        let peer = message.peer().unwrap();

        if message.text().to_lowercase() == "delegate" {
            println!("[Manager Agent] Delegating task to worker...");

            let _ = client
                .send_message(
                    peer.to_ref().await.unwrap(),
                    "Delegating task to worker agent (check terminal logs)...",
                )
                .await;

            // For demonstration, the bot sends the command to ITSELF.
            // In a real swarm, `peer` would be the ID of the worker bot.
            let worker_peer = peer.clone(); // Self or another bot

            if let Err(e) = coordinator
                .send_command(
                    worker_peer.to_ref().await.unwrap(),
                    "process_image",
                    r#"{"url": "https://example.com/img.png"}"#,
                )
                .await
            {
                println!("Failed to delegate task: {}", e);
            }
        } else {
            let _ = client
                .send_message(
                    peer.to_ref().await.unwrap(),
                    "Send 'delegate' to test the Multi-Agent Coordinator.",
                )
                .await;
        }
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
    let coordinator = AgentCoordinator::new(client.clone());
    let pool_task = tokio::spawn(runner.run());

    if !client.is_authorized().await? {
        println!("Connecting to Telegram...");
        client.bot_sign_in(&token, env!("TG_HASH")).await?;
        println!("Connected! Send 'delegate' to the bot.");
    }

    let mut join_set = JoinSet::new();

    let updates_task = {
        let client = client.clone();
        let mut updates = client
            .stream_updates(updates, UpdatesConfiguration::default())
            .await?;
        tokio::spawn(async move {
            while let Ok(update) = updates.next().await {
                join_set.spawn(handle_update(client.clone(), coordinator.clone(), update));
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
