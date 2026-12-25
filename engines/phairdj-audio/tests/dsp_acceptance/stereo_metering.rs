// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! stereo_metering.rs — The stereo separation of the level meters of the
//! engine.
//!
//! The meters of the engine are the numbers the interface shows to the
//! DJ: the levels of a deck and the levels of the master output.  A
//! meter that mixed the two channels into one number would hide a fault
//! of the output chain — a swapped channel, a mono fold, a limiter that
//! works on one side only.
//!
//! The test plays a stereo file that carries a signal at -0.1 dBFS in
//! the left channel and silence in the right one, renders it offline
//! and checks that the meters of the deck and of the master report the
//! signal on the left side and silence on the right side.  The engine is
//! driven through the public `phairdj_audio::Engine` API and the native
//! library is linked dynamically, so the numbers come from the real DSP
//! and not from a mock.
//!
//! The measurement is an offline render of the DSP chain, not a
//! measurement of an audio device: the criteria that need a device stay
//! pending hardware verification (see the acceptance record).

use crate::helpers::*;

/// The level of the test signal: -0.1 dBFS.
const TEST_LEVEL: f32 = 0.988_55;

/// The level the channel with the signal has to reach.
const SIGNAL_LIMIT: f32 = 0.85;

/// The level the silent channel has to stay under.
const SILENCE_LIMIT: f32 = 0.01;

/// The length of the test file, in seconds.
const FILE_SECONDS: u32 = 20;

/// The meters of the engine separate the two channels of the output.
#[test]
fn the_meters_separate_the_two_channels_of_the_output() {
    let engine = engine();
    let file = test_path("stereo_left_only.wav");

    // The left channel carries the signal, the right one is silent.
    write_stereo_wav(&file, FILE_SECONDS * SAMPLE_RATE, |_| TEST_LEVEL, |_| 0.0);

    engine.load(0, &file).expect("deck A must load the file");
    engine.set_master_gain(1.0);
    // The crossfader sits on deck A, so only deck A reaches the master.
    engine.set_crossfader(0.0);
    engine.play(0).expect("deck A must start");
    wait_for_signal(&engine, 0.5);

    let deck = engine
        .deck_levels(0)
        .expect("the levels of deck A must be readable");
    let master = engine
        .master_levels()
        .expect("the levels of the master must be readable");

    println!("stereo metering — the left channel carries the signal, the right one is silent");
    println!("  deck A:   left {:.5}  right {:.5}", deck.left, deck.right);
    println!(
        "  master:   left {:.5}  right {:.5}",
        master.left, master.right
    );

    assert!(
        deck.left > SIGNAL_LIMIT,
        "the meter of the deck must see the signal of the left channel, it reads {}",
        deck.left
    );
    assert!(
        deck.right < SILENCE_LIMIT,
        "the meter of the deck must not see a signal in the silent right channel, it reads {}",
        deck.right
    );
    assert!(
        master.left > SIGNAL_LIMIT,
        "the meter of the master must see the signal of the left channel, it reads {}",
        master.left
    );
    assert!(
        master.right < SILENCE_LIMIT,
        "the meter of the master must not see a signal in the silent right channel, it reads {}",
        master.right
    );
}
