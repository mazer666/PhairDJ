// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/hot_cue_store_tests.rs — the persistence of the hot cue points of a
//! track (DECK-003).
//!
//! Acceptance criterion DECK-003.3: the cue points of a track survive a
//! restart of the application, and the restored values are equal to the
//! stored ones for all eight slots.
//!
//! The tests work on the library of the tests: a track that is stored
//! there can be loaded onto a deck, and the cue points of that deck are
//! written into the same database.

use phairdj_core::TrackId;
use phairdj_library::{Library, StoredHotCue};

use super::test_support::{library_with_track, studio_with_library, CONTENT_HASH, TRACK_PATH};
use super::{update, DjMessage, DjState, EngineCommand, LoadedTrack, LoudnessMeasurement};
use super::{DECK_A, DECK_B, HOT_CUE_SLOTS};

/// The frame of the cue point of the tests.
const CUE_FRAME: u64 = 44_100 * 64;

// ---------------------------------------------------------------------------
// The helpers
// ---------------------------------------------------------------------------

/// The track of the tests, as it is loaded onto a deck.
fn loaded_track(track_id: TrackId) -> LoadedTrack {
    LoadedTrack {
        path: std::path::PathBuf::from(TRACK_PATH),
        title: "Blue Monday".to_string(),
        artist: "Artist".to_string(),
        bpm: None,
        key: None,
        track_id: Some(track_id),
        content_hash: Some(CONTENT_HASH.to_string()),
        loudness: LoudnessMeasurement::none(),
    }
}

/// A studio that knows the library of the tests and has an engine.
///
/// The engine is the one of the machine: a machine without an audio
/// device gets a studio without an engine, and the test says so.
fn studio_with_engine(library_path: &std::path::Path, track_id: TrackId) -> DjState {
    let mut state = DjState::new();
    state.set_library_path(library_path.to_path_buf());
    state.deck_mut(DECK_A).expect("the deck exists").track_id = Some(track_id);
    state
}

/// The cue points of a track in the library.
fn stored_cues(
    library_path: &std::path::Path,
    track_id: TrackId,
) -> Vec<phairdj_library::StoredHotCue> {
    Library::open(library_path)
        .expect("the library opens")
        .hot_cues_for_track(track_id)
        .expect("the cue points are read")
}

// ---------------------------------------------------------------------------
// Storing the cue points
// ---------------------------------------------------------------------------

#[test]
fn a_pressed_pad_stores_its_cue_point_in_the_library() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    state
        .deck_mut(DECK_A)
        .expect("the deck exists")
        .position_frames = 44_100 * 32;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 2,
        },
    );

    let cues = stored_cues(&library_path, track_id);
    assert_eq!(cues.len(), 1, "{cues:?}");
    assert_eq!(cues[0].slot, 2);
    assert_eq!(cues[0].frame, 44_100 * 32);
}

#[test]
fn a_cleared_pad_removes_its_cue_point_from_the_library() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    state
        .deck_mut(DECK_A)
        .expect("the deck exists")
        .position_frames = 4_096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 5,
        },
    );
    assert_eq!(stored_cues(&library_path, track_id).len(), 1);

    let _ = update(
        &mut state,
        DjMessage::ClearHotCue {
            deck: DECK_A,
            slot: 5,
        },
    );

    assert!(
        stored_cues(&library_path, track_id).is_empty(),
        "the cue point of the pad must be gone"
    );
}

#[test]
fn the_eight_pads_of_a_deck_store_their_own_cue_point() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    for slot in 0..HOT_CUE_SLOTS as u32 {
        state
            .deck_mut(DECK_A)
            .expect("the deck exists")
            .position_frames = 1_000 * (slot as u64 + 1);

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });
    }

    let cues = stored_cues(&library_path, track_id);
    assert_eq!(cues.len(), HOT_CUE_SLOTS);
    for (index, cue) in cues.iter().enumerate() {
        assert_eq!(cue.slot, index as u8);
        assert_eq!(cue.frame, 1_000 * (index as u64 + 1));
    }
}

#[test]
fn a_deck_without_a_track_of_the_library_stores_nothing() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    // The deck holds a file the library does not know.
    state.deck_mut(DECK_A).expect("the deck exists").track_id = None;
    state
        .deck_mut(DECK_A)
        .expect("the deck exists")
        .position_frames = 4_096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );

    assert!(stored_cues(&library_path, track_id).is_empty());
}

// ---------------------------------------------------------------------------
// Reading the cue points
// ---------------------------------------------------------------------------

