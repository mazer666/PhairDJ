// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/stems.rs — the separated stems of a deck.
//!
//! A deck can show the four separated stems instead of the equaliser:
//! the vocals, the drums, the bass and the rest of the track.  Every
//! stem has its own fader and its own mute.
//!
//! The engine knows one gain per stem, so a muted stem is played with
//! the gain zero.  The gain the interface shows is the gain of the
//! fader; the gain the engine gets is the gain of the fader, unless
//! the stem is muted.

use super::*;

impl DjState {
    /// Set the gain of a separated stem of a deck.
    ///
    /// The gain is the gain of the fader; a muted stem keeps its mute
    /// and is still played with the gain zero.
    pub(super) fn set_stem_gain(&mut self, deck: u32, stem: u32, gain: f32) {
        let Some(stem) = stem_index(stem) else {
            return;
        };

        let gain = gain.clamp(0.0, 1.5);

        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.stem_gains[stem] = gain;
        }

        let effective = self.deck(deck).effective_stem_gain(stem);
        self.dispatch_stem_gain(deck, stem, effective);
    }

    /// Mute a separated stem of a deck or release the mute.
    pub(super) fn toggle_stem_mute(&mut self, deck: u32, stem: u32) {
        let Some(stem) = stem_index(stem) else {
            return;
        };

        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.stem_mutes[stem] = !deck_state.stem_mutes[stem];
        }

        let effective = self.deck(deck).effective_stem_gain(stem);
        self.dispatch_stem_gain(deck, stem, effective);
    }

    /// Switch the mixer strip of a deck.
    ///
    /// The strip either shows the equaliser or the separated stems; the
    /// engine is not told about it, because the strip is a part of the
    /// interface and not of the sound.
    pub(super) fn set_mixer_mode(&mut self, deck: u32, mode: MixerMode) {
        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.mixer_mode = mode;
        }
    }

    /// Send the gain of a separated stem to the engine.
    fn dispatch_stem_gain(&mut self, deck: u32, stem: usize, gain: f32) {
        if let Some(engine) = self.engine.clone() {
            engine.set_stem_gain(deck, stem as u32, gain);
        }

        self.dispatched.push(EngineCommand::SetStemGain {
            deck,
            stem: stem as u32,
            gain,
        });
    }
}

/// The stem of a deck, when the stem exists.
///
/// A stem outside of the four stems of a deck is not a stem; such a
/// message is ignored instead of changing another stem.
fn stem_index(stem: u32) -> Option<usize> {
    if (stem as usize) < STEM_COUNT {
        Some(stem as usize)
    } else {
        None
    }
}
