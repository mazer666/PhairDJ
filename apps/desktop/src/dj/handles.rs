// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/handles.rs — what every message of the studio does.
//!
//! The handlers live in their own file so that the state module stays
//! readable.  A handler does two things: it changes the state of the
//! interface and it forwards the change to the engine.  A command the
//! engine refuses is reported in the errors of the state.

use super::auto_gain;
use super::beatgrid;
use super::macro_controls;
use super::stems;
use super::*;

impl DjState {
    /// Load a track onto a deck.
    pub(super) fn load_track(&mut self, deck: u32, track: LoadedTrack) -> Task<DjMessage> {
        let mut total_frames = 0u64;
        let mut failure: Option<String> = None;

        // The slip mode is released before the new file is loaded: the
        // hidden playhead of the deck belongs to the old track.
        self.release_slip(deck);

        // The extraction of the waveform of the new track is started
        // before the file is loaded: the number of the load grows, so a
        // measurement of the track that was on the deck before is
        // dropped when it arrives.
        let waveform_request = super::waveform::begin_extraction(self, deck, &track);

        if let Some(engine) = self.engine.clone() {
            self.dispatched.push(EngineCommand::Load {
                deck,
                path: track.path.clone(),
            });

            match engine.load(deck, &track.path) {
                Ok(()) => {
                    total_frames = engine.total_frames(deck);
                }
                Err(error) => {
                    failure = Some(format!("The track could not be loaded ({error})."));
                }
            }
        }

        // A new track is not cued: the headphones belong to the track
        // that was cued before, not to the new one.  The engine is told
        // the same, so both agree about what is cued.
        let cue_released = self.release_deck_cue(deck);

        // A new track has another key: the key lock of the deck is
        // released, so the deck plays vinyl-style again.  The engine is
        // told the same, so both agree about the key of the deck.
        let key_lock_released = self.release_key_lock(deck);

        if let Some(slot) = self.deck_mut(deck) {
            slot.path = Some(track.path.clone());
            slot.track_id = track.track_id;
            // The hash of the file belongs to the deck: the cached
            // waveform is only used when it was computed from this very
            // file.
            slot.content_hash = track.content_hash.clone();
            slot.title = track.title.clone();
            slot.artist = track.artist.clone();
            slot.bpm = track.bpm.unwrap_or(0.0);
            slot.key = track.key.clone();
            slot.first_beat_frame = None;
            slot.sample_rate = 0;
            slot.beatgrid_reliable = false;
            slot.playing = false;
            slot.position_frames = 0;
            slot.total_frames = total_frames;
            slot.peaks = None;
            slot.cue_frame = None;
            slot.cue_enabled = !cue_released;
            slot.hot_cues = [None; HOT_CUE_SLOTS];
            slot.loop_enabled = false;
            // The loop of the old track belongs to the old track: the
            // new one starts without a region.
            slot.loop_region = None;
            slot.stem_gains = [1.0; STEM_COUNT];
            slot.stem_mutes = [false; STEM_COUNT];
            // A new track has no separated stems: the mixer strip goes
            // back to the equaliser, so the interface never shows a
            // stem fader that cannot change the sound.
            slot.has_stems = false;
            slot.stems_separating = false;
            slot.stems_notice = None;
            slot.mixer_mode = MixerMode::Eq;
            slot.levels = StereoLevels::SILENT;
            slot.key_lock = !key_lock_released;
            // A new track has another tempo: the deck no longer plays
            // in the tempo of the other deck, so the sync lock is
            // released (DECK-005).
            slot.sync_locked = false;
            // The lyrics of the old track belong to the old track: the
            // deck shows none until the resolution of the new one
            // finishes (LYR-001).
            slot.lyrics = None;
            slot.lyrics_notice = None;
            // The loudness of the new track: the auto gain matches it to
            // the target loudness of the user.
            slot.loudness = track.loudness;
        }

        // The phrases of the old track belong to the old track: the new
        // ones come from the library when it already knows them, and are
        // measured again when the grid and the waveform of the new track
        // arrive (BPM-004).
        if let Some(slot) = self.phrase_slot_mut(deck) {
            slot.clear();
        }

        // The phrases the library already holds are shown at once: the
        // pills of the phrase strip do not wait for the waveform.
        super::phrase_store::rehydrate_phrases(self, deck, &track);

        // The hot cue points of the track belong to the track: they are
        // read from the library and given to the engine, so the pads
        // show their cue points at once (DECK-003).
        super::hot_cue_store::rehydrate_hot_cues(self, deck, &track);

        // The waveform the library already holds is shown at once: the
        // deck does not wait for another round of decoding.  A cache
        // that the studio can draw is the whole waveform of the track,
        // so the file is not decoded again in the background.
        let cached_waveform = super::waveform_store::rehydrate_waveform(self, deck, &track);

        // The waveform of a track that the library does not know is
        // measured in the background: the thread that draws the window
        // never waits for the decoding of the file.
        let task = if cached_waveform {
            Task::none()
        } else {
            match (self.engine.clone(), self.waveform_cell(deck)) {
                (Some(engine), Some(cell)) => {
                    super::waveform::waveform_task(engine, waveform_request, cell)
                }
                _ => Task::none(),
            }
        };

        // The tempo of the new track changes the delay of the echo of
        // the deck.
        self.resync_echo_delay(deck);

        // The auto gain brings the new track to the target loudness of
        // the user.  A track that was never measured keeps the trim of
        // the deck, and a user who mixes by ear switches the auto gain
        // off in the settings.
        if self.auto_gain.enabled {
            auto_gain::apply_auto_gain(self, deck);
        }

        // The stems of the track may already be in the cache: the deck
        // plays them right away and the stem faders are live.
        stems::apply_cached_stems(self, deck, &track);

        // The beatgrid of the track: the stored one when it still
        // belongs to the file, otherwise an analysis in the background.
        let grid = beatgrid::prepare_beatgrid(self, deck, &track);

        // The lyrics of the track: the sidecar file next to it or the
        // entry of the local cache.  The resolution runs in the
        // background, so the deck is playable right away (LYR-001).
        let lyrics = super::lyrics::prepare_lyrics(self, deck, &track);

        // The new track may have another tempo: a deck that is locked
        // onto this one follows it.
        self.refresh_sync_locks();

        if let Some(error) = failure {
            self.errors.push(error);
        }

        Task::batch([task, grid, lyrics])
    }

