// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! A consumer persists the whole session with its own storage: snapshot, serialize, and back.
#![cfg(feature = "serde")]

use sgram_session::storages::MemorySession;
use sgram_session::types::{DcOption, PeerAuth, PeerId, PeerInfo};
use sgram_session::{Session, SessionData};

#[test]
fn snapshot_survives_a_serde_roundtrip() {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(roundtrip());
}

async fn roundtrip() {
    let session = MemorySession::from(SessionData::default());
    session.set_home_dc_id(4).await.unwrap();
    session
        .cache_peer(&PeerInfo::User {
            id: 1234,
            auth: Some(PeerAuth::from_hash(99)),
            bot: Some(false),
            is_self: Some(true),
        })
        .await
        .unwrap();

    let bytes = serde_json::to_vec(&session.snapshot()).unwrap();
    let restored = MemorySession::from(serde_json::from_slice::<SessionData>(&bytes).unwrap());

    assert_eq!(restored.home_dc_id(), 4);
    assert_eq!(restored.snapshot().dc_options.len(), 5);
    let peer = restored.peer(PeerId::user(1234)).await.unwrap().unwrap();
    assert_eq!(peer.auth().map(|auth| auth.hash()), Some(99));
}

#[test]
fn datacenter_snapshot_keeps_legacy_hex_auth_key() {
    let mut legacy = serde_json::json!({
        "id": 4,
        "ipv4": "127.0.0.1:443",
        "ipv6": "[::1]:443",
        "auth_key": "AB".repeat(256),
    });
    let dc: DcOption = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(dc.auth_key, Some([0xab; 256]));
    assert_eq!(
        serde_json::to_value(dc).unwrap()["auth_key"],
        "ab".repeat(256)
    );

    legacy["auth_key"] = serde_json::Value::Null;
    assert!(
        serde_json::from_value::<DcOption>(legacy.clone())
            .unwrap()
            .auth_key
            .is_none()
    );
    legacy.as_object_mut().unwrap().remove("auth_key");
    assert!(
        serde_json::from_value::<DcOption>(legacy.clone())
            .unwrap()
            .auth_key
            .is_none()
    );
    legacy["auth_key"] = serde_json::json!("ab");
    assert!(serde_json::from_value::<DcOption>(legacy).is_err());
}
