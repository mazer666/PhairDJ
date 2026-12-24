// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/macro_arm.rs — a macro that waits for the phrase of a deck
//! (MACRO-003).
//!
//! A transition macro is fired by hand: the DJ presses the button of
//! the macro and the studio moves the controls.  The armed macro is the
//! other way round: the DJ arms the macro on a deck, and the studio
//! fires it as soon as the playhead of that deck reaches the next
//! boundary of the track — the start of the next phrase, or the next
//! downbeat of the beatgrid when the track has no phrases.
//!
//! The armed macro is therefore *anchored* in the music: it starts on
//! the downbeat of a section and not in the middle of a bar, and the
//! events of the macro keep their musical position because the replay
//! is started with the tempo of the deck.
//!
//! The arming can be taken back at any time; the badge of the macro
//! strip shows which macro waits and for which deck.

use super::macro_controls;
use super::{deck_label, DjState, DECK_A};

// ---------------------------------------------------------------------------
// The armed macro
// ---------------------------------------------------------------------------

/// A macro that waits for the boundary of a track.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmedMacro {
    /// The identifier of the macro in the store.
    pub macro_id: String,
    /// The name of the macro, as the strip shows it.
    pub macro_name: String,
    /// The deck the macro waits for.
    pub deck: u32,
    /// The frame the playhead has to reach for the macro to start.
    pub target_frame: u64,
    /// The name of the boundary the macro waits for.
    ///
    /// The name is the label of the phrase ("Drop 2") or the hint that
    /// the macro waits for the next downbeat of the beatgrid.
    pub target_label: String,
}

// ---------------------------------------------------------------------------
// The state of the studio
// ---------------------------------------------------------------------------

impl DjState {
    /// The macro that waits for the boundary of a deck.
    ///
    /// The answer is `None` when no macro is armed.
    pub fn armed_macro(&self) -> Option<&ArmedMacro> {
        self.armed_macro.as_ref()
    }

    /// The deck a macro is anchored to when the user arms it.
    ///
    /// The anchor is the deck that plays; a studio without a deck that
    /// plays takes deck A.
    pub fn macro_anchor_deck(&self) -> u32 {
        macro_controls::anchor_deck(self)
            .map(|(deck, _tempo)| deck)
            .unwrap_or(DECK_A)
    }

    /// Arm a macro of the store on a deck.
    ///
    /// The macro waits for the next boundary of the track on the deck:
    /// the start of the next phrase, or the next downbeat of the
    /// beatgrid when the track has no phrases.  A deck without a track,
    /// without a beatgrid and without phrases has no boundary to wait
    /// for; the studio says so and arms nothing.
    pub(super) fn arm_macro_at_phrase(&mut self, id: &str, deck: u32) {
        if self.deck_at(deck as usize).is_none() {
            self.errors
                .push(format!("Deck {} does not exist.", deck_label(deck)));
            return;
        }

        let Some(name) = self.macro_name_of(id) else {
            self.errors
                .push(format!("The macro '{id}' is not in the store."));
            return;
        };

        let Some((target_frame, target_label)) = self.next_boundary(deck) else {
            self.notice = Some(format!(
                "Deck {}: the track has no phrases and no beatgrid; the macro cannot be armed.",
                deck_label(deck)
            ));
            return;
        };

        self.armed_macro = Some(ArmedMacro {
            macro_id: id.to_string(),
            macro_name: name.clone(),
            deck,
            target_frame,
            target_label: target_label.clone(),
        });

        self.notice = Some(format!(
            "The macro '{name}' is armed for {} of deck {}.",
            target_label,
            deck_label(deck)
        ));
    }

    /// Take the armed macro back.
    ///
    /// The macro stays in the store; only the arming is gone.
    pub(super) fn cancel_armed_macro(&mut self) {
        let Some(armed) = self.armed_macro.take() else {
            self.notice = Some("No macro is armed.".to_string());
            return;
        };

        self.notice = Some(format!(
            "The macro '{}' is not armed any more.",
            armed.macro_name
        ));
    }

    /// The name of a macro of the store.
    fn macro_name_of(&self, id: &str) -> Option<String> {
        self.macros
            .saved_macros()
            .iter()
            .find(|summary| summary.id == id)
            .map(|summary| summary.name.clone())
    }

    /// The next boundary of the track on a deck.
    ///
    /// The boundary is the start of the next phrase.  A track without
    /// phrases has no phrase to wait for; the next downbeat of the
    /// beatgrid takes its place.  A track without a beatgrid has no
    /// boundary at all.
    fn next_boundary(&self, deck: u32) -> Option<(u64, String)> {
        let slot = self.deck_at(deck as usize)?;

        // The phrases of the track come first: they are the boundaries
        // the DJ reads.
        if let Some(marker) = self
            .phrases(deck)
            .iter()
            .find(|marker| marker.start_frame > slot.position_frames)
        {
            return Some((marker.start_frame, marker.label.clone()));
        }

        self.next_downbeat(deck)
    }

    /// The next downbeat of the beatgrid of a deck.
    ///
    /// The beatgrid of a file may live in another sample rate than the
    /// engine; both sides are therefore counted in seconds before the
    /// frame of the engine is computed.
    fn next_downbeat(&self, deck: u32) -> Option<(u64, String)> {
        let slot = self.deck_at(deck as usize)?;

        let bpm = slot.bpm;
        if bpm <= 0.0 || !bpm.is_finite() {
            return None;
        }

        let first_beat_frame = slot.first_beat_frame?;
        let engine_rate = self.sample_rate();
        if engine_rate == 0 {
            return None;
        }

        let grid_rate = if slot.sample_rate > 0 {
            slot.sample_rate
        } else {
            engine_rate
        };

        let first_beat_seconds = first_beat_frame as f64 / grid_rate as f64;
        let beat_seconds = 60.0 / bpm as f64;
        let position_seconds = slot.position_frames as f64 / engine_rate as f64;

        let beats = (position_seconds - first_beat_seconds) / beat_seconds;
        if !beats.is_finite() {
            return None;
        }

        // The beat behind the playhead is the one that is playing; the
        // macro waits for the one that comes after it.
        let next_beat = beats.floor() + 1.0;
        let target_seconds = first_beat_seconds + next_beat * beat_seconds;
        let target_frame = (target_seconds * engine_rate as f64).round() as u64;

        Some((target_frame, "the next downbeat".to_string()))
    }

    /// Fire the armed macro when the playhead reaches its boundary.
    ///
    /// The function is called by the tick of the studio: every 33 ms it
    /// looks at the deck the macro waits for and fires the macro as soon
    /// as the playhead has passed the boundary.
    pub(super) fn tick_armed_macro(&mut self) {
        let Some(armed) = self.armed_macro.clone() else {
            return;
        };

        let Some(slot) = self.deck_at(armed.deck as usize) else {
            self.armed_macro = None;
            return;
        };

        if slot.position_frames < armed.target_frame {
            return;
        }

        // The macro has waited long enough: it is fired and the studio
        // waits for the next one.
        self.armed_macro = None;

        if let Err(error) = self.start_macro_replay_for_agent(&armed.macro_id, Some(armed.deck)) {
            self.errors.push(error);
        }
    }
}
