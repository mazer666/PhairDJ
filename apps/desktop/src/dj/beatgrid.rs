// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/beatgrid.rs — the beatgrid of a deck.
//!
//! Three things happen here:
//!
//!   * a track that is loaded gets the beatgrid it already has in the
//!     library; a track without one is analysed in the background;
//!   * the result of an analysis fills the deck and is stored in the
//!     library;
//!   * the user corrects the tempo of a deck by hand; the value is
//!     stored as a manual override and wins over the detected one
//!     (BPM-003).
//!
//! The analysis reads the musical key of the file as well.  The key
//! belongs to the track, not to the deck: it is written onto the deck
//! that still holds the track and into the library, where the badge of
//! the Camelot wheel and the harmonic filter read it.
//!
//! The analysis runs on a worker thread; the window never waits for it.

use std::path::{Path, PathBuf};

use iced::Task;
use phairdj_core::TrackId;
use phairdj_library::{BeatgridRecord, Library};

use crate::analysis::{self, TempoOutcome};

use super::background_messages::BackgroundMessage;
use super::{auto_gain, deck_label, DjMessage, DjState, LoadedTrack, LoudnessMeasurement};

/// The factor of the halved tempo.
const HALF: f32 = 0.5;

/// The factor of the doubled tempo.
const DOUBLE: f32 = 2.0;

/// The jumps the studio offers, in beats.
///
/// A jump moves the playhead of a deck by a whole number of beats of
/// the beatgrid of the track (DECK-002, BPM-007).
pub const BEAT_JUMP_BEATS: [i32; 4] = [-4, -1, 1, 4];

/// Prepare the beatgrid of a track that was loaded onto a deck.
///
/// The stored grid is used when it still belongs to the file on the
/// deck.  Otherwise the file is analysed in the background and the
/// result arrives later as `DjMessage::AnalysisReady`.
pub(super) fn prepare_beatgrid(
    state: &mut DjState,
    deck: u32,
    track: &LoadedTrack,
) -> Task<DjMessage> {
    let Some(track_id) = track.track_id else {
        // A track without an identifier has no row in the library and
        // therefore no beatgrid to read.
        return Task::none();
    };

    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return Task::none();
    };

    let library = match Library::open(&library_path) {
        Ok(library) => library,
        Err(error) => {
            state
                .errors
                .push(format!("The library could not be opened ({error})."));
            return Task::none();
        }
    };

    let stored = match library.get_beatgrid(track_id) {
        Ok(stored) => stored,
        Err(error) => {
            state
                .errors
                .push(format!("The beatgrid could not be read ({error})."));
            return Task::none();
        }
    };

    let Some(record) = stored else {
        return start_analysis(deck, track_id, track.path.clone());
    };

    if is_stale(&record, track) {
        // The file changed since the grid was computed: the stored grid
        // belongs to another version of the file and is dropped.
        if let Some(hash) = track.content_hash.as_deref() {
            if let Err(error) = library.invalidate_stale_beatgrid(track_id, hash) {
                state.errors.push(format!(
                    "The stale beatgrid could not be dropped ({error})."
                ));
            }
        }
        return start_analysis(deck, track_id, track.path.clone());
    }

    apply_beatgrid(state, deck, &record);
    Task::none()
}

/// True when the stored grid belongs to another version of the file.
///
/// A track without a content hash cannot be compared; its grid is kept.
fn is_stale(record: &BeatgridRecord, track: &LoadedTrack) -> bool {
    match (track.content_hash.as_deref(), record.content_hash.as_str()) {
        (Some(hash), stored) if !stored.is_empty() => hash != stored,
        _ => false,
    }
}

/// Show a stored beatgrid on a deck.
fn apply_beatgrid(state: &mut DjState, deck: u32, record: &BeatgridRecord) {
    if let Some(slot) = state.deck_mut(deck) {
        slot.bpm = record.bpm;
        slot.first_beat_frame = Some(record.first_beat_frame);
        slot.sample_rate = record.sample_rate;
        slot.beatgrid_reliable = record.reliable;
    }

    // A new tempo changes the delay of the echo of the deck.
    state.resync_echo_delay(deck);

    // The phrases of the track stand on the grid; a new grid moves
    // them (BPM-004).
    super::phrases::refresh_phrases(state, deck);

    // A deck that is locked onto this one follows the new tempo.
    state.refresh_sync_locks();
}

