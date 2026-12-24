// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/phrases.rs — the musical phrases of a track (BPM-004).
//!
//! The studio does not guess the form of a track: it measures the
//! energy of the material between two phrase boundaries and names the
//! section from that energy.  The measurement is local and
//! deterministic — the same file and the same beatgrid always give the
//! same sections, and nothing leaves the machine.
//!
//! The rules of the naming:
//!
//!   * the first quiet section is the **Intro**;
//!   * the loudest section is the **Drop**;
//!   * the quiet section behind a Drop is the **Break**;
//!   * a section that is louder than the one before it builds up
//!     (**Build**);
//!   * the last quiet section is the **Outro**;
//!   * everything else is a **Verse**.
//!
//! The boundaries are bar lines: a phrase lasts eight bars of four
//! beats, so every marker stands on a downbeat of the beatgrid of the
//! track and a jump to it is sample accurate.

use phairdj_audio::WaveformPeaks;

use super::types::DeckState;
use super::{deck_label, DjState};

/// The kind of a section of a track.
///
/// The vocabulary of the sections belongs to the library: the kind of a
/// section is stored with the track and read back from there, so there
/// is one name for it in the whole application.
pub use phairdj_library::SectionKind;

// ---------------------------------------------------------------------------
// The shape of a phrase
// ---------------------------------------------------------------------------

/// The beats of a bar.
///
/// PhairDJ reads the beatgrid in 4/4; the bar line is every fourth
/// beat of the grid.
pub const BEATS_PER_BAR: u32 = 4;

/// The bars of a phrase.
///
/// Eight bars is the length of a phrase in most of the music a DJ
/// plays; sixteen bars are two of them.
pub const PHRASE_BARS: u32 = 8;

/// The beats of a phrase: eight bars of four beats.
pub const PHRASE_BEATS: u32 = BEATS_PER_BAR * PHRASE_BARS;

/// A marker of a musical phrase.
#[derive(Debug, Clone, PartialEq)]
pub struct PhraseMarker {
    /// The kind of the section.
    pub kind: SectionKind,
    /// The name shown on the pill of the section.
    ///
    /// A kind that occurs more than once is numbered: the second drop
    /// of a track is called "Drop 2".
    pub label: String,
    /// The start of the phrase in seconds.
    pub start_seconds: f32,
    /// The end of the phrase in seconds.
    pub end_seconds: f32,
    /// The start of the phrase in the frames of the engine.
    ///
    /// The frame stands exactly on the downbeat of the phrase, so a
    /// jump to it is sample accurate.
    pub start_frame: u64,
    /// How certain the naming is, between 0.0 and 1.0.
    ///
    /// The value says how far the energy of the section is from the
    /// threshold that gave it its name.
    pub confidence: f32,
}

// ---------------------------------------------------------------------------
// The thresholds of the detection
// ---------------------------------------------------------------------------

/// The share of the loudest section below which a section is quiet.
const QUIET_FRACTION: f64 = 0.35;

/// The share of the loudest section below which a section behind a drop
/// is a break.
const BREAK_FRACTION: f64 = 0.50;

/// The share of the loudest section from which a section is a drop.
const DROP_FRACTION: f64 = 0.85;

/// The factor a section has to be louder than the one before it to be a
/// build.
const BUILD_RISE: f64 = 1.15;

/// The lowest confidence a marker may have.
const MIN_CONFIDENCE: f32 = 0.05;

/// The confidence a marker gets without a clear margin.
const BASE_CONFIDENCE: f32 = 0.60;

/// The share of the confidence a perfect match adds.
const CONFIDENCE_RANGE: f32 = 0.40;

// ---------------------------------------------------------------------------
// The detection
// ---------------------------------------------------------------------------

