// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the DJ studio.
//!
//! They cover the state of the decks, the state of the mixer and the
//! commands that leave the interface for the engine.
//!
//! Most of the tests run without an engine: the interface must stay
//! consistent even when the machine has no audio device.  One test uses
//! the real engine and checks what the engine itself reports.

use super::*;

use phairdj_audio::{EngineConfig, WaveformPeaks};

/// A track for the tests.
fn track(title: &str, bpm: Option<f32>) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from(format!("/music/{title}.flac")),
        title: title.to_string(),
        artist: "Artist".to_string(),
        bpm,
        key: None,
        track_id: None,
        content_hash: None,
    }
}

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// The commands of a state, in the order they were dispatched.
fn commands(state: &DjState) -> Vec<EngineCommand> {
    state.dispatched().to_vec()
}

#[test]
fn a_new_studio_has_two_empty_decks_and_a_neutral_mixer() {
    let state = headless();

    assert_eq!(state.decks().len(), 2);
    assert!(!state.deck(DECK_A).is_loaded());
    assert!(!state.deck(DECK_B).is_loaded());
    assert_eq!(state.deck(DECK_A).fader, 1.0);
    assert_eq!(state.deck(DECK_B).eq_low, 1.0);
    assert_eq!(state.mixer().crossfader, 0.5);
    assert_eq!(state.mixer().master_gain, 1.0);
    assert!(!state.mixer().panic_mute);
}

#[test]
fn a_studio_without_an_engine_reports_the_reason() {
    let state = headless();

    assert!(!state.is_ready());
    match state.status() {
        EngineStatus::Unavailable(reason) => assert!(reason.contains("audio engine")),
        EngineStatus::Ready => panic!("the studio must not claim a running engine"),
    }
}

#[test]
fn loading_a_track_fills_the_deck_and_keeps_the_transport_at_zero() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track("Blue Monday", Some(124.0)),
        },
    );

    let deck = state.deck(DECK_A);
    assert!(deck.is_loaded());
    assert_eq!(deck.title, "Blue Monday");
    assert_eq!(deck.artist, "Artist");
    assert_eq!(deck.bpm, 124.0);
    assert!(!deck.playing);
    assert_eq!(deck.position_frames, 0);
    assert_eq!(deck.cue_frame, None);
    assert!(deck.peaks.is_none());
}

#[test]
fn loading_a_track_without_an_engine_keeps_the_interface_consistent() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_B,
            track: track("No Engine", None),
        },
    );

    assert!(state.deck(DECK_B).is_loaded());
    assert_eq!(state.deck(DECK_B).bpm, 0.0);
    // Without an engine nothing was dispatched; the interface only
    // changed its own state.
    assert!(commands(&state).is_empty());
}

#[test]
fn the_transport_switches_between_play_and_pause() {
    // The studio with the real engine: the commands are only dispatched
    // when the engine runs.
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(&mut state, DjMessage::TogglePlay { deck: DECK_A });
    assert!(state.deck(DECK_A).playing);

    let _ = update(&mut state, DjMessage::TogglePlay { deck: DECK_A });
    assert!(!state.deck(DECK_A).playing);

    if ready {
        assert_eq!(
            commands(&state),
            vec![
                EngineCommand::Play { deck: DECK_A },
                EngineCommand::Pause { deck: DECK_A },
            ]
        );
    } else {
        assert!(commands(&state).is_empty());
    }
}

#[test]
fn seeking_moves_the_playhead_and_never_passes_the_end_of_the_track() {
    let mut state = headless();
    state.deck_mut(DECK_A).unwrap().total_frames = 1000;

    let _ = update(
        &mut state,
        DjMessage::Seek {
            deck: DECK_A,
            frame: 250,
        },
    );
    assert_eq!(state.deck(DECK_A).position_frames, 250);

    let _ = update(
        &mut state,
        DjMessage::Seek {
            deck: DECK_A,
            frame: 5000,
        },
    );
    assert_eq!(state.deck(DECK_A).position_frames, 1000);
}

#[test]
fn the_fader_is_clamped_between_zero_and_one() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_B,
            value: 0.4,
        },
    );
    assert_eq!(state.deck(DECK_B).fader, 0.4);

    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_B,
            value: 4.0,
        },
    );
    assert_eq!(state.deck(DECK_B).fader, 1.0);
}

#[test]
fn the_equaliser_keeps_the_three_bands_apart() {
    let mut state = headless();

    for (band, gain) in [(0u32, 0.5f32), (1, 1.5), (2, 2.0)] {
        let _ = update(
            &mut state,
            DjMessage::SetEq {
                deck: DECK_A,
                band,
                gain,
            },
        );
    }

    let deck = state.deck(DECK_A);
    assert_eq!(deck.eq_low, 0.5);
    assert_eq!(deck.eq_mid, 1.5);
    assert_eq!(deck.eq_high, 2.0);
    assert_eq!(deck.eq_gain(0), 0.5);
    assert_eq!(deck.eq_gain(2), 2.0);
}

