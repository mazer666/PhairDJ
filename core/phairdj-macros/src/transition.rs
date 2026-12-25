// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! transition.rs — the built-in transition modes (MACRO-005).
//!
//! A transition macro is a macro like any other: a document with a list
//! of events that the replay drives.  The built-in modes are the
//! transitions a DJ reaches for most of the time, so that the DJ does
//! not have to record them by hand before every set:
//!
//!   * **Smooth Blend** — the crossfader sweeps from the deck that
//!     leaves to the deck that comes in, over sixteen beats,
//!   * **EQ Bass Swap** — the low band of the outgoing deck is taken
//!     away while the low band of the incoming deck comes in, and the
//!     crossfader sweeps with it, over sixteen beats,
//!   * **Echo Out** — the echo of the outgoing deck opens and closes
//!     again over eight beats, while the crossfader cuts over in the
//!     last four of them.
//!
//! The generator is a pure function: the same mode and the same target
//! deck always produce the same document.  Nothing here reads the
//! mixer, the engine or the store of the user — the studio decides when
//! a transition runs and on which clock it runs (MACRO-004).
//!
//! The crossfader of the studio runs from 0.0 (deck A) to 1.0 (deck
//! B), and the values of the events use that range, so that a built-in
//! transition drives the very control the DJ drives by hand.

use phairdj_core::macro_channels;
use phairdj_core::types::Deck;
use phairdj_core::TrackId;

use crate::config::{BLEND_BEATS, ECHO_BEATS, ECHO_CROSSFADE_BEATS, EQ_SWAP_BEATS};
use crate::{Macro, MacroAnchor, MacroEvent, BEATS_PER_BAR};

/// The document of a transition.
///
/// A built-in transition is an ordinary macro document: it is stored,
/// read and replayed like every other macro.
pub type TransitionMacro = Macro;

/// The name of the channel of the crossfader of the mixer.
///
/// The name comes from the curated channel set of the core crate, so
/// that a transition, a recorded macro and a macro an agent writes all
/// drive the same control (MACRO-008).
pub const CHANNEL_CROSSFADER: &str = macro_channels::CROSSFADER;

/// The name of the channel of the low band of the equaliser of a deck.
///
/// The deck is named by its place in the studio: 0 = deck A, 1 = deck
/// B.  The name comes from the curated channel set of the core crate, so
/// that the transition drives the same control as a macro an agent
/// writes (MACRO-008).
pub fn eq_low_channel(deck: u8) -> String {
    macro_channels::eq_low(u32::from(deck))
}

/// The name of the channel of the wet mix of the echo of a deck.
///
/// The name comes from the curated channel set of the core crate, so
/// that the transition drives the same control as a macro an agent
/// writes (MACRO-008).
pub fn echo_wet_channel(deck: u8) -> String {
    macro_channels::echo_wet(u32::from(deck))
}

/// A built-in transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionMode {
    /// The crossfader sweeps over sixteen beats.
    SmoothBlend,
    /// The low band of the decks swaps over sixteen beats.
    EqBassSwap,
    /// The echo of the outgoing deck opens and closes over eight beats.
    EchoOut,
}

impl TransitionMode {
    /// Every built-in mode, in the order the studio shows them.
    pub fn all() -> [TransitionMode; 3] {
        [
            TransitionMode::SmoothBlend,
            TransitionMode::EqBassSwap,
            TransitionMode::EchoOut,
        ]
    }

    /// The name of the mode, as the document of the macro carries it.
    pub fn label(&self) -> &'static str {
        match self {
            TransitionMode::SmoothBlend => "Smooth Blend",
            TransitionMode::EqBassSwap => "EQ Bass Swap",
            TransitionMode::EchoOut => "Echo Out",
        }
    }

    /// The identifier of the mode, as the document of the macro carries
    /// it.
    ///
    /// The identifier names the document and is stable, so that a
    /// transition of the studio is always the same transition.
    pub fn id(&self) -> &'static str {
        match self {
            TransitionMode::SmoothBlend => "transition-smooth-blend",
            TransitionMode::EqBassSwap => "transition-eq-bass-swap",
            TransitionMode::EchoOut => "transition-echo-out",
        }
    }

    /// The number of beats the transition lasts.
    pub fn beats(&self) -> u32 {
        match self {
            TransitionMode::SmoothBlend => BLEND_BEATS,
            TransitionMode::EqBassSwap => EQ_SWAP_BEATS,
            TransitionMode::EchoOut => ECHO_BEATS,
        }
    }
}