#[test]
fn loading_the_track_again_shows_the_stored_cue_points_at_once() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    {
        let library = Library::open(&library_path).expect("the library opens");
        library
            .set_hot_cue(track_id, &StoredHotCue::new(0, 44_100).with_label("Intro"))
            .expect("the cue point is stored");
        library
            .set_hot_cue(track_id, &StoredHotCue::new(7, 44_100 * 120))
            .expect("the cue point is stored");
    }

    let mut state = studio_with_library(&library_path, track_id);
    let _ = state.load_track(DECK_A, loaded_track(track_id));

    assert_eq!(state.deck(DECK_A).hot_cue(0), Some(44_100));
    assert_eq!(state.deck(DECK_A).hot_cue(7), Some(44_100 * 120));
    assert_eq!(state.deck(DECK_A).hot_cue(3), None);
}

#[test]
fn loading_the_track_again_on_the_other_deck_shows_the_same_cue_points() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    {
        let library = Library::open(&library_path).expect("the library opens");
        library
            .set_hot_cue(track_id, &StoredHotCue::new(1, 88_200))
            .expect("the cue point is stored");
    }

    let mut state = studio_with_library(&library_path, track_id);
    let _ = state.load_track(DECK_B, loaded_track(track_id));

    assert_eq!(state.deck(DECK_B).hot_cue(1), Some(88_200));
}

#[test]
fn loading_the_track_again_gives_the_engine_the_stored_cue_points() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    {
        let library = Library::open(&library_path).expect("the library opens");
        library
            .set_hot_cue(track_id, &StoredHotCue::new(4, CUE_FRAME))
            .expect("the cue point is stored");
    }

    let mut state = studio_with_engine(&library_path, track_id);
    let ready = state.is_ready();
    let _ = state.load_track(DECK_A, loaded_track(track_id));

    // The deck knows the cue point either way.
    assert_eq!(state.deck(DECK_A).hot_cue(4), Some(CUE_FRAME));

    if ready {
        // The engine holds the cue points of the deck, so the pad jumps
        // to the frame the user stored.
        assert!(
            state.dispatched().iter().any(|command| matches!(
                command,
                EngineCommand::SetCue {
                    slot: 4,
                    frame: CUE_FRAME,
                    ..
                }
            )),
            "the engine must get the cue point: {:?}",
            state.dispatched()
        );
    } else {
        // A machine without an audio device has no engine: the cue
        // point stays in the state of the deck.
        assert!(
            state.dispatched().is_empty(),
            "without an engine no command leaves the studio"
        );
    }
}

#[test]
fn a_track_the_library_does_not_know_shows_no_cue_point() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    let mut state = studio_with_library(&library_path, track_id);
    let mut track = loaded_track(track_id);
    track.track_id = None;

    let _ = state.load_track(DECK_A, track);

    assert_eq!(state.deck(DECK_A).hot_cues, [None; HOT_CUE_SLOTS]);
}

// ---------------------------------------------------------------------------
// The sample rate of the cue points
// ---------------------------------------------------------------------------

/// The sample rate of a deck that runs at 44 100 Hz.
const RATE_44_100: u32 = 44_100;

/// The sample rate of a deck that runs at 48 000 Hz.
const RATE_48_000: u32 = 48_000;

#[test]
fn a_pressed_pad_stores_the_sample_rate_of_the_engine() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    state.sample_rate = RATE_48_000;
    state
        .deck_mut(DECK_A)
        .expect("the deck exists")
        .position_frames = 48_000;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 1,
        },
    );

    let cues = stored_cues(&library_path, track_id);
    assert_eq!(cues.len(), 1, "{cues:?}");
    assert_eq!(cues[0].frame, 48_000);
    assert_eq!(cues[0].sample_rate, RATE_48_000);
}

#[test]
fn a_cue_point_of_44_100_hz_lands_on_a_deck_of_48_000_hz() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    // The cue point is set on a deck that runs at 44 100 Hz.
    {
        let mut state = studio_with_library(&library_path, track_id);
        state.sample_rate = RATE_44_100;
        state
            .deck_mut(DECK_A)
            .expect("the deck exists")
            .position_frames = 44_100;

        let _ = update(
            &mut state,
            DjMessage::HotCuePad {
                deck: DECK_A,
                slot: 0,
            },
        );
    }

    let cues = stored_cues(&library_path, track_id);
    assert_eq!(cues[0].frame, 44_100);
    assert_eq!(cues[0].sample_rate, RATE_44_100);

    // The same track is loaded onto a deck that runs at 48 000 Hz: the
    // cue point keeps its place in the music.
    let mut state = studio_with_library(&library_path, track_id);
    state.sample_rate = RATE_48_000;
    let _ = state.load_track(DECK_A, loaded_track(track_id));

    assert_eq!(state.deck(DECK_A).hot_cue(0), Some(48_000));
}