#[test]
fn a_killed_band_is_released_again() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::ToggleEqKill {
            deck: DECK_A,
            band: 1,
        },
    );
    assert!(state.deck(DECK_A).eq_kill[1]);
    assert!(!state.deck(DECK_A).eq_kill[0]);

    let _ = update(
        &mut state,
        DjMessage::ToggleEqKill {
            deck: DECK_A,
            band: 1,
        },
    );
    assert!(!state.deck(DECK_A).eq_kill[1]);
}

#[test]
fn the_filter_is_bipolar_and_clamped() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFilter {
            deck: DECK_B,
            value: -0.5,
        },
    );
    assert_eq!(state.deck(DECK_B).filter, -0.5);

    let _ = update(
        &mut state,
        DjMessage::SetFilter {
            deck: DECK_B,
            value: 3.0,
        },
    );
    assert_eq!(state.deck(DECK_B).filter, 1.0);
}

#[test]
fn the_tempo_is_clamped_and_nudged() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 1.25,
        },
    );
    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.25);

    let _ = update(
        &mut state,
        DjMessage::NudgeTempo {
            deck: DECK_A,
            delta: TEMPO_NUDGE,
        },
    );
    assert!((state.deck(DECK_A).tempo_ratio - 1.26).abs() < f32::EPSILON);

    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 9.0,
        },
    );
    assert_eq!(state.deck(DECK_A).tempo_ratio, TEMPO_MAX);
}

#[test]
fn a_cue_point_is_stored_at_the_playhead_and_played_again() {
    let mut state = headless();
    state.deck_mut(DECK_A).unwrap().position_frames = 512;

    let _ = update(&mut state, DjMessage::SetCue { deck: DECK_A });
    assert_eq!(state.deck(DECK_A).cue_frame, Some(512));

    let _ = update(&mut state, DjMessage::JumpToCue { deck: DECK_A });
    // Without an engine the playhead stays where it was; with an engine
    // the engine reports the new position.
    assert_eq!(state.deck(DECK_A).cue_frame, Some(512));
}

#[test]
fn jumping_without_a_cue_point_is_reported() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::JumpToCue { deck: DECK_B });

    assert!(state.last_error().is_some());
    assert!(state.last_error().unwrap().contains("cue point"));
}

#[test]
fn the_four_beat_loop_covers_four_beats() {
    let mut state = headless();
    let sample_rate = state.sample_rate();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
        deck.total_frames = 1_000_000;
        deck.position_frames = 1000;
    }

    let _ = update(&mut state, DjMessage::ToggleLoop { deck: DECK_A });

    let (start, end) = state.loop_region(DECK_A);
    assert_eq!(start, 1000);
    // Four beats at 120 BPM are two seconds.
    assert_eq!(end - start, 2 * sample_rate as u64);
    assert!(state.deck(DECK_A).loop_enabled);

    let _ = update(&mut state, DjMessage::ToggleLoop { deck: DECK_A });
    assert!(!state.deck(DECK_A).loop_enabled);
}

#[test]
fn the_crossfader_and_the_master_gain_are_clamped() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::SetCrossfader { value: 0.25 });
    assert_eq!(state.mixer().crossfader, 0.25);

    let _ = update(&mut state, DjMessage::SetCrossfader { value: 2.0 });
    assert_eq!(state.mixer().crossfader, 1.0);

    let _ = update(&mut state, DjMessage::SetMasterGain { value: 0.5 });
    assert_eq!(state.mixer().master_gain, 0.5);

    let _ = update(&mut state, DjMessage::SetMasterGain { value: -1.0 });
    assert_eq!(state.mixer().master_gain, 0.0);
}

#[test]
fn the_panic_mute_switches_the_master_output_off_and_on() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::TogglePanicMute);
    assert!(state.mixer().panic_mute);

    let _ = update(&mut state, DjMessage::TogglePanicMute);
    assert!(!state.mixer().panic_mute);
}

#[test]
fn the_waveform_of_a_deck_is_stored_when_the_analysis_is_done() {
    let mut state = headless();
    let peaks = WaveformPeaks {
        peaks_min: vec![-0.5, -0.2],
        peaks_max: vec![0.4, 0.9],
    };

    let _ = update(
        &mut state,
        DjMessage::WaveformReady {
            deck: DECK_A,
            peaks: Some(peaks),
        },
    );

    let stored = state
        .deck(DECK_A)
        .peaks
        .as_ref()
        .expect("the peaks are stored");
    assert_eq!(stored.peaks_min.len(), 2);
    assert_eq!(stored.peaks_max[1], 0.9);
}