/// Build the macro of a built-in transition.
///
/// The target deck is the deck the crossfader moves towards: the deck
/// that comes in.  The other deck is the outgoing one, the deck that
/// leaves.  The crossfader of the studio runs from 0.0 (deck A) to 1.0
/// (deck B), so the sweep of the blend runs from 1.0 to 0.0 when deck
/// A is the target, and from 0.0 to 1.0 when deck B is the target.
///
/// The document is deterministic: two calls with the same mode and the
/// same target deck produce the same events.
pub fn build_transition_macro(mode: TransitionMode, target_deck: u8) -> TransitionMacro {
    // A deck the studio does not know falls back to the first one.
    let target = if target_deck <= 1 { target_deck } else { 0 };
    let outgoing = 1 - target;

    let mut events = match mode {
        TransitionMode::SmoothBlend => blend_events(target),
        TransitionMode::EqBassSwap => eq_swap_events(outgoing, target),
        TransitionMode::EchoOut => echo_events(outgoing, target),
    };

    // The order of the events is the order of their time, then the
    // order of their channel: two runs of the same transition emit the
    // same sequence (MACRO-008).
    events.sort_by(|left, right| {
        left.t_bar
            .partial_cmp(&right.t_bar)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.channel.cmp(&right.channel))
    });

    Macro::new(
        mode.id(),
        mode.label(),
        [unknown_track(), unknown_track()],
        MacroAnchor::bar(deck_of(outgoing), 0.0),
        events,
    )
}

/// The deck of the core crate that belongs to a place of the studio.
fn deck_of(index: u8) -> Deck {
    match index {
        1 => Deck::B,
        _ => Deck::A,
    }
}

/// The identifier of a track the transition does not know.
///
/// A built-in transition is not bound to a track: the tracks it names
/// are the empty ones, so that the document stays the same whatever
/// the DJ plays.
fn unknown_track() -> TrackId {
    TrackId::parse("00000000-0000-0000-0000-000000000000").expect("the empty identifier parses")
}

/// The two ends of the sweep of the crossfader.
///
/// The first value is the position the crossfader leaves, the second
/// the position it reaches.
fn crossfader_sweep(target: u8) -> (f32, f32) {
    if target == 0 {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    }
}

/// The position of a beat in bars.
fn beats_to_bars(beats: u32) -> f32 {
    beats as f32 / BEATS_PER_BAR
}

/// A value between two values.
fn lerp(from: f32, to: f32, position: f32) -> f32 {
    from + (to - from) * position
}

/// The events of the smooth blend.
///
/// The crossfader moves once per beat, so that the sweep is smooth
/// whatever the length of the tick of the interface.
fn blend_events(target: u8) -> Vec<MacroEvent> {
    let (from, to) = crossfader_sweep(target);

    (0..=BLEND_BEATS)
        .map(|step| {
            let position = step as f32 / BLEND_BEATS as f32;
            MacroEvent::new(
                beats_to_bars(step),
                CHANNEL_CROSSFADER,
                lerp(from, to, position),
            )
        })
        .collect()
}

/// The events of the bass swap.
///
/// The low band of the outgoing deck is taken away while the low band
/// of the incoming deck comes in; the crossfader sweeps with them, so
/// that the two decks trade their bass on the same beat.
fn eq_swap_events(outgoing: u8, target: u8) -> Vec<MacroEvent> {
    let (from, to) = crossfader_sweep(target);

    let mut events = Vec::with_capacity((EQ_SWAP_BEATS as usize + 1) * 3);

    for step in 0..=EQ_SWAP_BEATS {
        let position = step as f32 / EQ_SWAP_BEATS as f32;
        let bar = beats_to_bars(step);

        events.push(MacroEvent::new(
            bar,
            CHANNEL_CROSSFADER,
            lerp(from, to, position),
        ));
        events.push(MacroEvent::new(
            bar,
            eq_low_channel(outgoing),
            lerp(1.0, 0.0, position),
        ));
        events.push(MacroEvent::new(
            bar,
            eq_low_channel(target),
            lerp(0.0, 1.0, position),
        ));
    }

    events
}

