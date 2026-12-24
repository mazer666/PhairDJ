// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the audio configuration and of the tempo fader.
//!
//! They cover the three promises the studio makes to the user:
//! the engine runs with the numbers of the settings, the tempo fader
//! covers the range of the pitch fader of the deck, and a deck without
//! separated stems never claims to have them.

use super::*;

use super::types::DEFAULT_PITCH_RANGE_PCT;
use phairdj_audio::EngineConfig;
use phairdj_core::config::Settings;

/// The settings of a test with the given audio values.
fn settings_with(sample_rate: u32, buffer_size: u32, pitch_range_pct: f32) -> Settings {
    let mut settings = Settings::default();
    settings.audio.sample_rate = sample_rate;
    settings.audio.buffer_size = buffer_size;
    settings.audio.pitch_range_pct = pitch_range_pct;
    settings
}

// ---------------------------------------------------------------------------
// The audio configuration
// ---------------------------------------------------------------------------

#[test]
fn the_engine_is_opened_with_the_sample_rate_of_the_settings() {
    let settings = settings_with(48_000, 256, 8.0);

    let audio = audio_configuration(&settings);

    assert_eq!(audio.engine.sample_rate, 48_000);
    assert_eq!(audio.engine.buffer_size, 256);
    assert!(audio.warnings.is_empty(), "{:?}", audio.warnings);
}

#[test]
fn an_unsupported_sample_rate_falls_back_and_is_reported() {
    let settings = settings_with(12_345, 128, 8.0);

    let audio = audio_configuration(&settings);

    assert_eq!(
        audio.engine.sample_rate,
        EngineConfig::default().sample_rate
    );
    assert_eq!(audio.warnings.len(), 1);
    assert!(
        audio.warnings[0].contains("sample rate"),
        "{:?}",
        audio.warnings
    );
}

#[test]
fn an_unsupported_buffer_size_falls_back_and_is_reported() {
    let settings = settings_with(44_100, 42, 8.0);

    let audio = audio_configuration(&settings);

    assert_eq!(
        audio.engine.buffer_size,
        EngineConfig::default().buffer_size
    );
    assert_eq!(audio.warnings.len(), 1);
    assert!(
        audio.warnings[0].contains("buffer size"),
        "{:?}",
        audio.warnings
    );
}

#[test]
fn the_studio_runs_with_the_configuration_of_the_settings() {
    let settings = settings_with(96_000, 512, 8.0);
    let audio = audio_configuration(&settings);

    let state = DjState::with_audio(&audio, settings.audio.pitch_range_pct);

    assert_eq!(state.sample_rate(), 96_000);
    assert_eq!(state.buffer_size(), 512);
}

// ---------------------------------------------------------------------------
// The range of the tempo fader
// ---------------------------------------------------------------------------

#[test]
fn a_deck_starts_with_the_pitch_range_of_the_settings() {
    let settings = settings_with(44_100, 128, 16.0);
    let audio = audio_configuration(&settings);

    let state = DjState::with_audio(&audio, settings.audio.pitch_range_pct);

    assert_eq!(state.deck(DECK_A).pitch_range_pct, 16.0);
    assert_eq!(state.deck(DECK_B).pitch_range_pct, 16.0);
}

#[test]
fn the_default_range_of_the_tempo_fader_is_eight_percent() {
    let state = DjState::without_engine();

    assert_eq!(state.deck(DECK_A).pitch_range_pct, DEFAULT_PITCH_RANGE_PCT);
    let (min, max) = state.deck(DECK_A).fader_bounds();
    assert!((min - 0.92).abs() < 1e-6, "{min}");
    assert!((max - 1.08).abs() < 1e-6, "{max}");
}

#[test]
fn the_tempo_fader_covers_the_range_of_the_deck() {
    let mut state = DjState::without_engine();

    // The four ranges of the cycle and the bounds they give.
    let expected = [
        (4.0, 0.96, 1.04),
        (8.0, 0.92, 1.08),
        (16.0, 0.84, 1.16),
        (50.0, 0.5, 1.5),
    ];

    for (percent, min, max) in expected {
        state.set_pitch_range(DECK_A, percent);
        let (low, high) = state.deck(DECK_A).fader_bounds();
        assert!((low - min).abs() < 1e-6, "{percent}: {low}");
        assert!((high - max).abs() < 1e-6, "{percent}: {high}");
    }
}

