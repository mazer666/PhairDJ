// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/content_id.rs — the identifier of a file that has none of its own.
//!
//! A track of the library carries an identifier of its own: the database
//! names it.  A track that was dropped onto a deck has none — the studio
//! has to name it itself before it can look for its lyrics.
//!
//! The identifier is derived from the *content* of the file, not from its
//! path: the SHA-256 of the bytes.  A file that was moved or renamed keeps
//! its content and therefore its identifier, so the lyrics that were
//! resolved for it are found again (LYR-001 criterion 2).
//!
//! The hash is read on a worker thread, never on the thread of the
//! interface: the window stays responsive while a big file is read.

use std::path::Path;

use phairdj_core::TrackId;

/// The number of bytes of the digest that become the identifier.
const DIGEST_BYTES: usize = 16;

/// The identifier of a file, derived from the content of the file.
///
/// The value is `None` when the file cannot be read: the caller then
/// falls back to the identifier of the path.
pub(super) fn content_track_id(path: &Path) -> Option<TrackId> {
    let digest = phairdj_library::hash::sha256_file(path).ok()?;
    track_id_from_digest(&digest)
}

/// The identifier of the bytes of a digest.
///
/// The first sixteen bytes of the SHA-256 become the identifier, with the
/// version and the variant bits set as the standard of the identifier
/// asks.  The value only depends on the digest, never on the place the
/// file lies in.
pub(super) fn track_id_from_digest(digest: &str) -> Option<TrackId> {
    let bytes = digest.as_bytes();
    if bytes.len() < DIGEST_BYTES * 2 {
        return None;
    }

    let mut raw = [0u8; DIGEST_BYTES];
    for (index, byte) in raw.iter_mut().enumerate() {
        let high = hex_value(bytes[index * 2])?;
        let low = hex_value(bytes[index * 2 + 1])?;
        *byte = (high << 4) | low;
    }

    raw[6] = (raw[6] & 0x0f) | 0x40;
    raw[8] = (raw[8] & 0x3f) | 0x80;

    TrackId::parse(&identifier_text(&raw)).ok()
}

/// The text of an identifier.
fn identifier_text(raw: &[u8; DIGEST_BYTES]) -> String {
    let mut text = String::with_capacity(36);

    for (index, byte) in raw.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            text.push('-');
        }
        text.push_str(&format!("{byte:02x}"));
    }

    text
}

/// The value of a hexadecimal digit.
fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}
