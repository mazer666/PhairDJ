// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/phrases_tests.rs — the tests of the phrase detection (BPM-004).
//!
//! The tests work on synthetic tracks: a waveform with a known energy
//! profile and a beatgrid with a known tempo.  The energy profile of
//! the test is the classic form of a dance track: a quiet intro, a
//! loud drop, a quiet break, a second drop and a quiet outro.

use super::phrases::{detect_phrases, SectionKind, PHRASE_BARS};
use super::test_support::{classic_profile, deck_with_profile, peaks_of_profile, BPM, RATE};
use super::*;

// ---------------------------------------------------------------------------
// The helpers
// ---------------------------------------------------------------------------

/// The number of phrases the test track holds.
const PHRASES: usize = 5;

/// The phrase strip of a deck with the given profile.
fn phrases_of(profile: &[f32]) -> Vec<PhraseMarker> {
    let deck = deck_with_profile(profile);
    detect_phrases(&deck, RATE)
}

// ---------------------------------------------------------------------------
// The detection
// ---------------------------------------------------------------------------

#[test]
fn a_quiet_intro_a_drop_a_break_a_second_drop_and_a_quiet_outro_are_named() {
    let markers = phrases_of(&classic_profile());

    assert_eq!(markers.len(), PHRASES);

    let kinds: Vec<SectionKind> = markers.iter().map(|marker| marker.kind).collect();

    assert_eq!(
        kinds,
        vec![
            SectionKind::Intro,
            SectionKind::Drop,
            SectionKind::Break,
            SectionKind::Drop,
            SectionKind::Outro,
        ]
    );
}

#[test]
fn the_second_drop_of_a_track_is_numbered() {
    let markers = phrases_of(&classic_profile());

    assert_eq!(markers[0].label, "Intro");
    assert_eq!(markers[1].label, "Drop 1");
    assert_eq!(markers[2].label, "Break");
    assert_eq!(markers[3].label, "Drop 2");
    assert_eq!(markers[4].label, "Outro");
}

#[test]
fn the_detection_is_deterministic() {
    let first = phrases_of(&classic_profile());
    let second = phrases_of(&classic_profile());

    assert_eq!(first, second);
}

#[test]
fn a_section_that_gathers_energy_is_a_build() {
    // The energy rises from the first phrase to the second one.
    let markers = phrases_of(&[0.10, 0.30, 0.90]);

    assert_eq!(markers[1].kind, SectionKind::Build);
    assert_eq!(markers[2].kind, SectionKind::Drop);
}

#[test]
fn a_track_without_a_beatgrid_has_no_phrases() {
    let mut deck = deck_with_profile(&classic_profile());
    deck.first_beat_frame = None;

    assert!(detect_phrases(&deck, RATE).is_empty());
}

#[test]
fn a_track_without_a_waveform_has_no_phrases() {
    let mut deck = deck_with_profile(&classic_profile());
    deck.peaks = None;

    assert!(detect_phrases(&deck, RATE).is_empty());
}

#[test]
fn a_track_without_a_tempo_has_no_phrases() {
    let mut deck = deck_with_profile(&classic_profile());
    deck.bpm = 0.0;

    assert!(detect_phrases(&deck, RATE).is_empty());
}

#[test]
fn a_silent_track_has_no_phrases() {
    assert!(phrases_of(&[0.0, 0.0, 0.0]).is_empty());
}

// ---------------------------------------------------------------------------
// The place of the markers
// ---------------------------------------------------------------------------

#[test]
fn every_marker_stands_on_a_downbeat_of_the_beatgrid() {
    let markers = phrases_of(&classic_profile());
    let beat_seconds = 60.0 / BPM as f64;

    for marker in &markers {
        let beats = marker.start_seconds as f64 / beat_seconds;
        let beats_on_the_grid = beats / PHRASE_BARS as f64;

        assert!(
            (beats_on_the_grid - beats_on_the_grid.round()).abs() < 1e-4,
            "the marker at {} does not stand on a phrase boundary",
            marker.start_seconds
        );

        // The marker stands on a bar line, not only on a beat.
        assert!((beats - beats.round()).abs() < 1e-4, "{marker:?}");
    }
}

#[test]
fn every_marker_stays_inside_the_track() {
    let deck = deck_with_profile(&classic_profile());
    let markers = detect_phrases(&deck, RATE);
    let total_seconds = deck.total_frames as f32 / RATE as f32;

    for marker in &markers {
        assert!(marker.start_seconds >= 0.0, "{marker:?}");
        assert!(marker.start_seconds < total_seconds, "{marker:?}");
        assert!(marker.start_frame <= deck.total_frames, "{marker:?}");
        assert!(marker.end_seconds <= total_seconds, "{marker:?}");
        assert!(marker.end_seconds > marker.start_seconds, "{marker:?}");
    }
}

#[test]
fn the_markers_are_never_empty_and_never_not_a_number() {
    for marker in phrases_of(&classic_profile()) {
        assert!(!marker.label.is_empty());
        assert!(marker.start_seconds.is_finite());
        assert!(marker.end_seconds.is_finite());
        assert!(marker.confidence.is_finite());
        assert!((0.0..=1.0).contains(&marker.confidence));
    }
}

// ---------------------------------------------------------------------------
// The jump
// ---------------------------------------------------------------------------