/// Analyse a file in the background.
///
/// The analysis reads the tempo of the file and, when the engine can find
/// one, its musical key.
fn start_analysis(deck: u32, track_id: TrackId, path: PathBuf) -> Task<DjMessage> {
    analysis::analysis_task(path.clone()).map(move |result| {
        let (tempo, key) = match result {
            Ok(output) => (Ok(output.analysis), output.key),
            Err(error) => (Err(error), None),
        };

        DjMessage::Background(BackgroundMessage::AnalysisReady {
            deck,
            track_id,
            path: path.clone(),
            result: tempo,
            key,
        })
    })
}

/// Fill a deck with the result of an analysis.
///
/// The grid is stored in the library first; the deck is only filled when
/// it still holds the analysed track.  An analysis that finishes after
/// another track was loaded changes nothing.
pub(super) fn apply_analysis(
    state: &mut DjState,
    deck: u32,
    track_id: TrackId,
    path: PathBuf,
    result: TempoOutcome,
    key: Option<String>,
) {
    match result {
        Ok(analysis) => {
            let stored = match state.library_path().map(Path::to_path_buf) {
                Some(library_path) => {
                    analysis::persist_beatgrid(&library_path, track_id, &analysis)
                }
                // Without a database there is nothing to store; the deck
                // still shows what the analysis found.
                None => Ok(true),
            };

            match stored {
                Ok(true) => fill_deck(state, deck, track_id, &path, &analysis, key.as_deref()),
                // A grid the user stated by hand wins over the detected
                // one; the deck keeps the manual value.
                Ok(false) => {}
                Err(error) => state.errors.push(format!(
                    "The beatgrid of the track could not be stored ({error})."
                )),
            }
        }
        Err(error) => {
            if let Some(library_path) = state.library_path().map(Path::to_path_buf) {
                if let Err(failure) = analysis::persist_failure(&library_path, track_id, &error) {
                    state.errors.push(format!(
                        "The reason of the failure could not be stored ({failure})."
                    ));
                }
            }
            state
                .errors
                .push(format!("The track could not be analysed ({error})."));
        }
    }
}

/// Write the result of an analysis onto the deck.
///
/// The deck is only changed when it still holds the analysed track.
fn fill_deck(
    state: &mut DjState,
    deck: u32,
    track_id: TrackId,
    path: &Path,
    analysis: &phairdj_audio::TrackAnalysis,
    key: Option<&str>,
) {
    let filled = match state.deck_mut(deck) {
        Some(slot) => {
            if slot.track_id != Some(track_id) || slot.path.as_deref() != Some(path) {
                false
            } else {
                slot.bpm = analysis.bpm;
                slot.first_beat_frame = Some(analysis.first_beat_frame);
                slot.sample_rate = analysis.sample_rate;
                slot.beatgrid_reliable = analysis.reliable;
                // The loudness of the track: the auto gain matches it to
                // the target loudness of the user.
                slot.loudness = LoudnessMeasurement::new(
                    analysis.integrated_lufs,
                    analysis.peak_dbfs,
                    analysis.true_peak_dbfs,
                );
                // The key of the track is the reference of the harmonic
                // filter of the library (DECK-005).
                if let Some(key) = key {
                    slot.key = Some(key.to_string());
                }
                true
            }
        }
        None => false,
    };

    if filled {
        // A new tempo changes the delay of the echo of the deck.
        state.resync_echo_delay(deck);

        // The phrases of the track stand on the grid; a new grid moves
        // them (BPM-004).
        super::phrases::refresh_phrases(state, deck);

        // The track was measured just now: the auto gain can match it
        // to the target loudness of the user.
        if state.auto_gain.enabled {
            auto_gain::apply_auto_gain(state, deck);
        }

        // A deck that is locked onto this one follows the new tempo.
        state.refresh_sync_locks();
    }
}

