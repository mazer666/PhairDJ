// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/harmonic.rs — the harmonic relation between the two decks.
//!
//! The module answers one question: how do the keys of deck A and deck
//! B fit together?  The answer comes from the Camelot wheel of the
//! library (`phairdj_library::camelot`), so that the badge of the studio
//! and the smart crates of the library cannot disagree: a crate that
//! asks for "8A" and a badge that reads "8A ↔ 9A" speak about the same
//! wheel.
//!
//! The relations are the four the wheel knows:
//!
//!   * `SameKey` — both decks carry the same key;
//!   * `RelativeMajorMinor` — the major key and the relative minor of
//!     the same hour (8A and 8B);
//!   * `Adjacent` — one hour apart on the wheel, with the same mode;
//!     the wheel wraps around, so 12A and 1A are neighbours;
//!   * `Contrast` — the keys stand far apart on the wheel.
//!
//! A deck without a key has no relation to the other one: the helper
//! then answers `None`, and the interface shows nothing rather than
//! claiming a relation it cannot know.

use crate::camelot::CamelotKey;

use super::{DjState, DECK_A, DECK_B};

/// The relation between the key of deck A and the key of deck B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicRelation {
    /// Both decks carry the same key.
    SameKey,
    /// A major key and the relative minor of the same hour (8A and 8B).
    RelativeMajorMinor,
    /// One hour apart on the wheel, with the same mode.
    Adjacent,
    /// The keys stand far apart on the wheel.
    Contrast,
}

impl HarmonicRelation {
    /// True when the two keys fit together.
    ///
    /// The three relations that fit are the ones the library counts as
    /// a harmonic match: the same key, the relative pair and the
    /// neighbour of the wheel.
    pub fn is_compatible(self) -> bool {
        !matches!(self, HarmonicRelation::Contrast)
    }

    /// The name of the relation, as the badge shows it.
    pub fn label(self) -> &'static str {
        match self {
            HarmonicRelation::SameKey => "SAME KEY",
            HarmonicRelation::RelativeMajorMinor => "RELATIVE",
            HarmonicRelation::Adjacent => "HARMONIC",
            HarmonicRelation::Contrast => "CLASH",
        }
    }
}

/// The badge of the harmonic relation between the two decks.
///
/// The badge carries the codes of the wheel of both decks, so the DJ
/// sees which pair of keys the relation belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmonicBadge {
    /// The code of the wheel of deck A, for example "8A".
    pub deck_a: String,
    /// The code of the wheel of deck B, for example "9A".
    pub deck_b: String,
    /// The relation between the two keys.
    pub relation: HarmonicRelation,
}

impl HarmonicBadge {
    /// The text of the badge, for example "8A ↔ 9A HARMONIC".
    pub fn label(&self) -> String {
        format!(
            "{} ↔ {} {}",
            self.deck_a,
            self.deck_b,
            self.relation.label()
        )
    }
}

/// The relation between the keys of the two decks.
///
/// The keys may be written in either spelling ("Am" or "8A").  A key
/// that is missing or that cannot be read gives no relation at all:
/// the answer is then `None`.
pub fn harmonic_badge(deck_a_key: Option<&str>, deck_b_key: Option<&str>) -> Option<HarmonicBadge> {
    let deck_a = deck_a_key.and_then(CamelotKey::parse)?;
    let deck_b = deck_b_key.and_then(CamelotKey::parse)?;

    Some(HarmonicBadge {
        deck_a: deck_a.format(),
        deck_b: deck_b.format(),
        relation: relation_between(&deck_a, &deck_b),
    })
}

impl DjState {
    /// The harmonic relation between the two decks.
    ///
    /// The answer is `None` when one of the decks carries a track whose
    /// key the library does not know.
    pub fn harmonic_badge(&self) -> Option<HarmonicBadge> {
        harmonic_badge(
            self.deck(DECK_A).key.as_deref(),
            self.deck(DECK_B).key.as_deref(),
        )
    }
}

/// The relation between two keys of the wheel.
///
/// The wheel is read through its position: the hour of the key and the
/// rank of its letter.  Two keys of the same hour with the same letter
/// are the same key; two keys of the same hour with a different letter
/// are the relative major and the relative minor.
fn relation_between(deck_a: &CamelotKey, deck_b: &CamelotKey) -> HarmonicRelation {
    let (hour_a, letter_a) = deck_a.wheel_position();
    let (hour_b, letter_b) = deck_b.wheel_position();

    if hour_a == hour_b {
        return if letter_a == letter_b {
            HarmonicRelation::SameKey
        } else {
            HarmonicRelation::RelativeMajorMinor
        };
    }

    if letter_a == letter_b {
        // One hour apart, on either side of the wheel.  The distance of
        // eleven hours is the same neighbour, counted the other way
        // round: 12A and 1A stand next to each other.
        let distance = i32::from(hour_a) - i32::from(hour_b);
        let distance = distance.unsigned_abs();

        if distance == 1 || distance == 11 {
            return HarmonicRelation::Adjacent;
        }
    }

    HarmonicRelation::Contrast
}
