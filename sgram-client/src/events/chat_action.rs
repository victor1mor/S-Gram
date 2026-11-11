use crate::message::Message;
use sgram_session::types::PeerId;
use sgram_tl_types as tl;

/// Represents a chat action event (e.g. user joined, user left, message pinned, title changed).
///
/// This provides a high-level abstraction over Telegram's raw `MessageService` actions,
/// covering the most commonly used service message types.
///
/// # Supported Actions
///
/// - **User joined** (`user_joined`): A user was added or joined via link/request.
/// - **User left** (`user_left`): A user was removed or left the chat.
/// - **Message pinned** (`pinned_message`): A message was pinned.
/// - **Title changed** (`title_changed`): The chat title was changed.
/// - **Photo changed** (`photo_changed`): The chat photo was changed or removed.
/// - **Group call** (`group_call_started`): A group call was started.
/// - **Topic created** (`topic_created`): A forum topic was created.
/// - **Topic edited** (`topic_edited`): A forum topic was edited.
/// - **Chat created** (`chat_created`): A new group or channel was created.
#[derive(Clone)]
pub struct ChatAction {
    pub message: Message,
}

impl ChatAction {
    /// Attempts to parse a `Message` into a `ChatAction`.
    /// Returns `Some` if the message is a service message containing an action, `None` otherwise.
    pub fn from_message(message: Message) -> Option<Self> {
        match &message.raw {
            tl::enums::Message::Service(svc) => {
                // If it's a service message, it might be an action we care about
                match &svc.action {
                    tl::enums::MessageAction::Empty => None,
                    _ => Some(Self { message }),
                }
            }
            _ => None,
        }
    }

    /// Returns the ID of the user that joined or was added, if applicable.
    ///
    /// Covers:
    /// - `ChatAddUser` (user was added by another user)
    /// - `ChatJoinedByLink` (user joined via invite link)
    /// - `ChatJoinedByRequest` (user joined via approval request)
    ///
    /// Note: If multiple users were added via `ChatAddUser`, this returns the first one.
    pub fn user_joined(&self) -> Option<PeerId> {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => match &svc.action {
                tl::enums::MessageAction::ChatAddUser(action) => {
                    action.users.first().copied().map(PeerId::user)
                }
                tl::enums::MessageAction::ChatJoinedByLink(_)
                | tl::enums::MessageAction::ChatJoinedByRequest => self.message.sender_id(),
                _ => None,
            },
            _ => None,
        }
    }

    /// Returns all user IDs that were added in a single action, if applicable.
    ///
    /// This is useful when multiple users are added at once (e.g. via contact import).
    /// For a single user, prefer [`Self::user_joined`].
    pub fn users_joined(&self) -> Option<Vec<PeerId>> {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => match &svc.action {
                tl::enums::MessageAction::ChatAddUser(action) => {
                    Some(action.users.iter().copied().map(PeerId::user).collect())
                }
                tl::enums::MessageAction::ChatJoinedByLink(_)
                | tl::enums::MessageAction::ChatJoinedByRequest => {
                    self.message.sender_id().map(|id| vec![id])
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Returns the ID of the user that left or was kicked, if applicable.
    pub fn user_left(&self) -> Option<PeerId> {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => match &svc.action {
                tl::enums::MessageAction::ChatDeleteUser(action) => {
                    Some(PeerId::user(action.user_id))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Returns `true` if a message was pinned in this action.
    pub fn pinned_message(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::PinMessage)
            }
            _ => false,
        }
    }

    /// Returns the new chat title if the title was changed, or `None` otherwise.
    pub fn title_changed(&self) -> Option<&str> {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => match &svc.action {
                tl::enums::MessageAction::ChatEditTitle(action) => Some(action.title.as_str()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Returns `true` if the chat photo was changed.
    pub fn photo_changed(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::ChatEditPhoto(_))
            }
            _ => false,
        }
    }

    /// Returns `true` if the chat photo was deleted (removed).
    pub fn photo_deleted(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::ChatDeletePhoto)
            }
            _ => false,
        }
    }

    /// Returns `true` if a group call was started.
    pub fn group_call_started(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::GroupCall(_))
            }
            _ => false,
        }
    }

    /// Returns `true` if a group call was scheduled.
    pub fn group_call_scheduled(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::GroupCallScheduled(_))
            }
            _ => false,
        }
    }

    /// Returns the forum topic title if a new topic was created, or `None` otherwise.
    pub fn topic_created(&self) -> Option<&str> {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => match &svc.action {
                tl::enums::MessageAction::TopicCreate(action) => Some(action.title.as_str()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Returns `true` if a forum topic was edited.
    pub fn topic_edited(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::TopicEdit(_))
            }
            _ => false,
        }
    }

    /// Returns the new chat title if a group or channel was just created, or `None` otherwise.
    pub fn chat_created(&self) -> Option<&str> {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => match &svc.action {
                tl::enums::MessageAction::ChatCreate(action) => Some(action.title.as_str()),
                tl::enums::MessageAction::ChannelCreate(action) => Some(action.title.as_str()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Returns `true` if the auto-delete timer was changed.
    pub fn auto_delete_changed(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::SetMessagesTtl(_))
            }
            _ => false,
        }
    }

    /// Returns `true` if the chat theme was changed.
    pub fn theme_changed(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::SetChatTheme(_))
            }
            _ => false,
        }
    }

    /// Returns `true` if the chat wallpaper was set.
    pub fn wallpaper_changed(&self) -> bool {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => {
                matches!(&svc.action, tl::enums::MessageAction::SetChatWallPaper(_))
            }
            _ => false,
        }
    }

    /// Provides direct access to the raw `MessageAction` enum variant for
    /// advanced use cases not covered by the convenience methods above.
    pub fn raw_action(&self) -> Option<&tl::enums::MessageAction> {
        match &self.message.raw {
            tl::enums::Message::Service(svc) => Some(&svc.action),
            _ => None,
        }
    }
}