    /// Start or stop a deck.
    pub(super) fn toggle_play(&mut self, deck: u32) {
        let playing = self.deck(deck).playing;

        if let Some(engine) = self.engine.clone() {
            let result = if playing {
                engine.pause(deck)
            } else {
                engine.play(deck)
            };

            match result {
                Ok(()) => {
                    self.dispatched.push(if playing {
                        EngineCommand::Pause { deck }
                    } else {
                        EngineCommand::Play { deck }
                    });
                }
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.playing = !playing;
        }
    }

    /// Move a deck to another position.
    pub(super) fn seek(&mut self, deck: u32, frame: u64) {
        let frame = frame.min(self.deck(deck).total_frames);

        if let Some(engine) = self.engine.clone() {
            match engine.seek(deck, frame) {
                Ok(()) => self.dispatched.push(EngineCommand::Seek { deck, frame }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.position_frames = frame;
        }
    }

    /// Set the playback speed of a deck.
    ///
    /// A tempo the user sets by hand releases the sync lock of the deck
    /// (DECK-005): the deck plays on its own again and the other deck
    /// is not dragged along by the change.
    pub(super) fn set_tempo(&mut self, deck: u32, ratio: f32) {
        // The user takes the tempo over: the lock of this deck is
        // released before the new speed is applied.
        self.release_sync_lock(deck);

        self.apply_tempo(deck, ratio);

        // A deck that is locked onto this one follows the new speed.
        self.refresh_sync_locks();
    }

    /// Apply a playback speed to a deck without touching its lock.
    ///
    /// The function is the way the studio sets a speed it has decided
    /// itself: the sync of a deck and the follow of a locked deck both
    /// use it, so neither of them breaks the lock it works with.
    pub(super) fn apply_tempo(&mut self, deck: u32, ratio: f32) {
        let ratio = ratio.clamp(TEMPO_MIN, TEMPO_MAX);

        if let Some(engine) = self.engine.clone() {
            engine.set_tempo_ratio(deck, ratio);
            self.dispatched
                .push(EngineCommand::SetTempoRatio { deck, ratio });
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.tempo_ratio = ratio;
        }

        // The echo of the deck follows the tempo: the delay is computed
        // again, so the echo stays in time with the track.
        self.resync_echo_delay(deck);
    }

    /// Nudge the playback speed of a deck.
    pub(super) fn nudge_tempo(&mut self, deck: u32, delta: f32) {
        let current = self.deck(deck).tempo_ratio;
        self.set_tempo(deck, current + delta);
    }

    /// Set the channel fader of a deck.
    pub(super) fn set_fader(&mut self, deck: u32, value: f32) {
        let value = value.clamp(0.0, 1.0);

        if let Some(engine) = self.engine.clone() {
            engine.set_fader(deck, value);
            self.dispatched
                .push(EngineCommand::SetFader { deck, value });
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.fader = value;
        }

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_controls::fader_channel(deck), value);
    }

    /// Set a band of the equaliser of a deck.
    pub(super) fn set_eq(&mut self, deck: u32, band: u32, gain: f32) {
        let gain = gain.clamp(0.0, 2.0);
        let Some(eq_band) = EqBand::from_index(band) else {
            return;
        };

        if let Some(engine) = self.engine.clone() {
            match engine.set_eq(deck, eq_band, gain) {
                Ok(()) => self
                    .dispatched
                    .push(EngineCommand::SetEq { deck, band, gain }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            match band {
                0 => slot.eq_low = gain,
                1 => slot.eq_mid = gain,
                _ => slot.eq_high = gain,
            }
        }

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_controls::eq_channel(deck, band), gain);
    }

    /// Kill or release a band of the equaliser of a deck.
    pub(super) fn toggle_eq_kill(&mut self, deck: u32, band: u32) {
        let Some(eq_band) = EqBand::from_index(band) else {
            return;
        };

        let kill = !self.deck(deck).eq_kill[band as usize];

        if let Some(engine) = self.engine.clone() {
            match engine.set_eq_kill(deck, eq_band, kill) {
                Ok(()) => self
                    .dispatched
                    .push(EngineCommand::SetEqKill { deck, band, kill }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.eq_kill[band as usize] = kill;
        }
    }

    /// Set the filter of a deck.
    pub(super) fn set_filter(&mut self, deck: u32, value: f32) {
        let value = value.clamp(-1.0, 1.0);

        if let Some(engine) = self.engine.clone() {
            match engine.set_filter(deck, value) {
                Ok(()) => self
                    .dispatched
                    .push(EngineCommand::SetFilter { deck, value }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.filter = value;
        }

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_controls::filter_channel(deck), value);
    }

    /// Move the crossfader.
    pub(super) fn set_crossfader(&mut self, value: f32) {
        let value = value.clamp(0.0, 1.0);

        if let Some(engine) = self.engine.clone() {
            engine.set_crossfader(value);
            self.dispatched.push(EngineCommand::SetCrossfader { value });
        }

        self.mixer.crossfader = value;

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(macro_controls::CHANNEL_CROSSFADER, value);
    }

    /// Set the master gain.
    pub(super) fn set_master_gain(&mut self, value: f32) {
        let value = value.clamp(0.0, 1.0);

        if let Some(engine) = self.engine.clone() {
            engine.set_master_gain(value);
            self.dispatched.push(EngineCommand::SetMasterGain { value });
        }

        self.mixer.master_gain = value;
    }

    /// Engage or release the panic mute.
    pub(super) fn toggle_panic_mute(&mut self) {
        let muted = !self.mixer.panic_mute;

        if let Some(engine) = self.engine.clone() {
            engine.set_panic_mute(muted);
            self.dispatched.push(EngineCommand::SetPanicMute { muted });
        }

        self.mixer.panic_mute = muted;
    }

    /// Switch the cue source of a deck (AUDIO-009).
    ///
    /// A cued deck feeds the cue bus with its signal from before the
    /// channel fader, so the DJ hears the deck in the headphones while
    /// the room hears nothing.
    pub(super) fn toggle_deck_cue(&mut self, index: usize) {
        let Some(deck) = self.deck_at(index) else {
            return;
        };

        let enabled = !deck.cue_enabled;
        let deck_number = index as u32;

        if let Some(engine) = self.engine.clone() {
            match engine.set_deck_cue(deck_number, enabled) {
                Ok(()) => self.dispatched.push(EngineCommand::SetDeckCue {
                    deck: deck_number,
                    enabled,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck_number)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck_number) {
            slot.cue_enabled = enabled;
        }
    }

    /// Release the cue source of a deck.
    ///
    /// The function answers whether the deck is no longer cued.  It
    /// answers "no" when the engine refused: the interface then keeps
    /// saying that the deck is cued, because the engine still feeds the
    /// cue bus.
    fn release_deck_cue(&mut self, deck: u32) -> bool {
        if !self.deck(deck).cue_enabled {
            return true;
        }

        let Some(engine) = self.engine.clone() else {
            // Without an engine only the state of the interface changes.
            return true;
        };

        match engine.set_deck_cue(deck, false) {
            Ok(()) => {
                self.dispatched.push(EngineCommand::SetDeckCue {
                    deck,
                    enabled: false,
                });
                true
            }
            Err(error) => {
                self.errors
                    .push(format!("Deck {}: {error}", deck_label(deck)));
                false
            }
        }
    }

    /// Set the blend of the cue bus.
    ///
    /// The blend mixes what the headphones carry between the cued decks
    /// and the master output: 0.0 = cue only, 1.0 = master only.
    pub(super) fn set_cue_mix(&mut self, value: f32) {
        let value = value.clamp(0.0, 1.0);

        if let Some(engine) = self.engine.clone() {
            engine.set_cue_mix(value);
            self.dispatched.push(EngineCommand::SetCueMix { value });
        }

        self.mixer.cue_mix = value;
    }

    /// Set the gain of the cue bus.
    ///
    /// The gain scales the cue bus: 0.0 = muted, 1.0 = unity.
    pub(super) fn set_cue_gain(&mut self, value: f32) {
        let value = value.clamp(0.0, MAX_CUE_GAIN);

        if let Some(engine) = self.engine.clone() {
            engine.set_cue_gain(value);
            self.dispatched.push(EngineCommand::SetCueGain { value });
        }

        self.mixer.cue_gain = value;
    }

    /// Put the playback speed of a deck back to 1.00x.
    pub(super) fn reset_tempo(&mut self, index: usize) {
        if self.deck_at(index).is_none() {
            return;
        }

        let deck = index as u32;
        self.set_tempo(deck, 1.0);
        self.notice = Some(format!(
            "The tempo of deck {} is back to 1.00x.",
            deck_label(deck)
        ));
    }

    /// Put the filter of a deck back to the bypass position.
    pub(super) fn reset_filter(&mut self, index: usize) {
        if self.deck_at(index).is_none() {
            return;
        }

        let deck = index as u32;
        self.set_filter(deck, 0.0);
        self.notice = Some(format!(
            "The filter of deck {} is bypassed.",
            deck_label(deck)
        ));
    }

    /// Put the equaliser of a deck back to unity.
    ///
    /// Every band goes back to 1.0 and every killed band is released.
    pub(super) fn reset_deck_eq(&mut self, index: usize) {
        if self.deck_at(index).is_none() {
            return;
        }

        let deck = index as u32;

        for band in 0..3u32 {
            self.set_eq(deck, band, 1.0);
            self.release_eq_kill(deck, band);
        }

        self.notice = Some(format!(
            "The equaliser of deck {} is back to unity.",
            deck_label(deck)
        ));
    }

    /// Release a killed band of the equaliser of a deck.
    fn release_eq_kill(&mut self, deck: u32, band: u32) {
        let Some(eq_band) = EqBand::from_index(band) else {
            return;
        };

        if let Some(engine) = self.engine.clone() {
            match engine.set_eq_kill(deck, eq_band, false) {
                Ok(()) => self.dispatched.push(EngineCommand::SetEqKill {
                    deck,
                    band,
                    kill: false,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.eq_kill[band as usize] = false;
        }
    }

    /// Put the crossfader back to the centre.
    pub(super) fn reset_crossfader(&mut self) {
        self.set_crossfader(0.5);
        self.notice = Some("The crossfader is back in the centre.".to_string());
    }
}