/// The phrases of the track on a deck.
///
/// A deck without a beatgrid or without a waveform has no phrases: the
/// function returns an empty list instead of guessing.
pub fn detect_phrases(deck: &DeckState, engine_sample_rate: u32) -> Vec<PhraseMarker> {
    // Without a grid there is no bar line to stand on.
    let Some(first_beat_frame) = deck.first_beat_frame else {
        return Vec::new();
    };

    let bpm = deck.bpm;
    if bpm <= 0.0 || !bpm.is_finite() || engine_sample_rate == 0 {
        return Vec::new();
    }

    let Some(peaks) = deck.peaks.as_ref() else {
        return Vec::new();
    };

    let grid_rate = if deck.sample_rate > 0 {
        deck.sample_rate
    } else {
        engine_sample_rate
    };

    let total_seconds = deck.total_frames as f64 / engine_sample_rate as f64;
    if total_seconds <= 0.0 || !total_seconds.is_finite() {
        return Vec::new();
    }

    let beat_seconds = 60.0 / bpm as f64;
    let phrase_seconds = PHRASE_BEATS as f64 * beat_seconds;
    if !phrase_seconds.is_finite() || phrase_seconds <= 0.0 {
        return Vec::new();
    }

    let first_beat_seconds = first_beat_frame as f64 / grid_rate as f64;

    // The boundaries of the phrases: one every eight bars, counted
    // from the first beat of the grid.
    let mut starts: Vec<f64> = Vec::new();
    let mut boundary = first_beat_seconds;
    while boundary < total_seconds && boundary.is_finite() {
        starts.push(boundary);
        boundary += phrase_seconds;
    }

    if starts.is_empty() {
        return Vec::new();
    }

    let energies = section_energies(peaks, &starts, total_seconds);
    let loudest = energies.iter().copied().fold(0.0_f64, f64::max);
    if !loudest.is_finite() || loudest <= 0.0 {
        // A silent file has no form to name.
        return Vec::new();
    }

    let kinds = classify(&energies, loudest);
    let mut markers: Vec<PhraseMarker> = Vec::with_capacity(starts.len());

    for (index, start) in starts.iter().enumerate() {
        let end = starts
            .get(index + 1)
            .copied()
            .unwrap_or(total_seconds)
            .min(total_seconds);

        let kind = kinds[index];
        let relative = energies[index] / loudest;
        let previous = if index > 0 {
            Some(energies[index - 1])
        } else {
            None
        };

        let start_frame =
            ((*start * engine_sample_rate as f64).round() as u64).min(deck.total_frames);

        markers.push(PhraseMarker {
            kind,
            label: String::new(),
            start_seconds: *start as f32,
            end_seconds: end as f32,
            start_frame,
            confidence: confidence_of(kind, relative, previous),
        });
    }

    label_markers(&mut markers);

    markers
}

/// The energy of every section of the track.
///
/// The energy of a section is the mean amplitude of the peaks of the
/// waveform that lie inside it.
fn section_energies(peaks: &WaveformPeaks, starts: &[f64], total_seconds: f64) -> Vec<f64> {
    let bins = peaks.peaks_min.len().min(peaks.peaks_max.len());
    let mut energies = vec![0.0_f64; starts.len()];

    if bins == 0 {
        return energies;
    }

    for (index, start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).copied().unwrap_or(total_seconds);

        let first_bin =
            (((start / total_seconds) * bins as f64).floor().max(0.0) as usize).min(bins);
        let last_bin = ((((end / total_seconds) * bins as f64).ceil().max(0.0) as usize).min(bins))
            .max(first_bin);

        let mut sum = 0.0_f64;
        let mut count = 0_u32;

        for bin in first_bin..last_bin {
            let amplitude =
                ((peaks.peaks_max[bin] - peaks.peaks_min[bin]).abs() / 2.0).clamp(0.0, 1.0) as f64;
            sum += amplitude;
            count += 1;
        }

        energies[index] = if count > 0 { sum / count as f64 } else { 0.0 };
    }

    energies
}

/// The kind of every section of the track.
///
/// The rules are applied in the order of the module documentation; the
/// first rule that matches wins.
fn classify(energies: &[f64], loudest: f64) -> Vec<SectionKind> {
    let mut kinds: Vec<SectionKind> = Vec::with_capacity(energies.len());

    for (index, energy) in energies.iter().enumerate() {
        let relative = energy / loudest;
        let is_first = index == 0;
        let is_last = index + 1 == energies.len();
        let previous_kind = kinds.last().copied();
        let previous_energy = if index > 0 { energies[index - 1] } else { 0.0 };

        let kind = if is_first && relative <= QUIET_FRACTION {
            SectionKind::Intro
        } else if is_last && relative <= QUIET_FRACTION {
            SectionKind::Outro
        } else if relative >= DROP_FRACTION {
            SectionKind::Drop
        } else if previous_kind == Some(SectionKind::Drop) && relative <= BREAK_FRACTION {
            SectionKind::Break
        } else if index > 0 && previous_energy > 0.0 && *energy > previous_energy * BUILD_RISE {
            SectionKind::Build
        } else {
            SectionKind::Verse
        };

        kinds.push(kind);
    }

    kinds
}

