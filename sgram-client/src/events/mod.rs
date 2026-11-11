//! Event Dispatcher and specialized Event Types.
//!
//! This module provides a high-level router ([`Dispatcher`]) for Telegram updates,
//! similar to the popular Python library Telethon. It abstracts away the complexity
//! of raw update loops and raw TL messages.
//!
//! # Overview
//!
//! - [`Dispatcher`]: The main event router. Register handlers and call `.start()`.
//! - [`StopHandle`]: A cloneable handle to gracefully stop a running dispatcher.
//! - [`ChatAction`]: A high-level abstraction for service messages (user joined, title changed, etc).

pub mod album;
pub mod chat_action;
pub mod dispatcher;

pub use album::Album;
pub use chat_action::ChatAction;
pub use dispatcher::{Dispatcher, StopHandle};