/// Change the tempo of a deck by a factor.
///
/// The new value is stored as a manual beatgrid override: it survives a
/// restart and wins over the detected tempo (BPM-003).
pub(super) fn scale_bpm(state: &mut DjState, deck: u32, factor: f32) {
    let (bpm, track_id, first_beat_frame, sample_rate) = match state.deck_at(deck as usize) {
        Some(slot) => (
            slot.bpm,
            slot.track_id,
            slot.first_beat_frame.unwrap_or(0),
            slot.sample_rate,
        ),
        None => return,
    };

    if bpm <= 0.0 {
        state.notice = Some(format!(
            "The tempo of deck {} is unknown.",
            deck_label(deck)
        ));
        return;
    }

    let new_bpm = bpm * factor;

    // The grid refers to the sample rate of the file; without a known
    // rate the rate of the engine is the best guess available.
    let grid_rate = if sample_rate > 0 {
        sample_rate
    } else {
        state.sample_rate()
    };

    if let (Some(track_id), Some(library_path)) =
        (track_id, state.library_path().map(Path::to_path_buf))
    {
        let stored = Library::open(&library_path).and_then(|library| {
            library.set_manual_beatgrid_override(track_id, new_bpm, first_beat_frame, grid_rate)
        });

        if let Err(error) = stored {
            state.errors.push(format!(
                "The manual tempo of deck {} could not be stored ({error}).",
                deck_label(deck)
            ));
        }
    }

    if let Some(slot) = state.deck_mut(deck) {
        slot.bpm = new_bpm;
    }

    // A new tempo changes the delay of the echo of the deck.
    state.resync_echo_delay(deck);

    // A deck that is locked onto this one follows the new tempo.
    state.refresh_sync_locks();

    state.notice = Some(format!(
        "The tempo of deck {} is now {:.1} BPM.",
        deck_label(deck),
        new_bpm
    ));
}

/// Halve the tempo of a deck.
pub(super) fn halve_bpm(state: &mut DjState, deck: u32) {
    scale_bpm(state, deck, HALF);
}

/// Double the tempo of a deck.
pub(super) fn double_bpm(state: &mut DjState, deck: u32) {
    scale_bpm(state, deck, DOUBLE);
}

// ---------------------------------------------------------------------------
// Phase
// ---------------------------------------------------------------------------

/// The frame a deck has to play at to stand in the same phase of the
/// beat as the other deck (AC-M4-09, BPM-007).
///
/// The phase of a deck is the place of its playhead inside the beat it
/// is playing, counted in beats: 0.0 is a beat of the grid, 0.5 is half
/// a beat later.  The phase of the deck is compared with the phase of
/// the other deck; the difference is wrapped into the shortest way
/// round, so the deck never moves more than half a beat.
///
/// The positions and the first beats are counted in the frames of the
/// sample rate that is given with them.  The result is the frame of the
/// deck, clamped to the track: it never points behind the start and
/// never behind the end of it.
///
/// The function is pure: it reads the two beatgrids and returns a
/// number.  Everything the studio does with it happens outside.
// The nine parameters are the two beatgrids and the length of the
// track; a struct would only hide the same numbers behind a name.
#[allow(clippy::too_many_arguments)]
pub(super) fn phase_aligned_frame(
    deck_pos: u64,
    deck_first_beat: u64,
    deck_bpm: f32,
    deck_sr: u32,
    other_pos: u64,
    other_first_beat: u64,
    other_bpm: f32,
    other_sr: u32,
    total_frames: u64,
) -> u64 {
    let last_frame = total_frames.saturating_sub(1);

    if deck_bpm <= 0.0 || other_bpm <= 0.0 || deck_sr == 0 || other_sr == 0 || total_frames == 0 {
        // Without a grid on both sides there is no phase to align.
        return deck_pos.min(last_frame);
    }

    let deck_phase = beat_phase(deck_pos, deck_first_beat, deck_bpm, deck_sr);
    let other_phase = beat_phase(other_pos, other_first_beat, other_bpm, other_sr);

    // The shortest way round the circle of a beat.
    let mut delta_beats = other_phase - deck_phase;
    if delta_beats >= 0.5 {
        delta_beats -= 1.0;
    } else if delta_beats < -0.5 {
        delta_beats += 1.0;
    }

    // The length of one beat of the grid of the deck, in its frames.
    let beat_frames = 60.0 / deck_bpm as f64 * deck_sr as f64;
    let delta_frames = (delta_beats * beat_frames).round() as i64;

    let target = deck_pos as i64 + delta_frames;
    target.clamp(0, last_frame as i64) as u64
}

