// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Tests of the curated set of the macro channels.
//!
//! The tests live in their own file, so that the vocabulary itself stays
//! readable and short (CODE-001).  They see the module through `super`,
//! because the vocabulary is the single source of truth of the channels.

use super::*;

#[test]
fn the_crossfader_is_one_of_the_channels() {
    assert!(is_curated(CROSSFADER));
    assert_eq!(names().first().map(String::as_str), Some(CROSSFADER));
}

#[test]
fn every_control_of_every_deck_is_a_channel() {
    for deck in 0..DECKS {
        assert!(is_curated(&fader(deck)));
        assert!(is_curated(&trim(deck)));
        assert!(is_curated(&filter(deck)));
        assert!(is_curated(&filter_resonance(deck)));
        assert!(is_curated(&echo_wet(deck)));
        assert!(is_curated(&flanger_wet(deck)));
        assert!(is_curated(&phaser_wet(deck)));
        for band in 0..EQ_BANDS {
            assert!(is_curated(&eq_band(deck, band)));
        }
    }
}

#[test]
fn the_names_of_the_channels_are_stable() {
    assert_eq!(fader(0), "deck.0.fader");
    assert_eq!(trim(1), "deck.1.trim");
    assert_eq!(filter(0), "deck.0.filter");
    assert_eq!(filter_resonance(0), "deck.0.filter_resonance");
    assert_eq!(filter_resonance(1), "deck.1.filter_resonance");
    assert_eq!(eq_band(0, 0), "deck.0.eq.low");
    assert_eq!(eq_band(0, 1), "deck.0.eq.mid");
    assert_eq!(eq_band(0, 2), "deck.0.eq.high");
    assert_eq!(echo_wet(1), "deck.1.fx.echo.wet");
    assert_eq!(flanger_wet(0), "deck.0.fx.flanger.wet");
    assert_eq!(phaser_wet(1), "deck.1.fx.phaser.wet");
}

#[test]
fn a_channel_outside_the_set_is_not_one() {
    assert!(!is_curated("deck.2.fader"));
    assert!(!is_curated("deck.0.eq.bass"));
    assert!(!is_curated("master.gain"));
    assert!(!is_curated(""));
}

#[test]
fn the_name_of_a_control_leads_back_to_the_control() {
    for channel in channels() {
        assert_eq!(MacroControl::parse(&channel.name), Some(channel.control));
    }
}

#[test]
fn the_resonance_of_the_filter_of_a_deck_is_a_channel() {
    // The resonance is a control of the studio since the mixer of the
    // engine carries it; the curated set has to know it, or an agent
    // cannot write a macro that drives it (PLUG-007).
    for deck in 0..DECKS {
        let channel = find(&filter_resonance(deck)).expect("the channel is curated");
        assert_eq!(channel.scope, MacroChannelScope::Deck { deck });
        assert_eq!(channel.range.min, 0.5);
        assert_eq!(channel.range.max, 10.0);
    }
}

#[test]
fn the_range_of_the_resonance_holds_the_values_of_the_engine() {
    assert!(accepts(&filter_resonance(0), 0.5));
    assert!(accepts(&filter_resonance(1), 10.0));
    assert!(accepts(
        &filter_resonance(0),
        std::f64::consts::FRAC_1_SQRT_2
    ));
    assert!(!accepts(&filter_resonance(0), 0.4999));
    assert!(!accepts(&filter_resonance(0), 10.0001));
}

#[test]
fn the_ranges_of_the_channels_are_the_ones_of_the_studio() {
    assert_eq!(range_of(CROSSFADER).expect("range").min, 0.0);
    assert_eq!(range_of(CROSSFADER).expect("range").max, 1.0);
    assert_eq!(range_of(&fader(0)).expect("range").max, 1.0);
    assert_eq!(range_of(&trim(0)).expect("range").min, 0.25);
    assert_eq!(range_of(&trim(0)).expect("range").max, 2.0);
    assert_eq!(range_of(&filter(0)).expect("range").min, -1.0);
    assert_eq!(range_of(&filter(0)).expect("range").max, 1.0);
    assert_eq!(range_of(&eq_band(0, 0)).expect("range").max, 2.0);
    assert_eq!(range_of(&echo_wet(0)).expect("range").max, 1.0);
    assert_eq!(range_of(&flanger_wet(0)).expect("range").min, 0.0);
    assert_eq!(range_of(&phaser_wet(0)).expect("range").max, 1.0);
}

