use std::sync::Arc;
use sgram_client::Client;
use sgram_session::storages::MemorySession;
use sgram_mtsender::SenderPool;

fn main() {
    let pool = SenderPool::new(Arc::new(MemorySession::default()), 1);
    let _client = Client::new(pool.handle);
    println!("external Git consumer compiled and constructed without network");
}
