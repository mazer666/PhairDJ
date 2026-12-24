// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the auto gain of the decks.
//!
//! The auto gain brings a track to the target loudness of the user.  The
//! tests cover the three moments that matter: the loading of a track,
//! the button of the mixer strip and the settings of the user.

use std::path::PathBuf;

use phairdj_core::config::{AutoGainSettings, AUTO_GAIN_PRESETS};

use super::*;

/// A track with a measured loudness.
fn measured_track(title: &str, integrated_lufs: f32, peak_dbfs: f32) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from(format!("/music/{title}.flac")),
        title: title.to_string(),
        artist: "Artist".to_string(),
        bpm: None,
        key: None,
        track_id: None,
        content_hash: None,
        loudness: LoudnessMeasurement::new(Some(integrated_lufs), Some(peak_dbfs), Some(peak_dbfs)),
    }
}

/// A studio without an engine, with the auto gain of the user.
fn headless() -> DjState {
    let mut state = DjState::without_engine();
    state.set_auto_gain_settings(&AutoGainSettings::default());
    state
}

/// The gain that the auto gain applies to a track of `-11.4` LUFS.
///
/// The track is quiet enough that the headroom does not limit the gain.
fn expected_gain() -> f32 {
    phairdj_audio::recommended_trim_linear(-11.4, -11.4, -14.0)
}

#[test]
fn the_auto_gain_moves_the_trim_when_a_track_is_loaded() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: measured_track("Blue Monday", -11.4, -11.4),
        },
    );

    assert!((state.deck(DECK_A).trim - expected_gain()).abs() < 0.0001);
}

#[test]
fn the_auto_gain_keeps_the_trim_when_it_is_switched_off() {
    let mut state = headless();
    state.set_auto_gain_settings(&AutoGainSettings {
        enabled: false,
        ..AutoGainSettings::default()
    });

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: measured_track("Blue Monday", -11.4, -11.4),
        },
    );

    assert_eq!(state.deck(DECK_A).trim, 1.0);
}

#[test]
fn a_track_that_was_never_measured_keeps_the_trim() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: PathBuf::from("/music/unknown.flac"),
                title: "Unknown".to_string(),
                artist: "Artist".to_string(),
                bpm: None,
                key: None,
                track_id: None,
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        },
    );

    assert_eq!(state.deck(DECK_A).trim, 1.0);
}

#[test]
fn the_auto_button_matches_the_track_to_the_target() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: measured_track("Blue Monday", -11.4, -11.4),
        },
    );

    // The trim is put back to 0 dB and the button brings it again.
    let _ = update(&mut state, DjMessage::ResetDeckTrim(DECK_A as usize));
    assert_eq!(state.deck(DECK_A).trim, 1.0);

    let _ = update(&mut state, DjMessage::AutoGainTrim(DECK_A));

    assert!((state.deck(DECK_A).trim - expected_gain()).abs() < 0.0001);
    assert!(
        state
            .last_notice()
            .is_some_and(|notice| notice.contains("Deck A")),
        "the studio must say what it did"
    );
}

#[test]
fn the_auto_button_says_so_when_the_track_was_never_measured() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::AutoGainTrim(DECK_A));

    assert_eq!(state.deck(DECK_A).trim, 1.0);
    assert!(
        state
            .last_notice()
            .is_some_and(|notice| notice.contains("measured loudness")),
        "the studio must say why it did nothing"
    );
}

#[test]
fn the_target_of_the_user_decides_the_gain() {
    let mut state = headless();
    state.set_auto_gain_settings(&AutoGainSettings {
        enabled: true,
        target_lufs: AUTO_GAIN_PRESETS[2].target_lufs,
        headroom_dbfs: -1.0,
    });

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: measured_track("Blue Monday", -11.4, -11.4),
        },
    );

    let expected = phairdj_audio::recommended_trim_linear(-11.4, -11.4, -11.0);
    assert!((state.deck(DECK_A).trim - expected).abs() < 0.0001);
}

#[test]
fn the_peak_of_a_track_limits_the_gain() {
    let mut state = headless();

    // A quiet track with a loud peak: the headroom wins over the
    // loudness, so the track stays quiet.
    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: measured_track("Blue Monday", -30.0, -2.0),
        },
    );

    let trim = state.deck(DECK_A).trim;
    let peak_after = -2.0 + 20.0 * trim.log10();
    assert!(
        peak_after <= -1.0 + 0.001,
        "the peak must stay below the ceiling"
    );
}

#[test]
fn the_settings_of_the_user_are_the_settings_of_the_studio() {
    let mut state = headless();

    state.set_auto_gain_settings(&AutoGainSettings {
        enabled: false,
        target_lufs: -16.0,
        headroom_dbfs: -3.0,
    });

    let settings = &state.auto_gain;
    assert!(!settings.enabled);
    assert_eq!(settings.target_lufs, -16.0);
    assert_eq!(settings.headroom_dbfs, -3.0);
}
