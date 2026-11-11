use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use crate::Client;
use crate::client::UpdatesConfiguration;
use crate::events::{Album, ChatAction, album::AlbumBuffer};
use crate::message::Message;
use crate::update::{
    CallbackQuery, InlineQuery, InlineSend, MessageDeletion, MessageRead, Raw, Update, UserUpdate,
};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

type NewMessageHandler = Box<dyn Fn(Message) -> BoxFuture<'static, ()> + Send + Sync>;
type ChatActionHandler = Box<dyn Fn(ChatAction) -> BoxFuture<'static, ()> + Send + Sync>;
type CallbackQueryHandler = Box<dyn Fn(CallbackQuery) -> BoxFuture<'static, ()> + Send + Sync>;
type InlineQueryHandler = Box<dyn Fn(InlineQuery) -> BoxFuture<'static, ()> + Send + Sync>;
type InlineSendHandler = Box<dyn Fn(InlineSend) -> BoxFuture<'static, ()> + Send + Sync>;
type MessageEditedHandler = Box<dyn Fn(Message) -> BoxFuture<'static, ()> + Send + Sync>;
type MessageDeletedHandler = Box<dyn Fn(MessageDeletion) -> BoxFuture<'static, ()> + Send + Sync>;
type MessageReadHandler = Box<dyn Fn(MessageRead) -> BoxFuture<'static, ()> + Send + Sync>;
type UserUpdateHandler = Box<dyn Fn(UserUpdate) -> BoxFuture<'static, ()> + Send + Sync>;
type RawHandler = Box<dyn Fn(Raw) -> BoxFuture<'static, ()> + Send + Sync>;
type AlbumHandler = Box<dyn Fn(Album) -> BoxFuture<'static, ()> + Send + Sync>;

/// A handle to gracefully stop the [`Dispatcher`] event loop.
///
/// Obtained via [`Dispatcher::stop_handle`]. Calling [`StopHandle::stop`] will cause
/// the dispatcher to exit its event loop and return `Ok(())`.
#[derive(Clone)]
pub struct StopHandle {
    tx: watch::Sender<bool>,
}

impl StopHandle {
    /// Signals the dispatcher to stop processing events and exit gracefully.
    pub fn stop(&self) {
        let _ = self.tx.send(true);
    }
}

/// An Event Dispatcher for S-Gram.
///
/// This provides a high-level, declarative routing mechanism for Telegram updates,
/// akin to Python's Telethon `@client.on` decorator. Each handler is spawned as
/// a separate Tokio task, enabling fully concurrent event processing.
///
/// # Example
///
/// ```no_run
/// use sgram_client::Client;
/// use sgram_client::events::Dispatcher;
///
/// # async fn example(client: Client) {
/// let mut dispatcher = Dispatcher::new(client.clone());
///
/// dispatcher.on_new_message(move |msg| {
///     async move {
///         println!("New message: {}", msg.text());
///     }
/// });
///
/// // The dispatcher can be stopped gracefully from another task:
/// let handle = dispatcher.stop_handle();
/// tokio::spawn(async move {
///     tokio::time::sleep(std::time::Duration::from_secs(60)).await;
///     handle.stop(); // gracefully stops the dispatcher
/// });
/// # }
/// ```
pub struct Dispatcher {
    client: Client,
    stop_tx: watch::Sender<bool>,
    stop_rx: watch::Receiver<bool>,
    new_message_handlers: Vec<NewMessageHandler>,
    chat_action_handlers: Vec<ChatActionHandler>,
    callback_query_handlers: Vec<CallbackQueryHandler>,
    inline_query_handlers: Vec<InlineQueryHandler>,
    inline_send_handlers: Vec<InlineSendHandler>,
    message_edited_handlers: Vec<MessageEditedHandler>,
    message_deleted_handlers: Vec<MessageDeletedHandler>,
    message_read_handlers: Vec<MessageReadHandler>,
    user_update_handlers: Vec<UserUpdateHandler>,
    raw_handlers: Vec<RawHandler>,
    album_handlers: Vec<AlbumHandler>,
}

impl Dispatcher {
    /// Creates a new Dispatcher for the given client.
    pub fn new(client: Client) -> Self {
        let (stop_tx, stop_rx) = watch::channel(false);
        Self {
            client,
            stop_tx,
            stop_rx,
            new_message_handlers: Vec::new(),
            chat_action_handlers: Vec::new(),
            callback_query_handlers: Vec::new(),
            inline_query_handlers: Vec::new(),
            inline_send_handlers: Vec::new(),
            message_edited_handlers: Vec::new(),
            message_deleted_handlers: Vec::new(),
            message_read_handlers: Vec::new(),
            user_update_handlers: Vec::new(),
            raw_handlers: Vec::new(),
            album_handlers: Vec::new(),
        }
    }

