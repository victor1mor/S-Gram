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

/// Update about a user's activity: typing, online/offline status, or a name change.
///
/// Equivalent to Telethon's `events.UserUpdate`. Groups the several raw update
/// variants Telegram sends for per-user activity into one high-level event.
#[derive(Debug, Clone)]
pub struct UserUpdate {
    pub raw: tl::enums::Update,
    pub state: State,
}

impl UserUpdate {
    /// The user this update is about.
    pub fn user_id(&self) -> PeerId {
        match &self.raw {
            tl::enums::Update::UserTyping(u) => PeerId::user(u.user_id),
            tl::enums::Update::UserStatus(u) => PeerId::user(u.user_id),
            tl::enums::Update::UserName(u) => PeerId::user(u.user_id),
            tl::enums::Update::ChatUserTyping(u) => u.from_id.clone().into(),
            tl::enums::Update::ChannelUserTyping(u) => u.from_id.clone().into(),
            _ => unreachable!(),
        }
    }

    /// The typing/activity action, if this update is a typing event.
    ///
    /// Covers direct chats, group chats and channels. Returns the raw
    /// [`SendMessageAction`](tl::enums::SendMessageAction) so all activity kinds
    /// (typing, uploading photo/video, recording audio, choosing sticker, …) are
    /// available without a dedicated method per kind.
    pub fn typing_action(&self) -> Option<&tl::enums::SendMessageAction> {
        match &self.raw {
            tl::enums::Update::UserTyping(u) => Some(&u.action),
            tl::enums::Update::ChatUserTyping(u) => Some(&u.action),
            tl::enums::Update::ChannelUserTyping(u) => Some(&u.action),
            _ => None,
        }
    }

    /// Whether the user just started typing text (the most common activity).
    pub fn typing(&self) -> bool {
        matches!(
            self.typing_action(),
            Some(tl::enums::SendMessageAction::SendMessageTypingAction)
        )
    }

    /// The user's new online status, if this update is a status change.
    pub fn status(&self) -> Option<&tl::enums::UserStatus> {
        match &self.raw {
            tl::enums::Update::UserStatus(u) => Some(&u.status),
            _ => None,
        }
    }

    /// Whether the user is now online (`Some(true)`), offline (`Some(false)`), or
    /// this update is not a status change / the status is fuzzy (`None`).
    pub fn online(&self) -> Option<bool> {
        match self.status()? {
            tl::enums::UserStatus::Online(_) => Some(true),
            tl::enums::UserStatus::Offline(_) => Some(false),
            _ => None,
        }
    }

    /// The user's new `(first_name, last_name)`, if this update is a name change.
    pub fn new_name(&self) -> Option<(&str, &str)> {
        match &self.raw {
            tl::enums::Update::UserName(u) => Some((u.first_name.as_str(), u.last_name.as_str())),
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
    fn status_and_typing_projection() {
        let online = UserUpdate {
            raw: tl::enums::Update::UserStatus(tl::types::UpdateUserStatus {
                user_id: 9,
                status: tl::enums::UserStatus::Online(tl::types::UserStatusOnline { expires: 999 }),
            }),
            state: state(),
        };
        assert_eq!(online.user_id(), PeerId::user(9));
        assert_eq!(online.online(), Some(true));
        assert!(!online.typing());
        assert!(online.typing_action().is_none());

        let typing = UserUpdate {
            raw: tl::enums::Update::UserTyping(tl::types::UpdateUserTyping {
                user_id: 9,
                top_msg_id: None,
                action: tl::enums::SendMessageAction::SendMessageTypingAction,
            }),
            state: state(),
        };
        assert!(typing.typing());
        assert_eq!(typing.online(), None);
    }
}
