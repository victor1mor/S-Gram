// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use sgram_crypto::{DequeBuffer, ObfuscatedCipher};

use super::{Error, Tagged, Transport, UnpackedOffset};

/// Obfuscation layer for other MTProto transport protocols.
///
/// This was made by Telegram to avoid ISP blocks.
/// This is needed to connect to the Telegram servers
/// using websockets or when conecting to MTProto proxies.
///
/// This wrapper encrypts the data using AES-256-CTR with a randomly
/// generated key that is then sent at the beginning of the connection.
///
/// Obfuscated transport can only be used with "tagged" transports, which
/// provide a way to get the obfuscated tag that is used in the encryption.
///
/// See [Transport Obfuscation](https://core.telegram.org/mtproto/mtproto-transports#transport-obfuscation)
/// for more information.
pub struct Obfuscated<T: Transport + Tagged> {
    inner: T,
    head: Option<[u8; 64]>,
    decrypt_tail: usize,
    cipher: ObfuscatedCipher,
}

const FORBIDDEN_FIRST_INTS: [[u8; 4]; 7] = [
    [b'H', b'E', b'A', b'D'], // HTTP HEAD
    [b'P', b'O', b'S', b'T'], // HTTP POST
    [b'G', b'E', b'T', b' '], // HTTP GET
    [b'O', b'P', b'T', b'I'], // HTTP OPTIONS
    [0x16, 0x03, 0x01, 0x02], // TLS handshake
    [0xdd, 0xdd, 0xdd, 0xdd], // Padded Intermediate
    [0xee, 0xee, 0xee, 0xee], // Intermediate
];

impl<T: Transport + Tagged> Obfuscated<T> {
    fn generate_keys(
        inner: &mut T,
        proxy: Option<(&[u8; 16], i16)>,
    ) -> ([u8; 64], ObfuscatedCipher) {
        let mut init = [0; 64];

        while init[4..8] == [0; 4] // Full
            || init[0] == 0xef // Abridged
            || FORBIDDEN_FIRST_INTS.iter().any(|start| start == &init[..4])
        {
            getrandom::fill(&mut init).unwrap();
        }

        init[56..60].copy_from_slice(&inner.init_tag());

        if let Some((_, dc_id)) = proxy {
            init[60..62].copy_from_slice(&dc_id.to_le_bytes());
        }
        let mut cipher = ObfuscatedCipher::with_secret(&init, proxy.map(|(secret, _)| secret));

        let mut encrypted_init = init;
        cipher.encrypt(&mut encrypted_init);
        init[56..64].copy_from_slice(&encrypted_init[56..64]);

        (init, cipher)
    }

    pub fn new(inner: T) -> Self {
        Self::with_proxy(inner, None)
    }

    /// Obfuscate with an MTProxy secret and the requested datacenter number.
    pub fn for_proxy(inner: T, secret: &[u8; 16], dc_id: i16) -> Self {
        Self::with_proxy(inner, Some((secret, dc_id)))
    }

    fn with_proxy(mut inner: T, proxy: Option<(&[u8; 16], i16)>) -> Self {
        let (init, cipher) = Self::generate_keys(&mut inner, proxy);

        Self {
            inner,
            head: Some(init),
            decrypt_tail: 0,
            cipher,
        }
    }
}

impl<T: Transport + Tagged> Transport for Obfuscated<T> {
    fn pack(&mut self, buffer: &mut DequeBuffer<u8>) {
        self.inner.pack(buffer);
        self.cipher.encrypt(buffer.as_mut());
        if let Some(head) = self.head.take() {
            buffer.extend_front(&head);
        }
    }

    fn unpack(&mut self, buffer: &mut [u8]) -> Result<UnpackedOffset, Error> {
        if buffer.len() < self.decrypt_tail {
            panic!("buffer is smaller than what was decrypted");
        }

        self.cipher.decrypt(&mut buffer[self.decrypt_tail..]);
        self.decrypt_tail = buffer.len();

        match self.inner.unpack(buffer) {
            Ok(offset) => {
                self.decrypt_tail -= offset.next_offset;
                Ok(offset)
            }
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mtproxy_header_binds_secret_framing_and_datacenter() {
        let secret = [42; 16];
        let mut transport = Obfuscated::for_proxy(super::super::Abridged::new(), &secret, 4);
        let mut wire = DequeBuffer::with_capacity(8, 64);
        wire.extend([1; 8]);
        transport.pack(&mut wire);

        let mut header: [u8; 64] = wire[..64].try_into().unwrap();
        header.reverse();
        let mut proxy = ObfuscatedCipher::with_secret(&header, Some(&secret));
        proxy.decrypt(wire.as_mut());
        assert_eq!(&wire[56..60], &[0xef; 4]);
        assert_eq!(&wire[60..62], &4i16.to_le_bytes());
        assert_eq!(&wire[64..], &[2, 1, 1, 1, 1, 1, 1, 1, 1]);
    }
}