    /// Returns a [`StopHandle`] that can be used to gracefully stop the dispatcher
    /// from any task or thread.
    ///
    /// You can clone the handle and share it across multiple tasks.
    pub fn stop_handle(&self) -> StopHandle {
        StopHandle {
            tx: self.stop_tx.clone(),
        }
    }

    /// Registers an asynchronous handler for `NewMessage` events.
    ///
    /// The handler receives a [`Message`] and is spawned as a new Tokio task,
    /// so multiple messages can be processed concurrently.
    pub fn on_new_message<F, Fut>(&mut self, handler: F)
    where
        F: Fn(Message) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.new_message_handlers
            .push(Box::new(move |msg| Box::pin(handler(msg))));
    }

    /// Registers an asynchronous handler for `ChatAction` events (e.g. user joined, user left, message pinned).
    ///
    /// Chat actions are automatically parsed from service messages within `NewMessage` updates.
    /// If a `NewMessage` is detected as a service action, it will be routed here instead
    /// of to `on_new_message` handlers.
    pub fn on_chat_action<F, Fut>(&mut self, handler: F)
    where
        F: Fn(ChatAction) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.chat_action_handlers
            .push(Box::new(move |action| Box::pin(handler(action))));
    }

    /// Registers an asynchronous handler for `CallbackQuery` events.
    ///
    /// These occur when a user presses an inline keyboard button on a bot's message.
    /// You should always answer callback queries to prevent the button spinner from timing out.
    pub fn on_callback_query<F, Fut>(&mut self, handler: F)
    where
        F: Fn(CallbackQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.callback_query_handlers
            .push(Box::new(move |query| Box::pin(handler(query))));
    }

    /// Registers an asynchronous handler for `InlineQuery` events.
    ///
    /// These occur when a user types `@yourbot query` in any chat.
    pub fn on_inline_query<F, Fut>(&mut self, handler: F)
    where
        F: Fn(InlineQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.inline_query_handlers
            .push(Box::new(move |query| Box::pin(handler(query))));
    }

    /// Registers an asynchronous handler for `InlineSend` events.
    ///
    /// These occur when a user selects a result from an inline query and sends it.
    /// To receive this event, "Inline Feedback" must be enabled via [@BotFather](https://t.me/BotFather).
    pub fn on_inline_send<F, Fut>(&mut self, handler: F)
    where
        F: Fn(InlineSend) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.inline_send_handlers
            .push(Box::new(move |send| Box::pin(handler(send))));
    }

    /// Registers an asynchronous handler for `MessageEdited` events.
    ///
    /// The handler receives the edited [`Message`] with its updated content.
    pub fn on_message_edited<F, Fut>(&mut self, handler: F)
    where
        F: Fn(Message) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.message_edited_handlers
            .push(Box::new(move |msg| Box::pin(handler(msg))));
    }

    /// Registers an asynchronous handler for `MessageDeleted` events.
    ///
    /// The handler receives a [`MessageDeletion`] containing the IDs of the deleted messages.
    pub fn on_message_deleted<F, Fut>(&mut self, handler: F)
    where
        F: Fn(MessageDeletion) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.message_deleted_handlers
            .push(Box::new(move |deletion| Box::pin(handler(deletion))));
    }

    /// Registers an asynchronous handler for `MessageRead` events.
    ///
    /// Fires when messages are marked as read, either by us (inbox) or by the
    /// other party reading our messages (outbox); check [`MessageRead::is_outbox`].
    pub fn on_message_read<F, Fut>(&mut self, handler: F)
    where
        F: Fn(MessageRead) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.message_read_handlers
            .push(Box::new(move |read| Box::pin(handler(read))));
    }

    /// Registers an asynchronous handler for `UserUpdate` events.
    ///
    /// Fires on per-user activity: typing, online/offline status changes, or a
    /// user changing their name.
    pub fn on_user_update<F, Fut>(&mut self, handler: F)
    where
        F: Fn(UserUpdate) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.user_update_handlers
            .push(Box::new(move |upd| Box::pin(handler(upd))));
    }

    /// Registers an asynchronous handler for `Raw` updates.
    ///
    /// These are update variants that do not yet have a dedicated high-level
    /// wrapper. Use this as an escape hatch to handle any update Telegram sends
    /// that the other `on_*` methods do not cover.
    pub fn on_raw<F, Fut>(&mut self, handler: F)
    where
        F: Fn(Raw) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.raw_handlers
            .push(Box::new(move |raw| Box::pin(handler(raw))));
    }

    /// Registers an asynchronous handler for `Album` events.
    ///
    /// When several media messages are sent together (a Telegram "album"), they
    /// arrive as separate updates sharing a `grouped_id`. The dispatcher buffers
    /// them and, after a brief quiet window, delivers them as one [`Album`].
    ///
    /// Each part still fires [`Self::on_new_message`] individually as well, so
    /// register only the handler you want.
    pub fn on_album<F, Fut>(&mut self, handler: F)
    where
        F: Fn(Album) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.album_handlers
            .push(Box::new(move |album| Box::pin(handler(album))));
    }

    /// Starts the event loop.
    ///
    /// This method will consume the `updates_rx` receiver and run until the stream ends
    /// or [`StopHandle::stop`] is called on a handle obtained via [`Self::stop_handle`].
    ///
    /// All registered handlers are dispatched concurrently via `tokio::spawn`.
    pub async fn start(
        self,
        updates_rx: tokio::sync::mpsc::UnboundedReceiver<sgram_session::updates::UpdatesLike>,
    ) -> Result<(), sgram_mtsender::InvocationError> {
        let mut updates = self
            .client
            .stream_updates(updates_rx, UpdatesConfiguration::default())
            .await?;

        let new_msg_handlers = Arc::new(self.new_message_handlers);
        let chat_action_handlers = Arc::new(self.chat_action_handlers);
        let callback_query_handlers = Arc::new(self.callback_query_handlers);
        let inline_query_handlers = Arc::new(self.inline_query_handlers);
        let inline_send_handlers = Arc::new(self.inline_send_handlers);
        let message_edited_handlers = Arc::new(self.message_edited_handlers);
        let message_deleted_handlers = Arc::new(self.message_deleted_handlers);
        let message_read_handlers = Arc::new(self.message_read_handlers);
        let user_update_handlers = Arc::new(self.user_update_handlers);
        let raw_handlers = Arc::new(self.raw_handlers);
        let album_handlers = Arc::new(self.album_handlers);
        let mut stop_rx = self.stop_rx;

        // Album grouping state. When no `on_album` handler is registered the
        // timer is effectively disabled (fires hourly, does nothing) so the
        // common case keeps idling instead of waking 4x/second.
        let mut album_buffer = AlbumBuffer::new();
        let album_period = if album_handlers.is_empty() {
            Duration::from_secs(3600)
        } else {
            Duration::from_millis(250)
        };
        let mut album_ticker = tokio::time::interval(album_period);

        loop {
            tokio::select! {
                _ = stop_rx.changed() => {
                    if *stop_rx.borrow() {
                        break;
                    }
                }
                _ = album_ticker.tick() => {
                    for album in album_buffer.take_ready(Instant::now()) {
                        for handler in album_handlers.iter() {
                            tokio::spawn(handler(album.clone()));
                        }
                    }
                }
                result = updates.next() => {
                    match result {
                        Ok(update) => {
                            match update {
                                Update::NewMessage(msg) => {
                                    let core_msg = msg.msg.clone();
                                    // Album buffering: collect grouped media parts to release together.
                                    if !album_handlers.is_empty()
                                        && let Some(gid) = core_msg.grouped_id() {
                                            album_buffer.push(gid, core_msg.clone(), Instant::now());
                                        }
                                    // Try to parse as ChatAction first
                                    if let Some(action) = ChatAction::from_message(core_msg.clone()) {
                                        for handler in chat_action_handlers.iter() {
                                            let fut = handler(action.clone());
                                            tokio::spawn(fut);
                                        }
                                    } else {
                                        for handler in new_msg_handlers.iter() {
                                            let fut = handler(core_msg.clone());
                                            tokio::spawn(fut);
                                        }
                                    }
                                }
                                Update::CallbackQuery(query) => {
                                    for handler in callback_query_handlers.iter() {
                                        let fut = handler(query.clone());
                                        tokio::spawn(fut);
                                    }
                                }
                                Update::InlineQuery(query) => {
                                    for handler in inline_query_handlers.iter() {
                                        let fut = handler(query.clone());
                                        tokio::spawn(fut);
                                    }
                                }
                                Update::InlineSend(send) => {
                                    for handler in inline_send_handlers.iter() {
                                        let fut = handler(send.clone());
                                        tokio::spawn(fut);
                                    }
                                }
                                Update::MessageEdited(msg) => {
                                    let core_msg = msg.msg.clone();
                                    for handler in message_edited_handlers.iter() {
                                        let fut = handler(core_msg.clone());
                                        tokio::spawn(fut);
                                    }
                                }
                                Update::MessageDeleted(deletion) => {
                                    for handler in message_deleted_handlers.iter() {
                                        let fut = handler(deletion.clone());
                                        tokio::spawn(fut);
                                    }
                                }
                                Update::MessageRead(read) => {
                                    for handler in message_read_handlers.iter() {
                                        let fut = handler(read.clone());
                                        tokio::spawn(fut);
                                    }
                                }
                                Update::UserUpdate(upd) => {
                                    for handler in user_update_handlers.iter() {
                                        let fut = handler(upd.clone());
                                        tokio::spawn(fut);
                                    }
                                }
                                Update::Raw(raw) => {
                                    for handler in raw_handlers.iter() {
                                        let fut = handler(raw.clone());
                                        tokio::spawn(fut);
                                    }
                                }
                            }
                        }
                        Err(e) => return Err(e),
                    }
                }
            }
        }

        Ok(())
    }
}