/// The place of a playhead inside the beat it plays, counted in beats.
///
/// The value lies in [0.0, 1.0): 0.0 is a beat of the grid, 0.25 is a
/// quarter of a beat later.  A playhead before the first beat of the
/// grid counts as a phase behind it.
fn beat_phase(pos: u64, first_beat: u64, bpm: f32, sample_rate: u32) -> f64 {
    if bpm <= 0.0 || sample_rate == 0 {
        return 0.0;
    }

    let seconds = pos as f64 / sample_rate as f64;
    let first_seconds = first_beat as f64 / sample_rate as f64;
    let beats = (seconds - first_seconds) * bpm as f64 / 60.0;

    beats - beats.floor()
}

/// Put the beatgrids of the two decks on top of each other.
///
/// The sync sets the tempo of a deck; this function puts the two grids
/// on the same beat.  A deck without a known beatgrid is left alone:
/// there is nothing to align it to.
///
/// The answer tells whether the deck was moved.
pub(super) fn sync_phase(state: &mut DjState, index: usize) -> bool {
    let other_index = match index {
        0 => 1,
        1 => 0,
        _ => return false,
    };

    let Some(deck) = state.deck_at(index) else {
        return false;
    };

    let Some(other) = state.deck_at(other_index) else {
        return false;
    };

    let (Some(deck_first_beat), Some(other_first_beat)) =
        (deck.first_beat_frame, other.first_beat_frame)
    else {
        return false;
    };

    let engine_rate = state.sample_rate();

    // The beatgrid of a file can live in another sample rate than the
    // engine; the phase of a deck is only comparable when both sides
    // count in the same rate, so the playheads are counted in the rate
    // of their own grid before they are compared.
    let deck_rate = if deck.sample_rate > 0 {
        deck.sample_rate
    } else {
        engine_rate
    };

    let other_rate = if other.sample_rate > 0 {
        other.sample_rate
    } else {
        engine_rate
    };

    let deck_pos = to_rate(deck.position_frames, engine_rate, deck_rate);
    let other_pos = to_rate(other.position_frames, engine_rate, other_rate);
    let total_frames = to_rate(deck.total_frames, engine_rate, deck_rate);

    let target = phase_aligned_frame(
        deck_pos,
        deck_first_beat,
        deck.bpm,
        deck_rate,
        other_pos,
        other_first_beat,
        other.bpm,
        other_rate,
        total_frames,
    );

    if target == deck_pos {
        return false;
    }

    let target = to_rate(target, deck_rate, engine_rate);
    state.seek(index as u32, target);

    true
}

/// The same number of frames, counted in another sample rate.
pub(super) fn to_rate(frames: u64, from_rate: u32, to_rate: u32) -> u64 {
    if from_rate == 0 || to_rate == 0 || from_rate == to_rate {
        return frames;
    }

    (frames as u128 * to_rate as u128 / from_rate as u128) as u64
}

// ---------------------------------------------------------------------------
// Beat jump
// ---------------------------------------------------------------------------

/// Move a deck by a whole number of beats (DECK-002, BPM-007).
///
/// The jump uses the beatgrid of the deck: one step is the duration of
/// one beat of the grid, so the deck lands exactly on a beat of the
/// grid.  Without a known tempo the deck cannot be moved by beats; the
/// studio says so and leaves the playhead alone.
pub(super) fn beat_jump(state: &mut DjState, deck: usize, beats: i32) {
    let deck_number = deck as u32;

    let Some(slot) = state.deck_at(deck) else {
        return;
    };

    if !BEAT_JUMP_BEATS.contains(&beats) {
        state.errors.push(format!(
            "Deck {}: a jump of {beats} beats is not one of the jumps of the studio.",
            deck_label(deck_number)
        ));
        return;
    }

    if slot.bpm <= 0.0 {
        state.notice = Some(format!(
            "The tempo of deck {} is unknown.",
            deck_label(deck_number)
        ));
        return;
    }

    // The length of one beat of the grid, in the frames of the engine.
    let beat_frames = 60.0 / slot.bpm as f64 * state.sample_rate() as f64;
    let step_frames = (beats as f64 * beat_frames).round() as i64;

    let last_frame = slot.total_frames.saturating_sub(1);
    let target = (slot.position_frames as i64 + step_frames).clamp(0, last_frame as i64) as u64;

    state.seek(deck_number, target);

    state.notice = Some(format!(
        "Deck {} jumped {beats:+} beats.",
        deck_label(deck_number)
    ));
}
