// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Album events: several media messages sent together (same `grouped_id`)
//! delivered as one grouped event, mirroring Telethon's `events.Album`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::message::Message;

/// A group of media messages that were sent together as a single album.
///
/// The messages are in the order Telegram delivered them and always share the
/// same `grouped_id`.
#[derive(Clone)]
pub struct Album {
    /// The messages that make up the album (at least one).
    pub messages: Vec<Message>,
}

impl Album {
    /// The album's `grouped_id`, shared by all its messages.
    pub fn grouped_id(&self) -> Option<i64> {
        self.messages.first().and_then(|m| m.grouped_id())
    }

    /// The combined caption of the album (the first non-empty message text).
    pub fn caption(&self) -> &str {
        self.messages
            .iter()
            .map(|m| m.text())
            .find(|t| !t.is_empty())
            .unwrap_or("")
    }
}

/// Buffers incoming grouped messages and releases them as complete albums once
/// no new part has arrived for `max_wait`.
///
/// Telegram sends each album item as a separate update in quick succession with
/// no "album complete" signal, so grouping is done by waiting a short, quiet
/// window after the last part. This type holds only the grouping logic (no I/O)
/// so it can be unit-tested; the dispatcher drives it with a timer.
pub(crate) struct AlbumBuffer {
    groups: HashMap<i64, Pending>,
    max_wait: Duration,
}

struct Pending {
    messages: Vec<Message>,
    last_seen: Instant,
}

impl AlbumBuffer {
    pub(crate) fn new() -> Self {
        Self {
            groups: HashMap::new(),
            // ponytail: 500ms quiet window — enough for all parts of an album to
            // arrive in practice. Bump if very large albums split across it.
            max_wait: Duration::from_millis(500),
        }
    }

    /// Add a grouped message, resetting that group's quiet-window timer.
    pub(crate) fn push(&mut self, grouped_id: i64, message: Message, now: Instant) {
        let pending = self.groups.entry(grouped_id).or_insert_with(|| Pending {
            messages: Vec::new(),
            last_seen: now,
        });
        pending.messages.push(message);
        pending.last_seen = now;
    }

    /// Remove and return every album whose quiet window has elapsed by `now`.
    pub(crate) fn take_ready(&mut self, now: Instant) -> Vec<Album> {
        let ready: Vec<i64> = self
            .groups
            .iter()
            .filter(|(_, p)| now.duration_since(p.last_seen) >= self.max_wait)
            .map(|(id, _)| *id)
            .collect();

        ready
            .into_iter()
            .map(|id| Album {
                messages: self.groups.remove(&id).unwrap().messages,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A minimal fake Message can't be built without a Client, so these tests
    // exercise the timing/grouping bookkeeping via an empty buffer, which is
    // where the release-window logic lives.
    #[test]
    fn releases_only_after_quiet_window() {
        let mut buf = AlbumBuffer::new();
        assert!(buf.groups.is_empty());
        let start = Instant::now();
        // Nothing buffered yet: nothing is ever ready.
        assert!(buf.take_ready(start + Duration::from_secs(10)).is_empty());
        // A group seen "now" is not ready before the window elapses...
        buf.groups.insert(
            42,
            Pending {
                messages: Vec::new(),
                last_seen: start,
            },
        );
        assert!(
            buf.take_ready(start + Duration::from_millis(100))
                .is_empty()
        );
        assert!(!buf.groups.is_empty());
        // ...but is released once the window passes, exactly once.
        let ready = buf.take_ready(start + Duration::from_millis(600));
        assert_eq!(ready.len(), 1);
        assert!(buf.groups.is_empty());
        assert!(buf.take_ready(start + Duration::from_secs(10)).is_empty());
    }
}
