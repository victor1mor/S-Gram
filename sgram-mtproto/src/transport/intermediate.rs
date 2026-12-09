// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use sgram_crypto::DequeBuffer;

use super::{Error, Tagged, Transport, UnpackedOffset};

/// A light MTProto transport protocol that guarantees data padded to 4 bytes.
///
/// This is an implementation of the [intermediate transport].
///
/// * Overhead: small.
/// * Minimum envelope length: 4 bytes.
/// * Maximum envelope length: 4 bytes.
///
/// It serializes the input payload as follows:
///
/// ```text
/// +----+----...----+
/// | len|  payload  |
/// +----+----...----+
///  ^^^^ 4 bytes
/// ```
///
/// [intermediate transport]: https://core.telegram.org/mtproto/mtproto-transports#intermediate
pub struct Intermediate {
    init: bool,
    padded: bool,
}

#[allow(clippy::new_without_default)]
impl Intermediate {
    const TAG: [u8; 4] = 0xee_ee_ee_ee_u32.to_le_bytes();

    pub fn new() -> Self {
        Self {
            init: false,
            padded: false,
        }
    }

    /// Padded intermediate mode for an MTProxy with a dd-prefixed secret.
    pub fn padded() -> Self {
        Self {
            padded: true,
            ..Self::new()
        }
    }

    fn tag(&self) -> [u8; 4] {
        if self.padded { [0xdd; 4] } else { Self::TAG }
    }
}

impl Transport for Intermediate {
    fn pack(&mut self, buffer: &mut DequeBuffer<u8>) {
        assert_eq!(buffer.len() % 4, 0);
        if self.padded {
            let mut padding = [0; 16];
            getrandom::fill(&mut padding).expect("failed to generate transport padding");
            buffer.extend(&padding[..usize::from(padding[15] & 15)]);
        }
        buffer.extend_front(&(buffer.len() as i32).to_le_bytes());
        if !self.init {
            buffer.extend_front(&self.tag());
            self.init = true;
        }
    }

    fn unpack(&mut self, buffer: &mut [u8]) -> Result<UnpackedOffset, Error> {
        let header = buffer.first_chunk().ok_or(Error::MissingBytes)?;
        let len = i32::from_le_bytes(*header);
        if len < 4 {
            return Err(Error::BadLen { got: len });
        }
        let end = 4 + len as usize;
        let data = buffer.get(4..end).ok_or(Error::MissingBytes)?;
        if len == 4 || (self.padded && len < 20) {
            let status = i32::from_le_bytes(*data.first_chunk().unwrap());
            if status < 0 {
                return Err(Error::BadStatus {
                    status: status.unsigned_abs(),
                });
            }
            return Err(Error::BadLen { got: len });
        }
        let len = if !self.padded {
            len as usize
        } else if data.starts_with(&[0; 8]) {
            let body_len = u32::from_le_bytes(data[16..20].try_into().unwrap()) as usize;
            let unpadded = 20usize.saturating_add(body_len);
            if !matches!(data.len().checked_sub(unpadded), Some(0..=15)) {
                return Err(Error::BadLen { got: len });
            }
            unpadded
        } else if let Some(ciphertext) = data.len().checked_sub(24) {
            24 + (ciphertext / 16) * 16
        } else {
            return Err(Error::BadLen { got: len });
        };
        Ok(UnpackedOffset {
            data_range: 4..4 + len,
            next_offset: end,
        })
    }
}

impl Tagged for Intermediate {
    fn init_tag(&mut self) -> [u8; 4] {
        self.init = true;
        self.tag()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a full intermediate transport, and `n` bytes of input data for it.
    fn setup_pack(n: usize) -> (Intermediate, DequeBuffer<u8>) {
        let mut buffer = DequeBuffer::with_capacity(n, 0);
        buffer.extend((0..n).map(|x| (x & 0xff) as u8));
        (Intermediate::new(), buffer)
    }

    #[test]
    fn pack_empty() {
        let (mut transport, mut buffer) = setup_pack(0);
        transport.pack(&mut buffer);
        assert_eq!(&buffer[..], &[0xee, 0xee, 0xee, 0xee, 0, 0, 0, 0]);
    }

    #[test]
    #[should_panic]
    fn pack_non_padded() {
        let (mut transport, mut buffer) = setup_pack(7);
        transport.pack(&mut buffer);
    }

    #[test]
    fn pack_normal() {
        let (mut transport, mut buffer) = setup_pack(128);
        let orig = buffer.clone();
        transport.pack(&mut buffer);
        assert_eq!(&buffer[..8], &[0xee, 0xee, 0xee, 0xee, 128, 0, 0, 0]);
        assert_eq!(&buffer[8..buffer.len()], &orig[..]);
    }

    #[test]
    fn unpack_small() {
        let mut transport = Intermediate::new();
        let mut buffer = DequeBuffer::with_capacity(1, 0);
        buffer.extend([1]);
        assert_eq!(transport.unpack(&mut buffer[..],), Err(Error::MissingBytes));
    }

    #[test]
    fn unpack_normal() {
        let (mut transport, mut buffer) = setup_pack(128);
        let orig = buffer.clone();
        transport.pack(&mut buffer);
        let n = 4; // init bytes
        let offset = transport.unpack(&mut buffer[n..]).unwrap();
        assert_eq!(&buffer[n..][offset.data_range], &orig[..]);
    }

    #[test]
    fn unpack_two_at_once() {
        let (mut transport, mut buffer) = setup_pack(128);
        let orig = buffer.clone();

        let mut two_buffer = DequeBuffer::with_capacity(0, 0);
        transport.pack(&mut buffer);
        two_buffer.extend(&buffer[4..]); // init bytes
        let single_size = two_buffer.len();

        buffer = orig.clone();
        transport.pack(&mut buffer);
        two_buffer.extend(&buffer[..]);

        let offset = transport.unpack(&mut two_buffer[..]).unwrap();
        assert_eq!(&buffer[offset.data_range], &orig[..]);
        assert_eq!(offset.next_offset, single_size);

        let n = offset.next_offset;
        let offset = transport.unpack(&mut two_buffer[n..]).unwrap();
        assert_eq!(&buffer[offset.data_range], &orig[..]);
    }

    #[test]
    fn unpack_bad_status() {
        let mut transport = Intermediate::new();
        let mut buffer = DequeBuffer::with_capacity(8, 0);
        buffer.extend(&(4_i32).to_le_bytes());
        buffer.extend(&(-404_i32).to_le_bytes());

        assert_eq!(
            transport.unpack(&mut buffer[..]),
            Err(Error::BadStatus { status: 404 })
        );
    }
    #[test]
    fn padded_frame_waits_for_every_byte_and_excludes_padding() {
        let mut transport = Intermediate::padded();
        let mut frame = vec![0; 4 + 40 + 13];
        frame[..4].copy_from_slice(&53i32.to_le_bytes());
        frame[4] = 1;
        assert_eq!(transport.unpack(&mut frame[..53]), Err(Error::MissingBytes));
        let offset = transport.unpack(&mut frame).unwrap();
        assert_eq!(offset.data_range, 4..44);
        assert_eq!(offset.next_offset, 57);

        let mut frame = vec![0; 4 + 24 + 9];
        frame[..4].copy_from_slice(&33i32.to_le_bytes());
        frame[20..24].copy_from_slice(&4u32.to_le_bytes());
        let offset = transport.unpack(&mut frame).unwrap();
        assert_eq!(offset.data_range, 4..28);
        assert_eq!(offset.next_offset, 37);
    }
}
