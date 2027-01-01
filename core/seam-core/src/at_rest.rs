// SPDX-License-Identifier: AGPL-3.0-only
//! What a device keeps on its own disk, sealed with AES-256-GCM under the app's 32-byte storage
//! key (Keychain, Secret Service or Android Keystore): a blob alone is useless without it.
//!
//! Blob: version (1) | 12-byte random nonce | AES-256-GCM(content), its kind as the associated data.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;

use crate::{Error, Result};

const VERSION: u8 = 1;

/// What a blob is. Every kind has its own associated data, so one can't be opened as another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The device itself: keys, peers and sessions ([`crate::state`]).
    State,
    /// Which conversations the user deleted on a computer, so the phone's next sync doesn't
    /// bring them back.
    DeletedConversations,
}

impl Kind {
    fn aad(self) -> &'static [u8] {
        match self {
            Kind::State => b"seam-state-v1",
            Kind::DeletedConversations => b"seam-deleted-v1",
        }
    }
}

pub fn seal(kind: Kind, storage_key: &[u8; 32], content: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0u8; 12];
    rand::rng().fill_bytes(&mut nonce);
    let sealed = Aes256Gcm::new(storage_key.into())
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: content,
                aad: kind.aad(),
            },
        )
        .map_err(|_| Error::BadState)?;
    Ok([&[VERSION][..], &nonce, &sealed].concat())
}

/// Fails on a wrong key, another kind of blob, or any tampering.
pub fn open(kind: Kind, storage_key: &[u8; 32], blob: &[u8]) -> Result<Vec<u8>> {
    if blob.len() < 13 || blob[0] != VERSION {
        return Err(Error::BadState);
    }
    Aes256Gcm::new(storage_key.into())
        .decrypt(
            Nonce::from_slice(&blob[1..13]),
            Payload {
                msg: &blob[13..],
                aad: kind.aad(),
            },
        )
        .map_err(|_| Error::BadState)
}

#[cfg(test)]
mod tests {
    use super::{Kind, open, seal};

    const KEY: [u8; 32] = [42; 32];

    #[test]
    fn what_was_sealed_opens_with_its_key_and_reads_as_nothing_without_it() {
        let blob = seal(Kind::DeletedConversations, &KEY, b"sms:7").unwrap();
        assert!(!blob.windows(5).any(|w| w == b"sms:7"));
        let back = open(Kind::DeletedConversations, &KEY, &blob).unwrap();
        assert_eq!(back, b"sms:7");
        assert!(open(Kind::DeletedConversations, &[1; 32], &blob).is_err());
    }

    /// The state file swapped for another of Seam's files, or the other way round, never opens.
    #[test]
    fn one_kind_never_opens_as_another() {
        let blob = seal(Kind::DeletedConversations, &KEY, b"x").unwrap();
        assert!(open(Kind::State, &KEY, &blob).is_err());
        let blob = seal(Kind::State, &KEY, b"x").unwrap();
        assert!(open(Kind::DeletedConversations, &KEY, &blob).is_err());
    }

    #[test]
    fn any_changed_or_missing_byte_is_refused() {
        let blob = seal(Kind::DeletedConversations, &KEY, b"content").unwrap();
        for i in 0..blob.len() {
            let mut changed = blob.clone();
            changed[i] ^= 1;
            assert!(open(Kind::DeletedConversations, &KEY, &changed).is_err());
            assert!(open(Kind::DeletedConversations, &KEY, &blob[..i]).is_err());
        }
    }

    #[test]
    fn the_same_content_never_seals_the_same_twice() {
        let once = seal(Kind::State, &KEY, b"x").unwrap();
        assert_ne!(once, seal(Kind::State, &KEY, b"x").unwrap());
    }
}