/// How certain the naming of a section is.
///
/// The value grows with the distance of the energy of the section from
/// the threshold that gave it its name.
fn confidence_of(kind: SectionKind, relative: f64, previous: Option<f64>) -> f32 {
    let margin = match kind {
        SectionKind::Drop => (relative - DROP_FRACTION) / (1.0 - DROP_FRACTION),
        SectionKind::Intro | SectionKind::Outro => (QUIET_FRACTION - relative) / QUIET_FRACTION,
        SectionKind::Break => (BREAK_FRACTION - relative) / BREAK_FRACTION,
        SectionKind::Build => match previous {
            Some(previous) if previous > 0.0 => {
                (relative / previous - BUILD_RISE) / (1.0 - BUILD_RISE)
            }
            _ => 0.0,
        },
        SectionKind::Verse => 0.0,
    };

    let margin = margin.clamp(0.0, 1.0) as f32;
    let confidence = BASE_CONFIDENCE + CONFIDENCE_RANGE * margin;

    if confidence.is_finite() {
        confidence.clamp(MIN_CONFIDENCE, 1.0)
    } else {
        BASE_CONFIDENCE
    }
}

/// The names of the markers.
///
/// A kind that occurs more than once is numbered, so the second drop of
/// a track is called "Drop 2" and the second verse "Verse 2".
fn label_markers(markers: &mut [PhraseMarker]) {
    let mut totals: Vec<(SectionKind, u32)> = Vec::new();
    let mut running: Vec<(SectionKind, u32)> = Vec::new();

    for marker in markers.iter() {
        match totals.iter_mut().find(|(kind, _)| *kind == marker.kind) {
            Some((_, total)) => *total += 1,
            None => totals.push((marker.kind, 1)),
        }
    }

    for marker in markers.iter_mut() {
        let number = match running.iter_mut().find(|(kind, _)| *kind == marker.kind) {
            Some((_, count)) => {
                *count += 1;
                *count
            }
            None => {
                running.push((marker.kind, 1));
                1
            }
        };

        let repeated = totals
            .iter()
            .find(|(kind, _)| *kind == marker.kind)
            .map(|(_, total)| *total > 1)
            .unwrap_or(false);

        marker.label = if repeated {
            format!("{} {}", marker.kind.name(), number)
        } else {
            marker.kind.name().to_string()
        };
    }
}

// ---------------------------------------------------------------------------
// The state of the studio
// ---------------------------------------------------------------------------

/// Read the phrases of a deck again.
///
/// The phrases depend on the beatgrid and on the waveform of the track,
/// so they are read again whenever one of them arrives.
///
/// A deck that can be measured — it has a grid, a tempo and a waveform —
/// writes its phrases into the library, so the next time the track is
/// loaded the pills are there at once (BPM-004.2).  A deck that cannot
/// be measured yet keeps the phrases it has: a half-measured track never
/// overwrites the measurement of the user.
pub(super) fn refresh_phrases(state: &mut DjState, deck: u32) {
    let markers = detect_phrases(state.deck(deck), state.sample_rate());
    let measurable = is_measurable(state.deck(deck));

    if let Some(slot) = state.phrase_slot_mut(deck) {
        *slot = markers;
    }

    if measurable {
        super::phrase_store::persist_phrases(state, deck);
    }
}

/// True when the track of a deck can be measured.
///
/// The measurement needs the grid of the track, its tempo and its
/// waveform: without one of them the sections of the track are unknown,
/// not empty.
fn is_measurable(deck: &DeckState) -> bool {
    deck.first_beat_frame.is_some()
        && deck.bpm > 0.0
        && deck.bpm.is_finite()
        && deck.total_frames > 0
        && deck.peaks.is_some()
}