#[test]
fn the_range_of_the_tempo_fader_cycles_through_the_four_ranges() {
    let mut state = DjState::without_engine();

    state.set_pitch_range(DECK_A, 4.0);
    assert_eq!(state.deck(DECK_A).pitch_range_pct, 4.0);

    let _ = update(&mut state, DjMessage::CyclePitchRange { deck: DECK_A });
    assert_eq!(state.deck(DECK_A).pitch_range_pct, 8.0);

    let _ = update(&mut state, DjMessage::CyclePitchRange { deck: DECK_A });
    assert_eq!(state.deck(DECK_A).pitch_range_pct, 16.0);

    let _ = update(&mut state, DjMessage::CyclePitchRange { deck: DECK_A });
    assert_eq!(state.deck(DECK_A).pitch_range_pct, 50.0);

    let _ = update(&mut state, DjMessage::CyclePitchRange { deck: DECK_A });
    assert_eq!(state.deck(DECK_A).pitch_range_pct, 4.0);
}

#[test]
fn a_narrower_range_brings_the_playback_speed_back_into_it() {
    let mut state = DjState::without_engine();

    // The wide range reaches the speed.
    state.set_pitch_range(DECK_A, 50.0);
    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 1.40,
        },
    );
    assert!((state.deck(DECK_A).tempo_ratio - 1.40).abs() < 1e-6);

    // The narrow range cannot hold the speed any more.
    let _ = update(&mut state, DjMessage::CyclePitchRange { deck: DECK_A });
    assert_eq!(state.deck(DECK_A).pitch_range_pct, 4.0);
    assert!(
        (state.deck(DECK_A).tempo_ratio - 1.04).abs() < 1e-6,
        "{}",
        state.deck(DECK_A).tempo_ratio
    );
    assert!(!state.deck(DECK_A).is_outside_pitch_range());
}

#[test]
fn a_speed_outside_of_the_range_is_shown_at_the_end_of_the_fader() {
    let mut state = DjState::without_engine();

    state.set_pitch_range(DECK_A, 8.0);
    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 1.20,
        },
    );

    let deck = state.deck(DECK_A);
    assert!(deck.is_outside_pitch_range());
    assert!((deck.fader_position() - 1.08).abs() < 1e-6);
}

#[test]
fn the_range_of_the_fader_stays_inside_the_range_of_the_engine() {
    let mut state = DjState::without_engine();

    state.set_pitch_range(DECK_A, 100.0);
    let (min, max) = state.deck(DECK_A).fader_bounds();

    assert!(min >= TEMPO_MIN, "{min}");
    assert!(max <= TEMPO_MAX, "{max}");
}

// ---------------------------------------------------------------------------
// The stems
// ---------------------------------------------------------------------------

#[test]
fn a_new_deck_has_no_separated_stems() {
    let state = DjState::without_engine();

    assert!(!state.deck(DECK_A).has_stems);
    assert!(!state.deck(DECK_B).has_stems);
}

#[test]
fn loading_a_track_removes_the_stems_of_the_deck() {
    let mut state = DjState::without_engine();

    state.deck_mut(DECK_A).unwrap().has_stems = true;
    state.deck_mut(DECK_A).unwrap().mixer_mode = MixerMode::Stems;

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: PathBuf::from("/music/Blue Monday.flac"),
                title: "Blue Monday".to_string(),
                artist: "Artist".to_string(),
                bpm: Some(124.0),
                key: None,
                track_id: None,
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        },
    );

    let deck = state.deck(DECK_A);
    assert!(!deck.has_stems);
    assert_eq!(deck.mixer_mode, MixerMode::Eq);
}

#[test]
fn the_notice_names_the_missing_separation() {
    assert!(NO_STEMS_NOTICE.contains("No separated stems"));
}
