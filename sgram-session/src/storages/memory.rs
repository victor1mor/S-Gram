// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::sync::Mutex;

use futures_core::future::BoxFuture;

use crate::types::{ChannelState, DcOption, PeerId, PeerInfo, UpdateState, UpdatesState};
use crate::{Session, SessionData};

/// In-memory session interface.
///
/// Does not actually offer direct ways to persist the state anywhere,
/// so it should only be used in very few select cases.
///
/// Logging in has a very high cost in terms of flood wait errors,
/// so the state really should be persisted by other means.
#[derive(Default)]
pub struct MemorySession(Mutex<SessionData>);

impl From<SessionData> for MemorySession {
    /// Constructs a memory session from the entirety of the session data,
    /// unlike the blanket `From` implementation which cannot import all values
    fn from(session_data: SessionData) -> Self {
        Self(Mutex::new(session_data))
    }
}

impl MemorySession {
    /// A copy of the whole session state, to persist it by other means (for example, encrypted
    /// at rest by the consumer). It contains the authorization keys: never log it.
    ///
    /// ```
    /// use sgram_session::{SessionData, storages::MemorySession};
    ///
    /// let session = MemorySession::from(SessionData::default());
    /// assert_eq!(session.snapshot().dc_options.len(), 5);
    /// ```
    pub fn snapshot(&self) -> SessionData {
        self.0.lock().unwrap().clone()
    }
}

impl Session for MemorySession {
    fn home_dc_id(&self) -> i32 {
        self.0.lock().unwrap().home_dc
    }

    fn set_home_dc_id(&self, dc_id: i32) -> BoxFuture<'_, std::io::Result<()>> {
        Box::pin(async move {
            self.0.lock().unwrap().home_dc = dc_id;
            Ok(())
        })
    }

    fn dc_option(&self, dc_id: i32) -> Option<DcOption> {
        self.0.lock().unwrap().dc_options.get(&dc_id).cloned()
    }

    fn set_dc_option(&self, dc_option: &DcOption) -> BoxFuture<'_, std::io::Result<()>> {
        let dc_option = dc_option.clone();
        Box::pin(async move {
            self.0
                .lock()
                .unwrap()
                .dc_options
                .insert(dc_option.id, dc_option.clone());
            Ok(())
        })
    }

    fn peer(&self, peer: PeerId) -> BoxFuture<'_, std::io::Result<Option<PeerInfo>>> {
        Box::pin(async move { Ok(self.0.lock().unwrap().peer_infos.get(&peer).cloned()) })
    }

    fn cache_peer(&self, peer: &PeerInfo) -> BoxFuture<'_, std::io::Result<()>> {
        let peer = peer.clone();
        Box::pin(async move {
            self.0
                .lock()
                .unwrap()
                .peer_infos
                .insert(peer.id(), peer.clone());
            Ok(())
        })
    }

    fn updates_state(&self) -> BoxFuture<'_, std::io::Result<UpdatesState>> {
        Box::pin(async move { Ok(self.0.lock().unwrap().updates_state.clone()) })
    }

    fn set_update_state(&self, update: UpdateState) -> BoxFuture<'_, std::io::Result<()>> {
        Box::pin(async move {
            let mut data = self.0.lock().unwrap();

            match update {
                UpdateState::All(updates_state) => {
                    data.updates_state = updates_state;
                }
                UpdateState::Primary { pts, date, seq } => {
                    data.updates_state.pts = pts;
                    data.updates_state.date = date;
                    data.updates_state.seq = seq;
                }
                UpdateState::Secondary { qts } => {
                    data.updates_state.qts = qts;
                }
                UpdateState::Channel { id, pts } => {
                    data.updates_state.channels.retain(|c| c.id != id);
                    data.updates_state.channels.push(ChannelState { id, pts });
                }
            }
            Ok(())
        })
    }
}
