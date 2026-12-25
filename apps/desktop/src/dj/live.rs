// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/live.rs — the live state of the engine.
//!
//! The tick of the studio asks the engine what it does right now: the
//! playhead of the decks, the level meters, the underruns and the timer
//! of the master mix recorder.  The reading lives in its own file, so
//! that the state module of the studio stays readable in one go.

use phairdj_audio::StereoLevels;

use super::*;

impl DjState {
    /// Read the live state of the engine into the decks.
    ///
    /// Called by the tick of the interface; it is the only place where
    /// the playhead and the level meters are refreshed.
    pub fn refresh(&mut self) {
        // The pads of the sampler are read before the decks: a pad that
        // still sounds is shown as long as the engine knows it.
        self.refresh_sampler();

        let Some(engine) = self.engine.clone() else {
            // Without an engine there is no output: the meter of the
            // master falls back to silence instead of keeping the level
            // of a signal that is gone.
            self.mixer.master_levels = StereoLevels::SILENT;
            self.refresh_master_peak_hold();
            self.refresh_channel_peak_hold();
            self.refresh_clip_latch();
            self.refresh_channel_clip_latch();
            return;
        };

        for index in 0..self.decks.len() {
            let deck = index as u32;
            let position = engine.position(deck);
            let playing = engine.is_playing(deck);
            let levels = engine.deck_levels(deck).unwrap_or(StereoLevels::SILENT);

            if let Some(slot) = self.deck_mut(deck) {
                slot.position_frames = position;
                slot.playing = playing;
                slot.levels = levels;
            }
        }

        // The loop of a deck is read back from the engine: the engine is
        // the one that knows whether a loop runs.  The end of a
        // beat-roll and the release of the slip mode clear the loop in
        // the engine, and the interface has to follow it.
        if self.is_ready() {
            self.refresh_loop_regions(&engine);
        }

        // The levels of the master are the levels the engine measures
        // behind the limiter of the output; the held peak follows them
        // and the clip latch counts a peak over full scale.  The left
        // and the right channel hold their peak apart, so the meter of
        // the master shows two markers of their own — and they count
        // their clips apart as well, so a clip in the left channel never
        // latches the right side of the badge.
        self.mixer.master_levels = engine.master_levels().unwrap_or(StereoLevels::SILENT);
        self.refresh_master_peak_hold();
        self.refresh_clip_latch();

        // Every channel has a clip latch of its own: a peak of a deck
        // that reaches the full scale is counted on that channel.  The
        // left and the right channel of a deck count their clips apart,
        // so a clip in the left channel never latches the right side of
        // the badge of that deck.
        self.refresh_channel_clip_latch();

        // Every channel holds a peak of its own: the held peak of a
        // deck follows the level of that deck and falls slowly when the
        // level falls below it.  The left and the right channel of a
        // deck hold their peak apart, so the meter of the deck shows
        // two markers of their own.
        self.refresh_channel_peak_hold();
        self.underruns = engine.underrun_count();

        // The hidden playhead of the slip mode moves with the material;
        // the interface shows it as the ghost playhead of the deck.
        self.refresh_slip_frames();

        // The timer of the master mix recorder counts the frames the
        // engine has captured (RECORD-001).
        self.refresh_recording();
    }
}
