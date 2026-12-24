// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/macro_transition.rs — the built-in transitions of the studio.
//!
//! Requirements: MACRO-004 (the replay follows the clock of the deck),
//! MACRO-005 (the built-in transition modes).
//!
//! The module holds two things:
//!
//!   * the anchor of a running replay — the deck whose playhead
//!     carries the replay and the frame the replay started at.  The
//!     anchor is what keeps a macro on the beat of the deck: the
//!     replay counts the frames of the engine, not the seconds of the
//!     machine (MACRO-004),
//!   * the built-in transitions — the DJ fires one of them with a
//!     single click, and the studio builds the macro, anchors it to
//!     the deck that plays and replays it (MACRO-005).

use phairdj_macros::{build_transition_macro, TransitionMode};

use super::{DjState, MacroState, DECK_A, DECK_B};

/// The deck and the frame a running replay is anchored to.
///
/// The anchor is the promise that the replay follows the music of the
/// deck: the events of the macro are given in beats, and the beats are
/// counted from the frames of the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayAnchor {
    /// The deck whose playhead carries the replay.
    pub deck: u32,
    /// The frame of the playhead the replay started at.
    pub frame: u64,
}

impl ReplayAnchor {
    /// An anchor on a frame of a deck.
    pub fn new(deck: u32, frame: u64) -> Self {
        Self { deck, frame }
    }
}

/// The deck a built-in transition moves the crossfader towards.
///
/// The deck that comes in is the deck that does not play: the track on
/// it is cued and waits.  A studio in which both decks play or in which
/// no deck plays has no clear target; the first deck takes the
/// transition then.
pub fn transition_target_deck(state: &DjState) -> u32 {
    match (state.deck(DECK_A).playing, state.deck(DECK_B).playing) {
        (true, false) => DECK_B,
        _ => DECK_A,
    }
}

/// The deck a built-in transition leaves.
///
/// The outgoing deck is the deck that plays: its bass is taken away
/// and its echo is the one that opens.
pub fn transition_outgoing_deck(target_deck: u32) -> u32 {
    if target_deck == DECK_B {
        DECK_A
    } else {
        DECK_B
    }
}

/// Blend into the other deck because a track ends soon.
///
/// The rescue is the gesture of the mixer when a track runs out: the
/// other deck starts and the crossfader sweeps over to it.  The deck
/// that ends is the deck that leaves, so the blend is anchored to it
/// and follows its playhead.
///
/// The rescue needs a track to blend into.  A deck that waits without
/// a track is refused with a notice: the studio does not pretend that
/// a blend into an empty deck is a blend.
pub fn rescue_blend(state: &mut DjState, from_deck: usize) {
    let Some(from) = state.deck_at(from_deck) else {
        state.set_notice("There is no such deck.");
        return;
    };

    // The deck that comes in is the other one; the studio knows two
    // decks, so the other one is well known.
    let target = if from.index == DECK_A { DECK_B } else { DECK_A };

    if !state.deck(target).is_loaded() {
        state.set_notice(format!(
            "There is no track on deck {}: load one before the blend.",
            if target == DECK_B { "B" } else { "A" }
        ));
        return;
    }

    // The deck that comes in starts when it waits; a deck that already
    // plays keeps playing.
    if !state.deck(target).playing {
        state.toggle_play(target);
    }

    state.start_transition_macro(TransitionMode::SmoothBlend, target);
}

// ---------------------------------------------------------------------------
// The macro engine
// ---------------------------------------------------------------------------

impl MacroState {
    /// Start a built-in transition.
    ///
    /// The macro is built by the macro crate and is not written into
    /// the store of the user: a built-in transition is a gesture, not
    /// a macro the DJ has recorded (MACRO-005).
    pub fn begin_transition(
        &mut self,
        mode: TransitionMode,
        target_deck: u8,
        tempo: f32,
        anchor: Option<ReplayAnchor>,
    ) -> Result<(), String> {
        if self.is_recording() {
            return Err("A recording is running; stop it before the transition.".to_string());
        }

        let macro_ = build_transition_macro(mode, target_deck);
        self.start_replay_of(&macro_, tempo, anchor)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_anchor_names_its_deck_and_its_frame() {
        let anchor = ReplayAnchor::new(1, 44_100);
        assert_eq!(anchor.deck, 1);
        assert_eq!(anchor.frame, 44_100);
    }

    #[test]
    fn the_outgoing_deck_is_the_other_one() {
        assert_eq!(transition_outgoing_deck(DECK_A), DECK_B);
        assert_eq!(transition_outgoing_deck(DECK_B), DECK_A);
    }
}
