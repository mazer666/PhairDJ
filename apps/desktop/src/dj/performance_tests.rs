// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/performance_tests.rs — the tests of the performance controls.
//!
//! They cover the hot cue pads, the sizes of the auto loop and the
//! separated stems: the three controls a DJ reaches for while the
//! music plays.
//!
//! Most of the tests run without an engine: the interface must stay
//! consistent even when the machine has no audio device.

use super::*;

use super::types::DEFAULT_LOOP_BEATS;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// The commands of a state, in the order they were dispatched.
fn commands(state: &DjState) -> Vec<EngineCommand> {
    state.dispatched().to_vec()
}

// ---------------------------------------------------------------------------
// Hot cue pads
// ---------------------------------------------------------------------------

#[test]
fn an_empty_hot_cue_pad_stores_the_playhead() {
    let mut state = headless();
    state.deck_mut(DECK_A).unwrap().position_frames = 4096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );

    assert_eq!(state.deck(DECK_A).hot_cue(0), Some(4096));
    assert_eq!(state.deck(DECK_A).hot_cues[1], None);
}

#[test]
fn a_hot_cue_pad_that_holds_a_cue_point_jumps_to_it() {
    let mut state = headless();
    state.deck_mut(DECK_A).unwrap().position_frames = 4096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );

    // The playhead moved on; the second press jumps back to the cue.
    state.deck_mut(DECK_A).unwrap().position_frames = 8192;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );

    // Without an engine the playhead stays where it is; the cue point
    // itself never changes.
    assert_eq!(state.deck(DECK_A).hot_cue(0), Some(4096));
}

#[test]
fn the_hot_cue_pads_dispatch_their_commands_to_the_engine() {
    let mut state = DjState::new();
    let ready = state.is_ready();

    state.deck_mut(DECK_A).unwrap().position_frames = 4096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::ClearHotCue {
            deck: DECK_A,
            slot: 0,
        },
    );

    if ready {
        let dispatched = commands(&state);
        assert!(matches!(
            dispatched[0],
            EngineCommand::SetCue {
                slot: 0,
                frame: 4096,
                ..
            }
        ));
        assert!(matches!(
            dispatched[1],
            EngineCommand::JumpToCue { slot: 0, .. }
        ));
        assert!(matches!(
            dispatched[2],
            EngineCommand::ClearCue { slot: 0, .. }
        ));
    } else {
        assert!(commands(&state).is_empty());
    }
}

#[test]
fn the_four_hot_cue_pads_of_a_deck_are_separate() {
    let mut state = headless();

    for slot in 0..HOT_CUE_SLOTS as u32 {
        state.deck_mut(DECK_A).unwrap().position_frames = 1000 * (slot as u64 + 1);

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });
    }

    let deck = state.deck(DECK_A);
    assert_eq!(deck.hot_cue(0), Some(1000));
    assert_eq!(deck.hot_cue(1), Some(2000));
    assert_eq!(deck.hot_cue(2), Some(3000));
    assert_eq!(deck.hot_cue(3), Some(4000));
}

#[test]
fn a_hot_cue_pad_is_cleared_and_can_be_set_again() {
    let mut state = headless();
    state.deck_mut(DECK_A).unwrap().position_frames = 512;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 2,
        },
    );
    assert_eq!(state.deck(DECK_A).hot_cue(2), Some(512));

    let _ = update(
        &mut state,
        DjMessage::ClearHotCue {
            deck: DECK_A,
            slot: 2,
        },
    );
    assert_eq!(state.deck(DECK_A).hot_cue(2), None);

    // The pad is empty again: the next press stores a new cue point.
    state.deck_mut(DECK_A).unwrap().position_frames = 1024;
    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 2,
        },
    );
    assert_eq!(state.deck(DECK_A).hot_cue(2), Some(1024));
}

#[test]
fn clearing_a_hot_cue_pad_without_a_cue_point_is_reported() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::ClearHotCue {
            deck: DECK_A,
            slot: 1,
        },
    );

    assert!(state.last_error().is_some());
    assert!(state.last_error().unwrap().contains("hot cue"));
}