/// The events of the echo out.
///
/// The echo of the outgoing deck opens over the first half of the
/// transition and closes again over the second half; the crossfader
/// cuts over in that second half, so that the room hears the echo of
/// the outgoing deck before the two decks have swapped.
fn echo_events(outgoing: u8, target: u8) -> Vec<MacroEvent> {
    let (from, to) = crossfader_sweep(target);
    let closing = ECHO_BEATS - ECHO_CROSSFADE_BEATS;

    let mut events = Vec::with_capacity(ECHO_BEATS as usize * 2 + 2);

    for step in 0..=ECHO_BEATS {
        let bar = beats_to_bars(step);

        let wet = if step <= ECHO_CROSSFADE_BEATS {
            lerp(0.0, 1.0, step as f32 / ECHO_CROSSFADE_BEATS as f32)
        } else {
            lerp(
                1.0,
                0.0,
                (step - ECHO_CROSSFADE_BEATS) as f32 / closing as f32,
            )
        };
        events.push(MacroEvent::new(bar, echo_wet_channel(outgoing), wet));

        if step >= ECHO_CROSSFADE_BEATS {
            let position = (step - ECHO_CROSSFADE_BEATS) as f32 / closing as f32;
            events.push(MacroEvent::new(
                bar,
                CHANNEL_CROSSFADER,
                lerp(from, to, position),
            ));
        }
    }

    events
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The value of a channel at a time of the macro.
    fn value_at(macro_: &Macro, channel: &str, t_bar: f32) -> Option<f32> {
        macro_
            .events
            .iter()
            .find(|event| event.channel == channel && (event.t_bar - t_bar).abs() < 1.0e-6)
            .map(|event| event.value)
    }

    #[test]
    fn the_smooth_blend_sweeps_the_crossfader_over_sixteen_beats() {
        let macro_ = build_transition_macro(TransitionMode::SmoothBlend, 1);
        assert_eq!(macro_.name, "Smooth Blend");
        assert_eq!(macro_.id, "transition-smooth-blend");
        assert!((macro_.duration_bars() - 4.0).abs() < 1.0e-6);
        assert_eq!(macro_.channels(), vec![CHANNEL_CROSSFADER.to_string()]);

        // Deck B is the target: the crossfader leaves deck A (0.0) and
        // reaches deck B (1.0).
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 0.0), Some(0.0));
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 4.0), Some(1.0));
    }

    #[test]
    fn the_smooth_blend_of_the_first_deck_sweeps_the_other_way() {
        let macro_ = build_transition_macro(TransitionMode::SmoothBlend, 0);
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 0.0), Some(1.0));
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 4.0), Some(0.0));
    }

    #[test]
    fn the_blend_moves_once_per_beat() {
        let macro_ = build_transition_macro(TransitionMode::SmoothBlend, 1);
        assert_eq!(macro_.event_count(), 17);
        for step in 0..=16 {
            let bar = step as f32 / 4.0;
            assert_eq!(
                value_at(&macro_, CHANNEL_CROSSFADER, bar),
                Some(step as f32 / 16.0)
            );
        }
    }

    #[test]
    fn the_bass_swap_moves_the_low_bands_of_both_decks() {
        let macro_ = build_transition_macro(TransitionMode::EqBassSwap, 1);
        assert_eq!(macro_.name, "EQ Bass Swap");
        assert!((macro_.duration_bars() - 4.0).abs() < 1.0e-6);

        // Deck A leaves: its low band goes from full to nothing, the
        // low band of deck B comes in the other way round.
        assert_eq!(value_at(&macro_, &eq_low_channel(0), 0.0), Some(1.0));
        assert_eq!(value_at(&macro_, &eq_low_channel(0), 4.0), Some(0.0));
        assert_eq!(value_at(&macro_, &eq_low_channel(1), 0.0), Some(0.0));
        assert_eq!(value_at(&macro_, &eq_low_channel(1), 4.0), Some(1.0));
    }

    #[test]
    fn the_bass_swap_sweeps_the_crossfader_with_the_bands() {
        let macro_ = build_transition_macro(TransitionMode::EqBassSwap, 1);
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 0.0), Some(0.0));
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 2.0), Some(0.5));
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 4.0), Some(1.0));
    }

    #[test]
    fn the_echo_out_opens_and_closes_the_echo_of_the_outgoing_deck() {
        let macro_ = build_transition_macro(TransitionMode::EchoOut, 1);
        assert_eq!(macro_.name, "Echo Out");
        assert!((macro_.duration_bars() - 2.0).abs() < 1.0e-6);

        let echo = echo_wet_channel(0);
        assert_eq!(value_at(&macro_, &echo, 0.0), Some(0.0));
        assert_eq!(value_at(&macro_, &echo, 1.0), Some(1.0));
        assert_eq!(value_at(&macro_, &echo, 2.0), Some(0.0));
    }

    #[test]
    fn the_echo_out_cuts_over_in_its_second_half() {
        let macro_ = build_transition_macro(TransitionMode::EchoOut, 1);
        // The crossfader waits for the echo, then cuts over in four
        // beats.
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 0.0), None);
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 1.0), Some(0.0));
        assert_eq!(value_at(&macro_, CHANNEL_CROSSFADER, 2.0), Some(1.0));
    }

    #[test]
    fn the_transitions_are_deterministic() {
        for mode in TransitionMode::all() {
            let first = build_transition_macro(mode, 1);
            let second = build_transition_macro(mode, 1);
            assert_eq!(first, second, "{mode:?} must be deterministic");
        }
    }

    #[test]
    fn the_events_of_a_transition_are_ordered() {
        for mode in TransitionMode::all() {
            let macro_ = build_transition_macro(mode, 0);
            for pair in macro_.events.windows(2) {
                assert!(
                    pair[0].t_bar <= pair[1].t_bar,
                    "{mode:?} must not go back in time"
                );
            }
        }
    }

    #[test]
    fn a_transition_knows_the_deck_it_leaves() {
        let macro_ = build_transition_macro(TransitionMode::SmoothBlend, 1);
        assert_eq!(macro_.anchor.deck(), Deck::A);
        let macro_ = build_transition_macro(TransitionMode::SmoothBlend, 0);
        assert_eq!(macro_.anchor.deck(), Deck::B);
    }

    #[test]
    fn a_transition_names_no_track() {
        let macro_ = build_transition_macro(TransitionMode::EchoOut, 0);
        let empty = TrackId::parse("00000000-0000-0000-0000-000000000000").expect("the id parses");
        assert_eq!(macro_.tracks[0], empty);
        assert_eq!(macro_.tracks[1], empty);
    }

    #[test]
    fn an_unknown_deck_falls_back_to_the_first_one() {
        let macro_ = build_transition_macro(TransitionMode::SmoothBlend, 7);
        let expected = build_transition_macro(TransitionMode::SmoothBlend, 0);
        assert_eq!(macro_, expected);
    }

    #[test]
    fn every_mode_names_itself() {
        for mode in TransitionMode::all() {
            assert!(!mode.label().is_empty());
            assert!(!mode.id().is_empty());
            assert!(mode.beats() > 0);
        }
    }

    #[test]
    fn the_channels_of_a_transition_are_the_curated_ones() {
        // The names of the channels of a transition come from the curated
        // set of the core crate, so that a transition drives the very
        // control a macro an agent writes drives (MACRO-008).
        assert_eq!(CHANNEL_CROSSFADER, macro_channels::CROSSFADER);
        assert_eq!(eq_low_channel(0), macro_channels::eq_low(0));
        assert_eq!(eq_low_channel(1), macro_channels::eq_low(1));
        assert_eq!(echo_wet_channel(0), macro_channels::echo_wet(0));
        assert_eq!(echo_wet_channel(1), macro_channels::echo_wet(1));

        for mode in TransitionMode::all() {
            for target in 0..=1u8 {
                let macro_ = build_transition_macro(mode, target);
                for channel in macro_.channels() {
                    assert!(
                        macro_channels::is_curated(&channel),
                        "{mode:?} drives the channel {channel}, which is not curated"
                    );
                }
            }
        }
    }
}
