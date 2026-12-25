// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the harmonic relation between the two decks.
//!
//! They cover the four relations of the wheel — the same key, the
//! relative pair, the neighbour and the contrast — and the case of a
//! deck whose key the library does not know.

use super::harmonic::{harmonic_badge, HarmonicBadge, HarmonicRelation};

use crate::camelot::CamelotKey;

/// The badge between two keys.
fn badge(deck_a: Option<&str>, deck_b: Option<&str>) -> Option<HarmonicBadge> {
    harmonic_badge(deck_a, deck_b)
}

/// The relation between two keys.
fn relation(deck_a: &str, deck_b: &str) -> HarmonicRelation {
    badge(Some(deck_a), Some(deck_b))
        .expect("both keys are readable")
        .relation
}

#[test]
fn the_same_key_on_both_decks_is_the_same_key() {
    assert_eq!(relation("8A", "8A"), HarmonicRelation::SameKey);
    assert_eq!(relation("Am", "Am"), HarmonicRelation::SameKey);

    // The two spellings of one key are the same key.
    assert_eq!(relation("Am", "8A"), HarmonicRelation::SameKey);
    assert_eq!(relation("C", "8B"), HarmonicRelation::SameKey);
}

#[test]
fn the_relative_major_and_the_relative_minor_share_their_hour() {
    assert_eq!(
        relation("8A", "8B"),
        HarmonicRelation::RelativeMajorMinor
    );
    assert_eq!(
        relation("8B", "8A"),
        HarmonicRelation::RelativeMajorMinor
    );
    assert_eq!(relation("Am", "C"), HarmonicRelation::RelativeMajorMinor);
}

#[test]
fn the_neighbour_of_the_wheel_is_adjacent() {
    assert_eq!(relation("8A", "9A"), HarmonicRelation::Adjacent);
    assert_eq!(relation("9A", "8A"), HarmonicRelation::Adjacent);
    assert_eq!(relation("8B", "9B"), HarmonicRelation::Adjacent);
}

#[test]
fn the_wheel_wraps_around_between_the_twelve_and_the_one() {
    assert_eq!(relation("12A", "1A"), HarmonicRelation::Adjacent);
    assert_eq!(relation("1A", "12A"), HarmonicRelation::Adjacent);
    assert_eq!(relation("12B", "1B"), HarmonicRelation::Adjacent);
}

#[test]
fn the_keys_that_are_far_apart_are_a_contrast() {
    assert_eq!(relation("8A", "2B"), HarmonicRelation::Contrast);
    assert_eq!(relation("8A", "10A"), HarmonicRelation::Contrast);
    assert_eq!(relation("3B", "9B"), HarmonicRelation::Contrast);

    // A different mode on the neighbouring hour does not fit either.
    assert_eq!(relation("8A", "9B"), HarmonicRelation::Contrast);
}

#[test]
fn a_deck_without_a_key_has_no_relation_to_the_other_one() {
    assert!(badge(None, Some("8A")).is_none());
    assert!(badge(Some("8A"), None).is_none());
    assert!(badge(None, None).is_none());

    // A key that cannot be read is a key the studio does not know.
    assert!(badge(Some(""), Some("8A")).is_none());
    assert!(badge(Some("8A"), Some("Blue Monday")).is_none());
}

#[test]
fn the_badge_names_both_keys_of_the_wheel() {
    let badge = badge(Some("8A"), Some("9A")).expect("both keys are readable");

    assert_eq!(badge.deck_a, "8A");
    assert_eq!(badge.deck_b, "9A");
    assert_eq!(badge.label(), "8A ↔ 9A HARMONIC");
}

#[test]
fn the_badge_of_a_contrast_names_the_clash() {
    let badge = badge(Some("8A"), Some("2B")).expect("both keys are readable");

    assert_eq!(badge.label(), "8A ↔ 2B CLASH");
}

#[test]
fn the_relations_that_fit_are_the_ones_the_library_counts_as_a_match() {
    // The badge and the smart crates of the library speak about the same
    // wheel: what one calls a fit, the other must call a fit too.
    assert!(HarmonicRelation::SameKey.is_compatible());
    assert!(HarmonicRelation::RelativeMajorMinor.is_compatible());
    assert!(HarmonicRelation::Adjacent.is_compatible());
    assert!(!HarmonicRelation::Contrast.is_compatible());

    for hour_a in 1..=12 {
        for letter_a in ["A", "B"] {
            for hour_b in 1..=12 {
                for letter_b in ["A", "B"] {
                    let first = format!("{hour_a}{letter_a}");
                    let second = format!("{hour_b}{letter_b}");

                    let key_a = CamelotKey::parse(&first).expect("the key is readable");
                    let key_b = CamelotKey::parse(&second).expect("the key is readable");

                    assert_eq!(
                        relation(&first, &second).is_compatible(),
                        key_a.is_harmonically_compatible_with(&key_b),
                        "{first} and {second} must agree with the wheel of the library"
                    );
                }
            }
        }
    }
}
