// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! High-level methods for the `stickers.*` API namespace.
//!
//! ponytail: thin typed wrapper — items are passed as raw
//! [`InputStickerSetItem`](tl::enums::InputStickerSetItem). Building those from
//! uploaded documents is left to the caller because it depends on how the
//! sticker files were produced. Upgrade path: add a `StickerBuilder` if callers
//! need it.

use sgram_mtsender::InvocationError;
use sgram_session::types::PeerRef;
use sgram_tl_types as tl;

use super::Client;

impl Client {
    /// Create a new sticker set owned by `user`.
    ///
    /// `stickers` are raw [`InputStickerSetItem`](tl::enums::InputStickerSetItem)s,
    /// each pairing an uploaded document with its emoji. Returns the raw
    /// [`messages.StickerSet`](tl::enums::messages::StickerSet).
    pub async fn create_sticker_set<U: Into<PeerRef>>(
        &self,
        user: U,
        title: &str,
        short_name: &str,
        stickers: Vec<tl::enums::InputStickerSetItem>,
    ) -> Result<tl::enums::messages::StickerSet, InvocationError> {
        self.invoke(&tl::functions::stickers::CreateStickerSet {
            masks: false,
            emojis: false,
            text_color: false,
            user_id: user.into().into(),
            title: title.to_string(),
            short_name: short_name.to_string(),
            thumb: None,
            stickers,
            software: None,
        })
        .await
    }
}
