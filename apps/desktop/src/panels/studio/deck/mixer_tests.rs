// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the gating of the mixer strip.
//!
//! The strip of a deck must never show a live stem fader for a deck
//! that has no separated stems: the user would move a fader that does
//! not change the sound.

use super::mixer::stems_are_live;

use crate::dj::DjState;

/// A deck without separated stems.
fn deck_without_stems() -> crate::dj::DeckState {
    let state = DjState::without_engine();
    let deck = state.deck(0).clone();
    deck
}

#[test]
fn a_deck_without_stems_has_no_live_stem_fader() {
    let deck = deck_without_stems();

    assert!(!deck.has_stems);
    assert!(!stems_are_live(&deck));
}

#[test]
fn a_deck_with_stems_has_a_live_stem_fader() {
    let mut deck = deck_without_stems();
    deck.has_stems = true;

    assert!(stems_are_live(&deck));
}
