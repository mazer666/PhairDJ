// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/hot_cue_tests.rs — the tests of the eight hot cue pads of a deck.
//!
//! The engine holds eight cue points per deck, so the studio shows eight
//! pads: the pads one to four and the pads five to eight.  The tests
//! cover the pads of the second bank, the pads of the first bank are
//! covered by the tests of the performance controls.

use super::*;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// The commands of a state, in the order they were dispatched.
fn commands(state: &DjState) -> Vec<EngineCommand> {
    state.dispatched().to_vec()
}

/// The pads of the second bank: five to eight.
const SECOND_BANK: [u32; 4] = [4, 5, 6, 7];

#[test]
fn a_deck_has_eight_hot_cue_pads() {
    assert_eq!(HOT_CUE_SLOTS, 8);
}

#[test]
fn a_pad_of_the_second_bank_stores_the_playhead() {
    for slot in SECOND_BANK {
        let mut state = headless();
        state.deck_mut(DECK_A).unwrap().position_frames = 4096 * (slot as u64 + 1);

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });

        assert_eq!(
            state.deck(DECK_A).hot_cue(slot as usize),
            Some(4096 * (slot as u64 + 1)),
            "pad {} stores the playhead",
            slot + 1
        );
    }
}

#[test]
fn a_pad_of_the_second_bank_jumps_back_to_its_cue_point() {
    for slot in SECOND_BANK {
        let mut state = headless();
        state.deck_mut(DECK_A).unwrap().position_frames = 4096;

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });

        // The playhead moved on; the second press jumps back to the cue.
        state.deck_mut(DECK_A).unwrap().position_frames = 8192;

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });

        assert_eq!(
            state.deck(DECK_A).hot_cue(slot as usize),
            Some(4096),
            "pad {} keeps its cue point",
            slot + 1
        );
    }
}

#[test]
fn a_pad_of_the_second_bank_can_be_cleared_and_set_again() {
    for slot in SECOND_BANK {
        let mut state = headless();
        state.deck_mut(DECK_A).unwrap().position_frames = 512;

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });
        let _ = update(&mut state, DjMessage::ClearHotCue { deck: DECK_A, slot });

        assert_eq!(
            state.deck(DECK_A).hot_cue(slot as usize),
            None,
            "pad {} is empty again",
            slot + 1
        );

        state.deck_mut(DECK_A).unwrap().position_frames = 1024;

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });

        assert_eq!(
            state.deck(DECK_A).hot_cue(slot as usize),
            Some(1024),
            "pad {} takes a new cue point",
            slot + 1
        );
    }
}

#[test]
fn the_eight_pads_of_a_deck_hold_their_own_cue_point() {
    let mut state = headless();

    for slot in 0..HOT_CUE_SLOTS as u32 {
        state.deck_mut(DECK_A).unwrap().position_frames = 1000 * (slot as u64 + 1);

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });
    }

    for slot in 0..HOT_CUE_SLOTS {
        assert_eq!(
            state.deck(DECK_A).hot_cue(slot),
            Some(1000 * (slot as u64 + 1)),
            "pad {} holds its own cue point",
            slot + 1
        );
    }
}

#[test]
fn a_pad_outside_of_the_eight_pads_is_ignored() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 8,
        },
    );

    assert_eq!(state.deck(DECK_A).hot_cues, [None; HOT_CUE_SLOTS]);
    assert!(commands(&state).is_empty());
}

#[test]
fn the_cue_point_of_the_transport_does_not_share_a_pad() {
    let mut state = headless();
    state.deck_mut(DECK_A).unwrap().position_frames = 256;

    let _ = update(&mut state, DjMessage::SetCue { deck: DECK_A });

    // The pads of the second bank store their own cue points; the cue
    // button of the transport keeps its own frame.
    for slot in SECOND_BANK {
        state.deck_mut(DECK_A).unwrap().position_frames = 1000 * (slot as u64 + 1);

        let _ = update(&mut state, DjMessage::HotCuePad { deck: DECK_A, slot });
    }

    assert_eq!(state.deck(DECK_A).cue_frame, Some(256));
    assert_eq!(state.deck(DECK_A).hot_cue(4), Some(5000));
    assert_eq!(state.deck(DECK_A).hot_cue(7), Some(8000));
}

#[test]
fn the_pads_of_the_second_bank_send_their_commands_to_the_engine() {
    let mut state = DjState::new();
    let ready = state.is_ready();

    state.deck_mut(DECK_A).unwrap().position_frames = 4096;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 4,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 4,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::ClearHotCue {
            deck: DECK_A,
            slot: 4,
        },
    );

    if ready {
        let dispatched = commands(&state);
        assert!(matches!(
            dispatched[0],
            EngineCommand::SetCue {
                slot: 4,
                frame: 4096,
                ..
            }
        ));
        assert!(matches!(
            dispatched[1],
            EngineCommand::JumpToCue { slot: 4, .. }
        ));
        assert!(matches!(
            dispatched[2],
            EngineCommand::ClearCue { slot: 4, .. }
        ));
    } else {
        assert!(commands(&state).is_empty());
    }
}
