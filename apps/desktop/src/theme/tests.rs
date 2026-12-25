// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! theme/tests.rs — the checks of the token set.
//!
//! The tests live in their own file so that the token module itself
//! stays readable.  They check what the interface promises: a dark
//! surface, a readable text and a distinguishable accent.

use super::*;

/// The threshold of the WCAG for a running text.
const TEXT_CONTRAST: f32 = 4.5;

#[test]
fn the_theme_is_dark() {
    assert!(
        relative_luminance(TOKENS.background) < 0.05,
        "the background must stay dark"
    );
    assert!(theme().palette().background == TOKENS.background);
}

#[test]
fn the_decks_have_their_own_colour() {
    assert_ne!(TOKENS.deck_a, TOKENS.deck_b);
    assert_eq!(TOKENS.deck_a, TOKENS.accent);
}

#[test]
fn the_running_text_is_readable_on_every_surface() {
    for surface in [
        TOKENS.background,
        TOKENS.surface,
        TOKENS.surface_raised,
        TOKENS.surface_hover,
        TOKENS.surface_striped,
    ] {
        let ratio = contrast_ratio(TOKENS.text, surface);
        assert!(
            ratio >= TEXT_CONTRAST,
            "the text is too quiet on {surface:?}: {ratio}"
        );
    }
}

#[test]
fn the_bright_text_is_readable_on_the_surfaces() {
    for surface in [TOKENS.background, TOKENS.surface, TOKENS.surface_raised] {
        let ratio = contrast_ratio(TOKENS.text_bright, surface);
        assert!(ratio >= TEXT_CONTRAST, "{surface:?}: {ratio}");
    }
}

#[test]
fn the_muted_text_is_readable_on_the_surfaces() {
    for surface in [TOKENS.background, TOKENS.surface, TOKENS.surface_raised] {
        let ratio = contrast_ratio(TOKENS.text_muted, surface);
        assert!(ratio >= TEXT_CONTRAST, "{surface:?}: {ratio}");
    }
}

#[test]
fn every_accent_and_status_colour_is_readable() {
    let colours = [
        TOKENS.deck_a,
        TOKENS.deck_b,
        TOKENS.accent,
        TOKENS.success,
        TOKENS.warning,
        TOKENS.danger,
        TOKENS.info,
    ];

    for color in colours {
        for surface in [TOKENS.background, TOKENS.surface, TOKENS.surface_raised] {
            let ratio = contrast_ratio(color, surface);
            assert!(
                ratio >= TEXT_CONTRAST,
                "{color:?} on {surface:?} is too quiet: {ratio}"
            );
        }
    }
}

#[test]
fn the_rows_of_the_table_stay_readable() {
    for striped in [false, true] {
        for hovered in [false, true] {
            for selected in [false, true] {
                let style = table_row_style(striped, hovered, selected)(&theme());
                let background = match style.background {
                    Some(Background::Color(color)) => color,
                    _ => panic!("a row always has a background"),
                };
                let ratio = contrast_ratio(TOKENS.text, background);
                assert!(
                    ratio >= TEXT_CONTRAST,
                    "row {striped}/{hovered}/{selected}: {ratio}"
                );
            }
        }
    }
}

#[test]
fn the_selected_row_wears_the_accent_of_the_interface() {
    // The row the keyboard moves over must be found at a glance: it
    // wears the accent of the interface as its border.
    let style = table_row_style(false, false, true)(&theme());

    assert_eq!(style.border.color, TOKENS.accent);
    assert_eq!(style.border.width, 1.0);

    // A row that is not selected keeps the quiet border of the table.
    let resting = table_row_style(false, false, false)(&theme());
    assert_eq!(resting.border.width, 0.0);
}

#[test]
fn the_badge_colours_are_readable_on_the_surface() {
    for badge in [
        StatusBadge::Neutral,
        StatusBadge::Success,
        StatusBadge::Warning,
        StatusBadge::Danger,
        StatusBadge::Info,
    ] {
        let ratio = contrast_ratio(badge.color(), TOKENS.surface);
        assert!(ratio >= TEXT_CONTRAST, "{}: {ratio}", badge.label());
    }
}

#[test]
fn the_primary_button_keeps_its_contrast_in_every_state() {
    let style = primary_button_style();
    for status in [
        button::Status::Active,
        button::Status::Hovered,
        button::Status::Pressed,
    ] {
        let button = style(&theme(), status);
        let background = match button.background {
            Some(Background::Color(color)) => color,
            _ => panic!("a button always has a background"),
        };
        let ratio = contrast_ratio(button.text_color, background);
        assert!(ratio >= TEXT_CONTRAST, "{status:?}: {ratio}");
    }
}

#[test]
fn the_open_panel_stands_out_from_the_closed_ones() {
    let active = chip_button_style(true)(&theme(), button::Status::Active);
    let inactive = chip_button_style(false)(&theme(), button::Status::Active);

    assert_ne!(active.text_color, inactive.text_color);
    assert_ne!(active.border.color, inactive.border.color);
    assert!(active.border.width > inactive.border.width);
}

#[test]
fn the_search_field_marks_the_focus_with_the_accent() {
    let style = text_input_style();
    let focused = style(&theme(), text_input::Status::Focused);
    assert_eq!(focused.border.color, TOKENS.accent);
    assert_eq!(focused.value, TOKENS.text_bright);
}

#[test]
fn the_contrast_ratio_of_black_and_white_is_the_maximum() {
    assert!((contrast_ratio(Color::WHITE, Color::BLACK) - 21.0).abs() < 0.01);
    assert!((contrast_ratio(Color::WHITE, Color::WHITE) - 1.0).abs() < 0.01);
}

#[test]
fn the_hot_cue_and_the_stem_colours_are_readable_on_the_surfaces() {
    for index in 0..8 {
        for color in [hot_cue_color(index), stem_color(index)] {
            for surface in [TOKENS.background, TOKENS.surface, TOKENS.surface_raised] {
                let ratio = contrast_ratio(color, surface);
                assert!(
                    ratio >= TEXT_CONTRAST,
                    "{color:?} on {surface:?} is too quiet: {ratio}"
                );
            }
        }
    }
}

#[test]
fn the_eight_hot_cue_pads_have_their_own_colour() {
    let colours = [
        hot_cue_color(0),
        hot_cue_color(1),
        hot_cue_color(2),
        hot_cue_color(3),
        hot_cue_color(4),
        hot_cue_color(5),
        hot_cue_color(6),
        hot_cue_color(7),
    ];

    for (index, color) in colours.iter().enumerate() {
        for (other, other_color) in colours.iter().enumerate() {
            if index != other {
                assert_ne!(color, other_color, "two pads share one colour");
            }
        }
    }
}
