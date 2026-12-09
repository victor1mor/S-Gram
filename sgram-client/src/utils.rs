// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::sync::atomic::{AtomicI64, Ordering};
use std::thread;
use std::time::SystemTime;

use sgram_tl_types as tl;
use time::OffsetDateTime;

// This atomic isn't for anything critical, just to generate unique IDs without locks.
// The worst that can happen if the load and store orderings are wrong is that the IDs
// are not actually unique which could confuse some of the API results.
static LAST_ID: AtomicI64 = AtomicI64::new(0);

/// Generate a "random" ID suitable for sending messages or media.
pub(crate) fn generate_random_id() -> i64 {
    while LAST_ID.load(Ordering::SeqCst) == 0 {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system time is before epoch")
            .as_nanos() as i64;

        if LAST_ID
            .compare_exchange(0, now, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            thread::yield_now();
        }
    }

    LAST_ID.fetch_add(1, Ordering::SeqCst)
}

pub(crate) fn generate_random_ids(n: usize) -> Vec<i64> {
    (0..n).map(|_| generate_random_id()).collect()
}

pub(crate) fn date(date: i32) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(i64::from(date)).expect("i32 timestamp always fits")
}

pub(crate) fn timestamp(date: &OffsetDateTime) -> i32 {
    date.unix_timestamp()
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub(crate) fn extract_password_parameters(
    current_algo: &tl::enums::PasswordKdfAlgo,
) -> Option<&tl::types::PasswordKdfAlgoSha256Sha256Pbkdf2Hmacsha512iter100000Sha256ModPow> {
    match current_algo {
        tl::enums::PasswordKdfAlgo::Unknown => None,
        tl::enums::PasswordKdfAlgo::Sha256Sha256Pbkdf2Hmacsha512iter100000Sha256ModPow(alg) => {
            Some(alg)
        }
    }
}

pub(crate) fn peer_from_message(message: &tl::enums::Message) -> Option<tl::enums::Peer> {
    match &message {
        tl::enums::Message::Empty(message) => message.peer_id.clone(),
        tl::enums::Message::Message(message) => Some(message.peer_id.clone()),
        tl::enums::Message::Service(message) => Some(message.peer_id.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_dates_convert_in_utc_without_wrapping() {
        for expected in [i32::MIN, -1, 0, 1, i32::MAX] {
            assert_eq!(date(expected).offset(), time::UtcOffset::UTC);
            assert_eq!(timestamp(&date(expected)), expected);
        }
        for (beyond, limit) in [(i32::MIN, -1), (i32::MAX, 1)] {
            let instant = OffsetDateTime::from_unix_timestamp(i64::from(beyond) + limit).unwrap();
            assert_eq!(timestamp(&instant), beyond);
        }
    }
}