#[test]
fn a_cue_point_of_48_000_hz_lands_on_a_deck_of_44_100_hz() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    {
        let mut state = studio_with_library(&library_path, track_id);
        state.sample_rate = RATE_48_000;
        state
            .deck_mut(DECK_A)
            .expect("the deck exists")
            .position_frames = 48_000;

        let _ = update(
            &mut state,
            DjMessage::HotCuePad {
                deck: DECK_A,
                slot: 0,
            },
        );
    }

    let mut state = studio_with_library(&library_path, track_id);
    state.sample_rate = RATE_44_100;
    let _ = state.load_track(DECK_A, loaded_track(track_id));

    assert_eq!(state.deck(DECK_A).hot_cue(0), Some(44_100));
}

// ---------------------------------------------------------------------------
// The names and the colours of the pads
// ---------------------------------------------------------------------------

#[test]
fn the_name_of_a_pad_is_stored_with_its_cue_point() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    state
        .deck_mut(DECK_A)
        .expect("the deck exists")
        .position_frames = 4_096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 3,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetHotCueLabel {
            deck: DECK_A,
            slot: 3,
            label: Some("Drop".to_string()),
        },
    );

    let cues = stored_cues(&library_path, track_id);
    assert_eq!(cues.len(), 1, "{cues:?}");
    assert_eq!(cues[0].label.as_deref(), Some("Drop"));
    assert_eq!(state.deck(DECK_A).hot_cue_meta.label(3), Some("Drop"));
}

#[test]
fn the_colour_of_a_pad_is_stored_with_its_cue_point() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    state
        .deck_mut(DECK_A)
        .expect("the deck exists")
        .position_frames = 4_096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 2,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::CycleHotCueColor {
            deck: DECK_A,
            slot: 2,
        },
    );

    let cues = stored_cues(&library_path, track_id);
    assert_eq!(cues.len(), 1, "{cues:?}");
    assert_eq!(cues[0].color_slot, Some(0));
    assert_eq!(state.deck(DECK_A).hot_cue_meta.color_slot(2), Some(0));
}

#[test]
fn the_name_and_the_colour_of_a_pad_survive_a_reload() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    {
        let mut state = studio_with_library(&library_path, track_id);
        state
            .deck_mut(DECK_A)
            .expect("the deck exists")
            .position_frames = 44_100;

        let _ = update(
            &mut state,
            DjMessage::HotCuePad {
                deck: DECK_A,
                slot: 1,
            },
        );
        let _ = update(
            &mut state,
            DjMessage::SetHotCueLabel {
                deck: DECK_A,
                slot: 1,
                label: Some("Vocal".to_string()),
            },
        );
        let _ = update(
            &mut state,
            DjMessage::CycleHotCueColor {
                deck: DECK_A,
                slot: 1,
            },
        );
        let _ = update(
            &mut state,
            DjMessage::CycleHotCueColor {
                deck: DECK_A,
                slot: 1,
            },
        );
    }

    // The track is loaded again: the name and the colour of the pad come
    // back with the cue point.
    let mut state = studio_with_library(&library_path, track_id);
    let _ = state.load_track(DECK_A, loaded_track(track_id));

    assert_eq!(state.deck(DECK_A).hot_cue(1), Some(44_100));
    assert_eq!(state.deck(DECK_A).hot_cue_meta.label(1), Some("Vocal"));
    assert_eq!(state.deck(DECK_A).hot_cue_meta.color_slot(1), Some(1));
}

#[test]
fn a_cleared_pad_loses_its_name_and_its_colour() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    state
        .deck_mut(DECK_A)
        .expect("the deck exists")
        .position_frames = 4_096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetHotCueLabel {
            deck: DECK_A,
            slot: 0,
            label: Some("Intro".to_string()),
        },
    );
    let _ = update(
        &mut state,
        DjMessage::CycleHotCueColor {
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

    assert_eq!(state.deck(DECK_A).hot_cue_meta.label(0), None);
    assert_eq!(state.deck(DECK_A).hot_cue_meta.color_slot(0), None);
}

#[test]
fn the_name_of_a_pad_is_edited_in_the_deck() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    let _ = update(
        &mut state,
        DjMessage::EditHotCueLabel {
            deck: DECK_A,
            slot: 5,
        },
    );
    assert_eq!(state.deck(DECK_A).hot_cue_meta.edited_slot(), Some(5));

    let _ = update(
        &mut state,
        DjMessage::HotCueLabelChanged {
            deck: DECK_A,
            text: "Break".to_string(),
        },
    );
    assert_eq!(state.deck(DECK_A).hot_cue_meta.edit_text(), Some("Break"));

    // The same pad a second time stops the edit.
    let _ = update(
        &mut state,
        DjMessage::EditHotCueLabel {
            deck: DECK_A,
            slot: 5,
        },
    );
    assert_eq!(state.deck(DECK_A).hot_cue_meta.edited_slot(), None);
}
