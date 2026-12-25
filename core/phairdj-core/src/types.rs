// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Shared value types used across PhairDJ crates.
///
/// Keeping these in `phairdj-core` ensures there is one definition of each type
/// that all crates agree on without circular dependencies.
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------------------------------------------------------------------------
// The decks of the studio
// ---------------------------------------------------------------------------

/// The index of deck A — the left-hand side of the studio.
pub const DECK_A: u32 = 0;

/// The index of deck B — the right-hand side of the studio.
pub const DECK_B: u32 = 1;

/// The number of decks of the studio.
pub const DECK_COUNT: usize = 2;

/// The number of hot cue pads of a deck.
pub const HOT_CUE_SLOT_COUNT: usize = 8;

/// The number of pads of the performance sampler.
///
/// The pads are the ones the engine plays the samples on
/// (`PHAIRDJ_SAMPLER_SLOT_COUNT`); the count lives here so that the
/// keyboard map of the studio can name every pad of the sampler.
pub const SAMPLER_PAD_COUNT: usize = 4;

// ---------------------------------------------------------------------------
// Identifiers
// ---------------------------------------------------------------------------

/// Unique identifier for a track in the library.
///
/// Generated once on import and stored in the database.  Stable across moves
/// and renames as long as the file content hash matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackId(Uuid);

impl TrackId {
    /// Create a new random TrackId.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    /// Parse from a UUID string (e.g. from the database).
    pub fn parse(s: &str) -> Result<Self, uuid::Error> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl Default for TrackId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for TrackId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ---------------------------------------------------------------------------
// Deck index
// ---------------------------------------------------------------------------

/// Which of the two playback decks an operation targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deck {
    A,
    B,
}

impl Deck {
    /// Numeric index — useful for array indexing in the engine.
    pub fn index(self) -> usize {
        match self {
            Deck::A => 0,
            Deck::B => 1,
        }
    }
}

// ---------------------------------------------------------------------------
// Audio parameters
// ---------------------------------------------------------------------------

/// A normalised gain / fader value in the range [0.0, 1.0].
///
/// Values outside this range are clamped.  Use `Gain::new` for safe construction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Gain(f32);

impl Gain {
    /// Construct a Gain, clamping to [0, 1].
    pub fn new(v: f32) -> Self {
        Self(v.clamp(0.0, 1.0))
    }

    /// The underlying f32.
    pub fn value(self) -> f32 {
        self.0
    }
}

impl Default for Gain {
    fn default() -> Self {
        Self(1.0)
    }
}

// ---------------------------------------------------------------------------
// Song structure
// ---------------------------------------------------------------------------

/// A phrase kind produced by the AI phrase-detection model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhraseKind {
    Intro,
    Verse,
    Chorus,
    Drop,
    Outro,
    Break,
}

impl std::fmt::Display for PhraseKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            PhraseKind::Intro => "intro",
            PhraseKind::Verse => "verse",
            PhraseKind::Chorus => "chorus",
            PhraseKind::Drop => "drop",
            PhraseKind::Outro => "outro",
            PhraseKind::Break => "break",
        };
        write!(f, "{s}")
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_ids_are_unique() {
        let first = TrackId::new();
        let second = TrackId::new();
        assert_ne!(first, second);
    }

    #[test]
    fn track_id_display_round_trips_through_parse() {
        let id = TrackId::new();
        let text = id.to_string();
        assert_eq!(TrackId::parse(&text).expect("parse display form"), id);
    }

    #[test]
    fn track_id_parse_rejects_garbage() {
        assert!(TrackId::parse("not-a-uuid").is_err());
    }

    #[test]
    fn track_id_default_is_a_usable_id() {
        let id = TrackId::default();
        assert_eq!(TrackId::parse(&id.to_string()).expect("parse"), id);
    }

    #[test]
    fn track_id_serialises_as_a_uuid_string() {
        let id = TrackId::new();
        let json = serde_json::to_string(&id).expect("serialise");
        assert_eq!(json, format!("\"{id}\""));
        let back: TrackId = serde_json::from_str(&json).expect("deserialise");
        assert_eq!(back, id);
    }

    #[test]
    fn deck_index_maps_a_to_zero_and_b_to_one() {
        assert_eq!(Deck::A.index(), 0);
        assert_eq!(Deck::B.index(), 1);
    }

    #[test]
    fn deck_round_trips_through_json() {
        let json = serde_json::to_string(&Deck::B).expect("serialise");
        assert_eq!(json, "\"B\"");
        let back: Deck = serde_json::from_str(&json).expect("deserialise");
        assert_eq!(back, Deck::B);
    }

    #[test]
    fn gain_clamps_values_above_one() {
        assert_eq!(Gain::new(1.5).value(), 1.0);
    }

    #[test]
    fn gain_clamps_values_below_zero() {
        assert_eq!(Gain::new(-0.25).value(), 0.0);
    }

    #[test]
    fn gain_keeps_values_inside_the_unit_range() {
        assert_eq!(Gain::new(0.25).value(), 0.25);
    }

    #[test]
    fn gain_default_is_unity() {
        assert_eq!(Gain::default().value(), 1.0);
    }

    #[test]
    fn phrase_kind_display_uses_lowercase_names() {
        assert_eq!(PhraseKind::Intro.to_string(), "intro");
        assert_eq!(PhraseKind::Verse.to_string(), "verse");
        assert_eq!(PhraseKind::Chorus.to_string(), "chorus");
        assert_eq!(PhraseKind::Drop.to_string(), "drop");
        assert_eq!(PhraseKind::Outro.to_string(), "outro");
        assert_eq!(PhraseKind::Break.to_string(), "break");
    }

    #[test]
    fn phrase_kind_serialises_with_its_variant_name() {
        // The serde representation keeps the Rust variant name; the
        // human-readable form is the lowercase Display output.
        let json = serde_json::to_string(&PhraseKind::Chorus).expect("serialise");
        assert_eq!(json, "\"Chorus\"");
        let back: PhraseKind = serde_json::from_str(&json).expect("deserialise");
        assert_eq!(back, PhraseKind::Chorus);
    }
}