#[test]
fn a_hot_cue_pad_outside_of_the_four_pads_is_ignored() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 9,
        },
    );

    assert_eq!(state.deck(DECK_A).hot_cues, [None; HOT_CUE_SLOTS]);
    assert!(commands(&state).is_empty());
}

#[test]
fn the_cue_point_of_the_transport_keeps_its_own_slot() {
    let mut state = headless();
    state.deck_mut(DECK_A).unwrap().position_frames = 256;

    let _ = update(&mut state, DjMessage::SetCue { deck: DECK_A });
    assert_eq!(state.deck(DECK_A).cue_frame, Some(256));

    // The hot cue pads use the slots of the engine; the cue button of
    // the transport keeps its own frame in the state of the deck.
    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );

    assert_eq!(state.deck(DECK_A).hot_cue(0), Some(256));
    assert_eq!(state.deck(DECK_A).cue_frame, Some(256));
}

// ---------------------------------------------------------------------------
// The sizes of the auto loop
// ---------------------------------------------------------------------------

#[test]
fn a_loop_of_one_beat_covers_one_beat() {
    let mut state = headless();
    let sample_rate = state.sample_rate();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
        deck.total_frames = 1_000_000;
        deck.position_frames = 1000;
    }

    let _ = update(
        &mut state,
        DjMessage::SetLoopBeats {
            deck: DECK_A,
            beats: 1,
        },
    );

    let (start, end) = state.loop_region(DECK_A);
    assert_eq!(start, 1000);
    // One beat at 120 BPM is half a second.
    assert_eq!(end - start, sample_rate as u64 / 2);
    assert_eq!(state.deck(DECK_A).loop_beats, 1);
    assert!(state.deck(DECK_A).loop_enabled);
}

#[test]
fn the_four_sizes_of_the_auto_loop_cover_their_beats() {
    let mut state = headless();
    let sample_rate = state.sample_rate();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
        deck.total_frames = 10_000_000;
        deck.position_frames = 0;
    }

    // At 120 BPM one beat is half a second.
    let expected = [
        (1u32, sample_rate as u64 / 2),
        (2, sample_rate as u64),
        (4, sample_rate as u64 * 2),
        (8, sample_rate as u64 * 4),
    ];

    for (beats, length) in expected {
        let _ = update(
            &mut state,
            DjMessage::SetLoopBeats {
                deck: DECK_A,
                beats,
            },
        );

        let (start, end) = state.loop_region(DECK_A);
        assert_eq!(start, 0, "{beats} beats");
        assert_eq!(end - start, length, "{beats} beats");
        assert_eq!(state.deck(DECK_A).loop_beats, beats);
    }
}

#[test]
fn choosing_the_size_of_the_running_loop_removes_the_loop() {
    let mut state = headless();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 128.0;
        deck.total_frames = 1_000_000;
    }

    let _ = update(
        &mut state,
        DjMessage::SetLoopBeats {
            deck: DECK_A,
            beats: 8,
        },
    );
    assert!(state.deck(DECK_A).loop_enabled);

    let _ = update(
        &mut state,
        DjMessage::SetLoopBeats {
            deck: DECK_A,
            beats: 8,
        },
    );
    assert!(!state.deck(DECK_A).loop_enabled);
}

#[test]
fn choosing_another_size_moves_the_loop_to_the_new_size() {
    let mut state = headless();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
        deck.total_frames = 10_000_000;
    }

    let _ = update(
        &mut state,
        DjMessage::SetLoopBeats {
            deck: DECK_A,
            beats: 1,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetLoopBeats {
            deck: DECK_A,
            beats: 4,
        },
    );

    assert!(state.deck(DECK_A).loop_enabled);
    assert_eq!(state.deck(DECK_A).loop_beats, 4);

    let (start, end) = state.loop_region(DECK_A);
    assert_eq!(end - start, state.sample_rate() as u64 * 2);
}

#[test]
fn a_size_that_is_not_one_of_the_four_sizes_is_refused() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetLoopBeats {
            deck: DECK_A,
            beats: 3,
        },
    );

    assert!(!state.deck(DECK_A).loop_enabled);
    assert_eq!(state.deck(DECK_A).loop_beats, DEFAULT_LOOP_BEATS);
    assert!(state.last_error().is_some());
}