#[test]
fn the_scope_of_a_channel_says_where_it_lives() {
    assert_eq!(scope_of(CROSSFADER), Some(MacroChannelScope::Mixer));
    assert_eq!(
        scope_of(&fader(1)),
        Some(MacroChannelScope::Deck { deck: 1 })
    );
    assert_eq!(scope_of("master.gain"), None);
}

#[test]
fn a_channel_outside_the_set_accepts_nothing() {
    assert!(!accepts("master.gain", 0.5));
    assert_eq!(range_of("master.gain"), None);
}

#[test]
fn the_sweep_of_the_filter_may_be_negative() {
    // The sweep is bipolar: a low-pass at the bottom of the sweep is a
    // negative value.
    assert!(accepts(&filter(0), -1.0));
    assert!(accepts(&filter(1), -0.5));
    assert!(!accepts(&filter(0), -1.5));
}

#[test]
fn a_deck_the_studio_does_not_have_drives_nothing() {
    assert_eq!(parse_control("deck.2.filter_resonance"), None);
    assert_eq!(parse_control("deck.0.eq.bass"), None);
    assert_eq!(parse_control("deck.0.fx.reverb.wet"), None);
}

#[test]
fn the_low_band_of_the_equaliser_is_a_channel() {
    // The low band is the one the built-in transition *EQ Bass Swap*
    // trades between the decks, so it has a name of its own.
    assert_eq!(eq_low(0), "deck.0.eq.low");
    assert_eq!(eq_low(1), eq_band(1, EQ_BAND_LOW));
    assert!(is_curated(&eq_low(0)));
}

#[test]
fn the_places_of_the_bands_are_stable() {
    assert_eq!(EQ_BAND_LOW, 0);
    assert_eq!(EQ_BAND_MID, 1);
    assert_eq!(EQ_BAND_HIGH, 2);
    assert_eq!(EQ_BANDS, 3);
}

#[test]
fn the_table_holds_every_channel_once() {
    let all = names();
    let mut sorted = all.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(all.len(), sorted.len());
    assert_eq!(all.len(), 1 + (DECKS * (4 + 1 + 2 + EQ_BANDS)) as usize);
}

#[test]
fn the_modulated_effects_of_the_rack_are_channels() {
    // The flanger and the phaser are effects of the rack of a deck, so
    // a macro an agent writes has to be able to drive them (PLUG-007).
    for deck in 0..DECKS {
        assert_eq!(
            scope_of(&flanger_wet(deck)),
            Some(MacroChannelScope::Deck { deck })
        );
        assert_eq!(
            scope_of(&phaser_wet(deck)),
            Some(MacroChannelScope::Deck { deck })
        );
        assert!(accepts(&flanger_wet(deck), 0.0));
        assert!(accepts(&phaser_wet(deck), 1.0));
        assert!(!accepts(&flanger_wet(deck), 1.01));
        assert!(!accepts(&phaser_wet(deck), -0.01));
    }
}

#[test]
fn the_names_of_the_modulated_effects_lead_back_to_their_control() {
    assert_eq!(
        parse_control(&flanger_wet(0)),
        Some(MacroControl::FxFlangerWet { deck: 0 })
    );
    assert_eq!(
        parse_control(&phaser_wet(1)),
        Some(MacroControl::FxPhaserWet { deck: 1 })
    );
}

#[test]
fn a_value_out_of_the_range_is_clamped_into_it() {
    let range = range_of(&filter_resonance(0)).expect("range");
    assert_eq!(range.clamp(0.1), 0.5);
    assert_eq!(range.clamp(99.0), 10.0);
    assert_eq!(range.clamp(4.5), 4.5);
    assert_eq!(range.clamp(f32::NAN), 0.5);
}

#[test]
fn the_sentence_of_the_ranges_names_the_resonance() {
    // The schema of the tool `create_macro` tells the agent the range
    // of every channel; the sentence is built from the table, so it
    // cannot drift away from the ranges the bridge enforces.
    let sentence = value_ranges_description();
    assert!(sentence.contains("deck.N.filter_resonance"));
    assert!(sentence.contains("0.5 … 10"));
    assert!(sentence.contains("crossfader"));
    assert!(!sentence.contains("deck.0"), "the decks are written as N");
}
