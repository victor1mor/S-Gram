// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use sgram_session::types::PeerId;
use sgram_session::updates::State;
use sgram_tl_types as tl;

/// Update received when messages are marked as read, either by us (inbox) or by
/// the other party (outbox).
///
/// Equivalent to Telethon's `events.MessageRead`.
#[derive(Debug, Clone)]
pub struct MessageRead {
    pub raw: tl::enums::Update,
    pub state: State,
}

impl MessageRead {
    /// The peer where messages were read.
    pub fn peer_id(&self) -> PeerId {
        match &self.raw {
            tl::enums::Update::ReadHistoryInbox(u) => u.peer.clone().into(),
            tl::enums::Update::ReadHistoryOutbox(u) => u.peer.clone().into(),
            tl::enums::Update::ReadChannelInbox(u) => PeerId::channel(u.channel_id),
            tl::enums::Update::ReadChannelOutbox(u) => PeerId::channel(u.channel_id),
            _ => unreachable!(),
        }
    }

    /// The maximum message ID that was marked as read (inclusive).
    pub fn max_id(&self) -> i32 {
        match &self.raw {
            tl::enums::Update::ReadHistoryInbox(u) => u.max_id,
            tl::enums::Update::ReadHistoryOutbox(u) => u.max_id,
            tl::enums::Update::ReadChannelInbox(u) => u.max_id,
            tl::enums::Update::ReadChannelOutbox(u) => u.max_id,
            _ => unreachable!(),
        }
    }

    /// Whether this read event refers to *our* outgoing messages being read by
    /// the other party (`true`), or incoming messages we read ourselves (`false`).
    pub fn is_outbox(&self) -> bool {
        matches!(
            &self.raw,
            tl::enums::Update::ReadHistoryOutbox(_) | tl::enums::Update::ReadChannelOutbox(_)
        )
    }

    /// The number of still-unread messages, when reported by Telegram.
    pub fn still_unread_count(&self) -> Option<i32> {
        match &self.raw {
            tl::enums::Update::ReadHistoryInbox(u) => Some(u.still_unread_count),
            tl::enums::Update::ReadChannelInbox(u) => Some(u.still_unread_count),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State {
            date: 0,
            seq: 0,
            message_box: None,
        }
    }

    #[test]
    fn inbox_vs_outbox_projection() {
        let peer = tl::enums::Peer::User(tl::types::PeerUser { user_id: 7 });

        let outbox = MessageRead {
            raw: tl::enums::Update::ReadHistoryOutbox(tl::types::UpdateReadHistoryOutbox {
                peer: peer.clone(),
                max_id: 42,
                pts: 0,
                pts_count: 0,
            }),
            state: state(),
        };
        assert!(outbox.is_outbox());
        assert_eq!(outbox.max_id(), 42);
        assert_eq!(outbox.peer_id(), PeerId::user(7));
        assert_eq!(outbox.still_unread_count(), None);

        let inbox = MessageRead {
            raw: tl::enums::Update::ReadHistoryInbox(tl::types::UpdateReadHistoryInbox {
                folder_id: None,
                peer,
                top_msg_id: None,
                max_id: 5,
                still_unread_count: 3,
                pts: 0,
                pts_count: 0,
            }),
            state: state(),
        };
        assert!(!inbox.is_outbox());
        assert_eq!(inbox.still_unread_count(), Some(3));
    }
}
