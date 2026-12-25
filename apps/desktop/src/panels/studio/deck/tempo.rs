// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/tempo.rs — the tempo strip of a deck.
//!
//! The strip stands at the outer edge of a deck: the sync, the tempo of
//! the track, the tempo fader, the nudges, the key lock and the range of
//! the fader.  The fader stands upright, so the strip reads like the
//! pitch fader of a turntable and the two decks mirror each other.

use iced::widget::{button, column, horizontal_space, row, vertical_slider};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::DjMessage;
use crate::panels::labels::{label_padding, one_line};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The width of the tempo strip.
///
/// The strip is wide enough for its longest label: **KEY LOCK** and the
/// range of the pitch fader stand on one line, and the half and the
/// double of the tempo stand next to each other.  The strip is the
/// outer edge of a deck, so every pixel of it counts: it stays as narrow
/// as its labels allow.
pub(crate) const TEMPO_STRIP_WIDTH: f32 = 72.0;

/// The height of the tempo fader.
const TEMPO_FADER_HEIGHT: f32 = 60.0;

/// The gap between the rows of the tempo strip.
const TEMPO_SPACING: f32 = 4.0;

/// The height of the tempo strip.
///
/// The strip is the sum of its rows: the sync button and the range of
/// the pitch, the readouts of the tempo, the fader, the nudges, the tap
/// with the half and the double of the tempo, and the key lock.
///
/// The heights of the rows of text and of the buttons are estimates:
/// they guard the budget of the studio, they do not measure the window.
pub(crate) const TEMPO_STRIP_HEIGHT: f32 = crate::panels::studio::layout::BUTTON_HEIGHT
    + crate::panels::studio::layout::TEXT_HEIGHT
    + TEMPO_FADER_HEIGHT
    + crate::panels::studio::layout::BUTTON_HEIGHT
    + crate::panels::studio::layout::SMALL_BUTTON_HEIGHT
    + crate::panels::studio::layout::SMALL_BUTTON_HEIGHT
    + TEMPO_SPACING * 5.0;