#[test]
fn the_real_engine_reports_the_position_and_the_levels() {
    // The engine needs an audio device.  On a machine without one the
    // studio must still start; the check below then proves that the
    // degradation is graceful.
    let Ok(engine) = Engine::new(EngineConfig::default()) else {
        let state = headless();
        assert!(!state.is_ready());
        return;
    };

    let engine = Arc::new(engine);
    engine.set_fader(DECK_A, 0.5);
    engine.set_crossfader(0.75);
    engine.set_master_gain(0.8);
    assert!(!engine.is_panic_muted());

    engine.set_panic_mute(true);
    assert!(engine.is_panic_muted());
    engine.set_panic_mute(false);

    let levels = engine.deck_levels(DECK_A).expect("the levels of a deck");
    assert!(levels.left >= 0.0 && levels.right >= 0.0);

    let master = engine.master_levels().expect("the levels of the master");
    assert_eq!(master.peak(), master.left.max(master.right));

    assert_eq!(engine.underrun_count(), 0);
    assert_eq!(engine.total_frames(DECK_A), 0);
}

#[test]
fn a_deck_is_synced_to_the_tempo_of_the_other_deck() {
    let mut state = headless();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
        deck.tempo_ratio = 1.0;
    }
    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 128.0;
        deck.tempo_ratio = 1.0;
    }

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    // The effective tempo of deck B is 128 BPM, so deck A has to play
    // at 128 / 120 to run at the same speed.
    let expected = 128.0 / 120.0;
    assert!((state.deck(DECK_A).tempo_ratio - expected).abs() < 1e-5);
    assert_eq!(state.deck(DECK_B).tempo_ratio, 1.0);
}

#[test]
fn the_sync_uses_the_speed_the_other_deck_is_played_at() {
    let mut state = headless();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
    }
    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 120.0;
        // Deck B runs at 1.10x, so it plays at 132 BPM.
        deck.tempo_ratio = 1.10;
    }

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    assert!((state.deck(DECK_A).tempo_ratio - 1.10).abs() < 1e-5);
}

#[test]
fn the_sync_stays_inside_the_range_the_engine_accepts() {
    let mut state = headless();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 100.0;
    }
    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 300.0;
    }

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert_eq!(state.deck(DECK_A).tempo_ratio, TEMPO_MAX);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 300.0;
    }
    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 100.0;
    }

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert_eq!(state.deck(DECK_A).tempo_ratio, TEMPO_MIN);
}

#[test]
fn a_deck_without_a_known_tempo_cannot_be_synced() {
    let mut state = headless();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
    }
    // Deck B has no tempo.
    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.0);
    let notice = state.last_notice().expect("the studio says why");
    assert!(notice.contains("known tempo"), "the notice was: {notice}");
    // The message is a status, not a failure of the engine.
    assert!(state.last_error().is_none());
}

#[test]
fn the_tempo_of_a_deck_is_reset_to_one() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 1.25,
        },
    );
    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.25);

    let _ = update(&mut state, DjMessage::ResetTempo(DECK_A as usize));
    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.0);
}

#[test]
fn the_filter_of_a_deck_is_reset_to_the_bypass_position() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFilter {
            deck: DECK_B,
            value: -0.8,
        },
    );
    assert_eq!(state.deck(DECK_B).filter, -0.8);

    let _ = update(&mut state, DjMessage::ResetFilter(DECK_B as usize));
    assert_eq!(state.deck(DECK_B).filter, 0.0);
}

#[test]
fn the_equaliser_of_a_deck_is_reset_to_unity_and_the_kills_are_released() {
    let mut state = headless();

    for (band, gain) in [(0u32, 0.5f32), (1, 1.8), (2, 0.2)] {
        let _ = update(
            &mut state,
            DjMessage::SetEq {
                deck: DECK_A,
                band,
                gain,
            },
        );
    }
    let _ = update(
        &mut state,
        DjMessage::ToggleEqKill {
            deck: DECK_A,
            band: 1,
        },
    );
    assert!(state.deck(DECK_A).eq_kill[1]);

    let _ = update(&mut state, DjMessage::ResetDeckEq(DECK_A as usize));

    let deck = state.deck(DECK_A);
    assert_eq!(deck.eq_low, 1.0);
    assert_eq!(deck.eq_mid, 1.0);
    assert_eq!(deck.eq_high, 1.0);
    assert!(!deck.eq_kill[0]);
    assert!(!deck.eq_kill[1]);
    assert!(!deck.eq_kill[2]);
}

#[test]
fn the_crossfader_is_reset_to_the_centre() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::SetCrossfader { value: 0.9 });
    assert_eq!(state.mixer().crossfader, 0.9);

    let _ = update(&mut state, DjMessage::ResetCrossfader);
    assert_eq!(state.mixer().crossfader, 0.5);
}

#[test]
fn a_reset_of_an_unknown_deck_changes_nothing() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 1.20,
        },
    );

    let _ = update(&mut state, DjMessage::ResetTempo(7));
    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.20);
}
