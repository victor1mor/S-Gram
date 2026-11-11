//! Opt-in live test: sends one document to Saved Messages, verifies it, deletes only that message.
use sgram_client::{Client, message::InputMessage};
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;
use std::{env, io, sync::Arc};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::var("SGRAM_ALLOW_SAVED_MESSAGES_TEST").as_deref() != Ok("yes") {
        return Err(io::Error::other("requires SGRAM_ALLOW_SAVED_MESSAGES_TEST=yes").into());
    }
    let session = Arc::new(SqliteSession::open(env::var("SGRAM_TEST_SESSION")?).await?);
    let api_id: i32 = env::var("TG_ID")?.parse()?;
    if api_id <= 0 {
        return Err(io::Error::other("TG_ID must be positive").into());
    }
    let pool = SenderPool::new(session, api_id);
    let control = pool.handle.thin.clone();
    let task = tokio::spawn(pool.runner.run());
    let client = Client::new(pool.handle);
    let result = async {
        if !client.is_authorized().await? {
            return Err(io::Error::other("session is not authorized").into());
        }
        let peer = client
            .get_me()
            .await?
            .to_ref()
            .await
            .ok_or_else(|| io::Error::other("self peer unavailable"))?;
        // More than two chunks, including a non-aligned last chunk.
        let fixture: Vec<u8> = (0..1_048_593usize)
            .map(|i| (i.wrapping_mul(31) % 251) as u8)
            .collect();
        let uploaded = client
            .upload_stream(
                &mut fixture.as_slice(),
                fixture.len(),
                "sgram-readiness-test.bin".into(),
            )
            .await?;
        let sent = client
            .send_message(peer, InputMessage::new().document(uploaded))
            .await?;
        eprintln!(
            "test message created: {} (cleanup targets only this ID)",
            sent.id()
        );
        let verification: Result<(), Box<dyn std::error::Error>> = async {
            let media = sent
                .media()
                .ok_or_else(|| io::Error::other("test document missing"))?;
            let mut downloaded = Vec::new();
            client.download_media_to(&media, &mut downloaded).await?;
            if downloaded != fixture {
                return Err(io::Error::other("roundtrip content mismatch").into());
            }
            println!(
                "roundtrip verified: {} bytes, byte-for-byte equal",
                fixture.len()
            );
            Ok(())
        }
        .await;
        client.delete_messages(peer, &[sent.id()]).await?;
        println!("test message deleted");
        verification
    }
    .await;
    control.quit();
    task.await?;
    result
}