/// The tempo strip of a deck.
pub(super) fn tempo_strip(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let bpm = if deck.bpm > 0.0 {
        format!("{:.1}", deck.bpm)
    } else {
        "--.-".to_string()
    };

    let percentage = format!("{:+.1}%", (deck.tempo_ratio - 1.0) * 100.0);

    // The sync of the deck: the button latches while the deck follows the
    // other deck, so the DJ sees at a glance that the two decks are
    // locked (DECK-005).
    let sync = button(one_line("SYNC").size(10).color(if deck.sync_locked {
        TOKENS.background
    } else {
        accent
    }))
    .on_press(Message::Dj(DjMessage::SyncDeck(index as usize)))
    .style(theme::toggle_button_style(deck.sync_locked, accent))
    .padding(label_padding())
    .width(Length::Fill);

    // The key lock (master tempo): with the lock engaged the tempo
    // fader changes the tempo of the track without changing its musical
    // key (DECK-006).
    let key_lock = button(one_line("KEY LOCK").size(9).color(if deck.key_lock {
        TOKENS.background
    } else {
        accent
    }))
    .on_press(Message::Dj(DjMessage::ToggleKeyLock(index as usize)))
    .style(theme::toggle_button_style(deck.key_lock, accent))
    .padding(label_padding())
    .width(Length::Fill);

    // The button that switches the range of the tempo fader.
    let range = button(
        one_line(format!("±{:.0}%", deck.pitch_range_pct))
            .size(9)
            .color(accent),
    )
    .on_press(Message::Dj(DjMessage::CyclePitchRange { deck: index }))
    .style(theme::secondary_button_style())
    .padding(label_padding())
    .width(Length::Fill);

    // The tap of the tempo stands on a row of its own: the word fits in
    // the strip without being broken into three lines.
    let tap = button(one_line("TAP").size(9))
        .on_press(Message::Dj(DjMessage::TapBpm(index as usize)))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fill);

    // The half and the double of the tempo: the two ways to reach a
    // tempo without touching the beatgrid.  They stand next to the tap,
    // so the strip stays low.
    let halve = button(one_line("\u{00bd}\u{00d7}").size(9))
        .on_press(Message::Dj(DjMessage::HalveBpm { deck: index }))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fill);

    let double = button(one_line("2\u{00d7}").size(9))
        .on_press(Message::Dj(DjMessage::DoubleBpm { deck: index }))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fill);

    // The tempo fader covers the pitch range of the deck: a narrow
    // range gives the fine beatmatching, a wide range reaches the
    // tracks that are far apart in tempo.
    let (fader_min, fader_max) = deck.fader_bounds();

    let fader = vertical_slider::VerticalSlider::new(
        fader_min..=fader_max,
        deck.fader_position(),
        move |ratio| Message::Dj(DjMessage::SetTempo { deck: index, ratio }),
    )
    .step(0.001_f32)
    .style(theme::slider_style(accent))
    .width(24.0)
    .height(Length::Fixed(TEMPO_FADER_HEIGHT));

    let nudge_down = button(one_line("-").size(12))
        .on_press(Message::Dj(DjMessage::NudgeTempo {
            deck: index,
            delta: -crate::dj::TEMPO_NUDGE,
        }))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fill);

    let nudge_up = button(one_line("+").size(12))
        .on_press(Message::Dj(DjMessage::NudgeTempo {
            deck: index,
            delta: crate::dj::TEMPO_NUDGE,
        }))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fill);

    // A speed outside of the pitch range is shown at the end of the
    // fader; the label says so, so the position is never a surprise.
    let beyond: Element<'_, Message> = if deck.is_outside_pitch_range() {
        one_line(format!("±{:.0}%", deck.pitch_range_pct))
            .size(8)
            .color(TOKENS.warning)
            .into()
    } else {
        one_line("").size(8).into()
    };

    column![
        // The sync button and the range of the pitch share a row: the
        // strip is the outer edge of a deck and stays low.
        row![sync, range].spacing(4),
        row![
            one_line(bpm).size(12).color(TOKENS.text_bright),
            horizontal_space(),
            one_line(percentage).size(9).color(TOKENS.text_muted),
        ]
        .spacing(4),
        fader,
        row![nudge_down, nudge_up].spacing(4),
        beyond,
        row![tap, halve, double].spacing(4),
        key_lock,
    ]
    .spacing(TEMPO_SPACING)
    .align_x(Alignment::Center)
    .width(Length::Fixed(TEMPO_STRIP_WIDTH))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The width a character of the interface font takes at the size of
    /// the labels of the strip.
    ///
    /// The estimate is deliberately generous: the test guards the strip
    /// against a width that is too small for its longest label, it does
    /// not measure the font.
    const CHARACTER_WIDTH: f32 = 6.0;

    /// The padding the label of a button of the strip carries.
    const LABEL_PADDING: f32 = 8.0;

    #[test]
    fn the_strip_is_wide_enough_for_its_longest_label() {
        // The longest label of the strip is the one of the key lock.
        let needed = "KEY LOCK".chars().count() as f32 * CHARACTER_WIDTH + LABEL_PADDING;

        assert!(
            TEMPO_STRIP_WIDTH >= needed,
            "the tempo strip is {TEMPO_STRIP_WIDTH} px wide, but the label needs {needed} px"
        );
    }

    #[test]
    fn the_half_and_the_double_stand_next_to_each_other() {
        // The two buttons share a row of the strip: the row needs the
        // room of both of them and of the gap between them.
        let needed = 2.0 * 24.0 + 4.0;

        assert!(
            TEMPO_STRIP_WIDTH >= needed,
            "the tempo strip is {TEMPO_STRIP_WIDTH} px wide, but the two buttons need {needed} px"
        );
    }
}