#[test]
fn a_jump_to_a_phrase_lands_on_the_exact_frame_of_the_phrase() {
    let mut state = DjState::without_engine();

    let deck = deck_with_profile(&classic_profile());
    let markers = detect_phrases(&deck, RATE);

    {
        let slot = state.deck_mut(DECK_A).unwrap();
        slot.bpm = deck.bpm;
        slot.first_beat_frame = deck.first_beat_frame;
        slot.sample_rate = deck.sample_rate;
        slot.total_frames = deck.total_frames;
        slot.peaks = deck.peaks.clone();
    }

    phrases::refresh_phrases(&mut state, DECK_A);

    let _ = update(
        &mut state,
        DjMessage::JumpToPhrase {
            deck: DECK_A,
            phrase: 3,
        },
    );

    let expected = markers[3].start_frame;
    assert_eq!(state.deck(DECK_A).position_frames, expected);
}

#[test]
fn a_jump_to_a_phrase_that_does_not_exist_leaves_the_deck_alone() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::JumpToPhrase {
            deck: DECK_A,
            phrase: 7,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, 0);
    assert!(state.last_notice().is_some());
}

#[test]
fn a_phrase_jump_steps_over_a_whole_phrase() {
    let mut state = DjState::without_engine();

    let deck = deck_with_profile(&classic_profile());
    let markers = detect_phrases(&deck, RATE);

    {
        let slot = state.deck_mut(DECK_A).unwrap();
        slot.bpm = deck.bpm;
        slot.first_beat_frame = deck.first_beat_frame;
        slot.sample_rate = deck.sample_rate;
        slot.total_frames = deck.total_frames;
        slot.peaks = deck.peaks.clone();
        slot.position_frames = markers[0].start_frame;
    }

    let _ = update(
        &mut state,
        DjMessage::PhraseJump {
            deck: DECK_A,
            bars: PHRASE_BARS as i32,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, markers[1].start_frame);
}

#[test]
fn a_phrase_jump_without_a_tempo_says_so() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::PhraseJump {
            deck: DECK_A,
            bars: PHRASE_BARS as i32,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, 0);
    assert!(state.last_notice().unwrap().contains("tempo"));
}

#[test]
fn a_track_without_a_beatgrid_yields_an_empty_phrase_strip_without_panicking() {
    let mut state = DjState::without_engine();

    {
        let slot = state.deck_mut(DECK_A).unwrap();
        slot.bpm = BPM;
        slot.first_beat_frame = None;
        slot.sample_rate = RATE;
        slot.total_frames = 441_000;
        slot.peaks = Some(peaks_of_profile(&classic_profile()));
    }

    phrases::refresh_phrases(&mut state, DECK_A);

    assert!(state.phrases(DECK_A).is_empty());

    let _ = update(
        &mut state,
        DjMessage::JumpToPhrase {
            deck: DECK_A,
            phrase: 0,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, 0);
}

// ---------------------------------------------------------------------------
// The jump to the next drop
// ---------------------------------------------------------------------------

/// The phrases of a deck: a verse, a drop and a second drop.
fn drops() -> Vec<PhraseMarker> {
    vec![
        PhraseMarker {
            kind: SectionKind::Verse,
            label: "Verse".to_string(),
            start_seconds: 0.0,
            end_seconds: 8.0,
            start_frame: 0,
            confidence: 0.5,
        },
        PhraseMarker {
            kind: SectionKind::Drop,
            label: "Drop 1".to_string(),
            start_seconds: 8.0,
            end_seconds: 16.0,
            start_frame: 352_800,
            confidence: 0.9,
        },
        PhraseMarker {
            kind: SectionKind::Drop,
            label: "Drop 2".to_string(),
            start_seconds: 16.0,
            end_seconds: 24.0,
            start_frame: 705_600,
            confidence: 0.9,
        },
    ]
}

/// Put the phrases on deck A.
///
/// The deck gets a length as well: the playhead never leaves the track.
fn set_drops(state: &mut DjState) {
    *state
        .phrase_slot_mut(DECK_A)
        .expect("the phrases of deck A") = drops();
    state.deck_mut(DECK_A).unwrap().total_frames = 1_000_000;
}

#[test]
fn the_jump_to_the_next_drop_lands_on_the_downbeat_of_the_drop() {
    let mut state = DjState::without_engine();
    set_drops(&mut state);
    state.deck_mut(DECK_A).unwrap().position_frames = 1_000;

    let _ = update(&mut state, DjMessage::JumpToNextDrop { deck: DECK_A });

    assert_eq!(state.deck(DECK_A).position_frames, 352_800);
    assert!(state.last_notice().unwrap().contains("Drop 1"));
}

#[test]
fn the_jump_to_the_next_drop_skips_the_drop_the_playhead_is_in() {
    let mut state = DjState::without_engine();
    set_drops(&mut state);
    state.deck_mut(DECK_A).unwrap().position_frames = 400_000;

    let _ = update(&mut state, DjMessage::JumpToNextDrop { deck: DECK_A });

    assert_eq!(state.deck(DECK_A).position_frames, 705_600);
    assert!(state.last_notice().unwrap().contains("Drop 2"));
}

#[test]
fn a_track_without_a_drop_ahead_leaves_the_playhead_alone() {
    let mut state = DjState::without_engine();
    set_drops(&mut state);
    state.deck_mut(DECK_A).unwrap().position_frames = 705_600;

    let _ = update(&mut state, DjMessage::JumpToNextDrop { deck: DECK_A });

    assert_eq!(state.deck(DECK_A).position_frames, 705_600);
    assert!(state.last_notice().unwrap().contains("no drop"));
}

#[test]
fn a_track_without_phrases_has_no_drop_to_jump_to() {
    let mut state = DjState::without_engine();

    assert!(state.next_drop(DECK_A).is_none());

    let _ = update(&mut state, DjMessage::JumpToNextDrop { deck: DECK_A });

    assert_eq!(state.deck(DECK_A).position_frames, 0);
}
