// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! High-level methods for the `phone.*` (voice/video call) API namespace.
//!
//! ponytail: only call *signalling* that needs no media stack is exposed.
//! `phone.requestCall` / `phone.acceptCall` require a Diffie-Hellman key
//! exchange (`g_a_hash`, `g_b`) plus a real VoIP media transport (libtgvoip /
//! WebRTC) to carry audio, which this library does not ship. Placing/answering
//! actual calls is therefore out of scope; only [`Client::discard_call`] (which
//! is pure signalling) is provided. Upgrade path: integrate a VoIP media crate
//! and add the DH exchange before exposing request/accept.

use sgram_mtsender::InvocationError;
use sgram_tl_types as tl;

use super::Client;

impl Client {
    /// Discard (hang up / decline) an ongoing or incoming phone call.
    ///
    /// `call_id` and `access_hash` identify the call (from a received
    /// `phoneCall`/`phoneCallRequested`). `reason` is a raw
    /// [`PhoneCallDiscardReason`](tl::enums::PhoneCallDiscardReason) such as
    /// `PhoneCallDiscardReasonHangup`. Returns the raw [`Updates`](tl::enums::Updates).
    pub async fn discard_call(
        &self,
        call_id: i64,
        access_hash: i64,
        duration: i32,
        reason: tl::enums::PhoneCallDiscardReason,
    ) -> Result<tl::enums::Updates, InvocationError> {
        self.invoke(&tl::functions::phone::DiscardCall {
            video: false,
            peer: tl::types::InputPhoneCall {
                id: call_id,
                access_hash,
            }
            .into(),
            duration,
            reason,
            connection_id: 0,
        })
        .await
    }
}