#[test]
fn a_loop_without_a_known_tempo_is_one_second_long() {
    let mut state = headless();
    let sample_rate = state.sample_rate();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 0.0;
        deck.total_frames = 1_000_000;
        deck.position_frames = 500;
    }

    let _ = update(
        &mut state,
        DjMessage::SetLoopBeats {
            deck: DECK_A,
            beats: 4,
        },
    );

    let (start, end) = state.loop_region(DECK_A);
    assert_eq!(start, 500);
    assert_eq!(end - start, sample_rate as u64);
}

// ---------------------------------------------------------------------------
// The separated stems
// ---------------------------------------------------------------------------

#[test]
fn a_deck_starts_with_four_neutral_stems() {
    let state = headless();
    let deck = state.deck(DECK_A);

    for stem in 0..STEM_COUNT {
        assert_eq!(deck.stem_gain(stem), 1.0);
        assert!(!deck.is_stem_muted(stem));
        assert_eq!(deck.effective_stem_gain(stem), 1.0);
    }
}

#[test]
fn a_stem_fader_sends_its_gain_to_the_engine() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetStemGain {
            deck: DECK_A,
            stem: 1,
            gain: 0.25,
        },
    );

    assert_eq!(state.deck(DECK_A).stem_gain(1), 0.25);
    assert_eq!(
        commands(&state),
        vec![EngineCommand::SetStemGain {
            deck: DECK_A,
            stem: 1,
            gain: 0.25,
        }]
    );
}

#[test]
fn a_muted_stem_is_played_with_the_gain_zero() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetStemGain {
            deck: DECK_A,
            stem: 2,
            gain: 0.8,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::ToggleStemMute {
            deck: DECK_A,
            stem: 2,
        },
    );

    assert!(state.deck(DECK_A).is_stem_muted(2));
    assert_eq!(state.deck(DECK_A).stem_gain(2), 0.8);
    assert_eq!(state.deck(DECK_A).effective_stem_gain(2), 0.0);

    let dispatched = commands(&state);
    assert!(matches!(
        dispatched[1],
        EngineCommand::SetStemGain {
            stem: 2,
            gain: 0.0,
            ..
        }
    ));
}

#[test]
fn a_mute_is_released_and_the_stem_is_played_again() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::ToggleStemMute {
            deck: DECK_A,
            stem: 0,
        },
    );
    assert!(state.deck(DECK_A).is_stem_muted(0));

    let _ = update(
        &mut state,
        DjMessage::ToggleStemMute {
            deck: DECK_A,
            stem: 0,
        },
    );

    assert!(!state.deck(DECK_A).is_stem_muted(0));
    assert_eq!(state.deck(DECK_A).effective_stem_gain(0), 1.0);
}

#[test]
fn a_stem_outside_of_the_four_stems_is_ignored() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetStemGain {
            deck: DECK_A,
            stem: 4,
            gain: 0.5,
        },
    );

    assert!(commands(&state).is_empty());
    assert_eq!(state.deck(DECK_A).stem_gains, [1.0; STEM_COUNT]);
}

#[test]
fn the_mixer_strip_of_a_deck_switches_between_equaliser_and_stems() {
    let mut state = headless();

    assert_eq!(state.deck(DECK_A).mixer_mode, MixerMode::Eq);

    let _ = update(
        &mut state,
        DjMessage::SetMixerMode {
            deck: DECK_A,
            mode: MixerMode::Stems,
        },
    );
    assert_eq!(state.deck(DECK_A).mixer_mode, MixerMode::Stems);

    // The mode belongs to the deck; the other deck keeps its own.
    assert_eq!(state.deck(DECK_B).mixer_mode, MixerMode::Eq);
}

#[test]
fn loading_a_track_clears_the_cue_points_and_the_stems() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::ToggleStemMute {
            deck: DECK_A,
            stem: 0,
        },
    );

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: std::path::PathBuf::from("/music/blue-monday.flac"),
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
    assert_eq!(deck.hot_cues, [None; HOT_CUE_SLOTS]);
    assert_eq!(deck.stem_gains, [1.0; STEM_COUNT]);
    assert_eq!(deck.stem_mutes, [false; STEM_COUNT]);
}