// ---------------------------------------------------------------------------
// The jumps
// ---------------------------------------------------------------------------

/// The next drop ahead of the playhead of a deck.
///
/// The drop is the section the DJ waits for: the first one that starts
/// behind the playhead.  A deck that is already inside a drop gets the
/// next one, so the jump always moves forward.
pub(super) fn next_drop_ahead<'a>(
    deck: &DeckState,
    phrases: &'a [PhraseMarker],
) -> Option<&'a PhraseMarker> {
    phrases.iter().find(|marker| {
        marker.kind == SectionKind::Drop && marker.start_frame > deck.position_frames
    })
}

/// Move a deck to the next drop of its track.
///
/// The jump lands on the downbeat of the drop, so the deck is exactly
/// on the first beat of the loudest section of the track.  A track
/// without a drop behind the playhead leaves the deck alone and says
/// so.
pub(super) fn jump_to_next_drop(state: &mut DjState, deck: u32) {
    let target = next_drop_ahead(state.deck(deck), state.phrases(deck)).cloned();

    let Some(marker) = target else {
        state.notice = Some(format!(
            "Deck {}: no drop ahead of the playhead.",
            deck_label(deck)
        ));
        return;
    };

    state.seek(deck, marker.start_frame);

    state.notice = Some(format!(
        "Deck {} jumped to {}.",
        deck_label(deck),
        marker.label
    ));
}

/// Move a deck to the phrase with the given number.
///
/// The number counts the phrases of the track from its first one.  A
/// number that the track does not have leaves the deck alone and says
/// so.
pub(super) fn jump_to_phrase(state: &mut DjState, deck: u32, number: u32) {
    let Some(marker) = state.phrases(deck).get(number as usize).cloned() else {
        state.notice = Some(format!(
            "Deck {}: the track has no phrase {}.",
            deck_label(deck),
            number + 1
        ));
        return;
    };

    state.seek(deck, marker.start_frame);

    state.notice = Some(format!(
        "Deck {} jumped to {}.",
        deck_label(deck),
        marker.label
    ));
}

/// Move a deck by a number of bars.
///
/// The jump lands on a downbeat of the beatgrid: it counts the bars
/// from the phrase the deck is playing and steps over them.
pub(super) fn phrase_jump(state: &mut DjState, deck: u32, bars: i32) {
    let (bpm, sample_rate, first_beat_frame, position_frames, total_frames) = {
        let slot = state.deck(deck);
        (
            slot.bpm,
            slot.sample_rate,
            slot.first_beat_frame,
            slot.position_frames,
            slot.total_frames,
        )
    };

    if bpm <= 0.0 {
        state.notice = Some(format!(
            "The tempo of deck {} is unknown.",
            deck_label(deck)
        ));
        return;
    }

    if bars == 0 || bars % PHRASE_BARS as i32 != 0 {
        state.errors.push(format!(
            "Deck {}: a jump of {bars} bars is not a jump by whole phrases.",
            deck_label(deck)
        ));
        return;
    }

    let engine_rate = state.sample_rate();
    let grid_rate = if sample_rate > 0 {
        sample_rate
    } else {
        engine_rate
    };

    let first_beat_seconds = first_beat_frame.unwrap_or(0) as f64 / grid_rate as f64;
    let beat_seconds = 60.0 / bpm as f64;
    let phrase_seconds = PHRASE_BEATS as f64 * beat_seconds;

    let position_seconds = position_frames as f64 / engine_rate as f64;
    let beats = (position_seconds - first_beat_seconds) / beat_seconds;

    if !beats.is_finite() {
        state.notice = Some(format!(
            "Deck {}: the position is not on the beatgrid.",
            deck_label(deck)
        ));
        return;
    }

    // The phrase the deck is playing and the phrase it steps over.
    let phrases = (bars / PHRASE_BARS as i32) as i64;
    let current = (beats / PHRASE_BEATS as f64).floor() as i64;
    let target = current + phrases;

    let target_seconds = first_beat_seconds + target as f64 * phrase_seconds;
    let target_frame = ((target_seconds * engine_rate as f64).round() as u64).min(total_frames);

    state.seek(deck, target_frame);

    state.notice = Some(format!("Deck {} jumped {bars:+} bars.", deck_label(deck)));
}
