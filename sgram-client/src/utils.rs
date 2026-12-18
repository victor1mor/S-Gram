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

use jiff::Timestamp;
use sgram_tl_types as tl;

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

pub(crate) fn date(date: i32) -> Timestamp {
    Timestamp::from_second(date as i64).expect("date out of range")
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
    use super::date;

    // O comando `messages` do CLI imprime a data neste formato (era o Display do chrono::DateTime<Utc>).
    #[test]
    fn data_mantem_o_formato_impresso_pelo_cli() {
        assert_eq!(
            date(1_700_000_000)
                .strftime("%Y-%m-%d %H:%M:%S UTC")
                .to_string(),
            "2023-11-14 22:13:20 UTC"
        );
    }
}
