// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/tempo.rs — the tempo strip of a deck.
//!
//! The strip stands at the outer edge of a deck: the sync, the tempo of
//! the track, the tempo fader, the nudges, the key lock and the range of
//! the fader.  The fader stands upright, so the strip reads like the
//! pitch fader of a turntable and the two decks mirror each other.

use iced::widget::{button, column, row, text, vertical_slider};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::DjMessage;
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The width of the tempo strip.
pub(crate) const TEMPO_STRIP_WIDTH: f32 = 72.0;

/// The height of the tempo fader.
const TEMPO_FADER_HEIGHT: f32 = 126.0;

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
    let sync = button(text("SYNC").size(10).color(if deck.sync_locked {
        TOKENS.background
    } else {
        accent
    }))
    .on_press(Message::Dj(DjMessage::SyncDeck(index as usize)))
    .style(theme::toggle_button_style(deck.sync_locked, accent))
    .width(Length::Fill);

    // The key lock (master tempo): with the lock engaged the tempo
    // fader changes the tempo of the track without changing its musical
    // key (DECK-006).
    let key_lock = button(text("KEY LOCK").size(9).color(if deck.key_lock {
        TOKENS.background
    } else {
        accent
    }))
    .on_press(Message::Dj(DjMessage::ToggleKeyLock(index as usize)))
    .style(theme::toggle_button_style(deck.key_lock, accent))
    .width(Length::Fill);

    // The button that switches the range of the tempo fader.
    let range = button(
        text(format!("±{:.0}%", deck.pitch_range_pct))
            .size(9)
            .color(accent),
    )
    .on_press(Message::Dj(DjMessage::CyclePitchRange { deck: index }))
    .style(theme::secondary_button_style())
    .width(Length::Fill);

    let tap = button(text("TAP").size(9))
        .on_press(Message::Dj(DjMessage::TapBpm(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    // The half and the double of the tempo: the two ways to reach a
    // tempo without touching the beatgrid.
    let halve = button(text("\u{00bd}\u{00d7}").size(9))
        .on_press(Message::Dj(DjMessage::HalveBpm { deck: index }))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    let double = button(text("2\u{00d7}").size(9))
        .on_press(Message::Dj(DjMessage::DoubleBpm { deck: index }))
        .style(theme::secondary_button_style())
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

    let nudge_down = button(text("-").size(12))
        .on_press(Message::Dj(DjMessage::NudgeTempo {
            deck: index,
            delta: -crate::dj::TEMPO_NUDGE,
        }))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    let nudge_up = button(text("+").size(12))
        .on_press(Message::Dj(DjMessage::NudgeTempo {
            deck: index,
            delta: crate::dj::TEMPO_NUDGE,
        }))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    // A speed outside of the pitch range is shown at the end of the
    // fader; the label says so, so the position is never a surprise.
    let beyond: Element<'_, Message> = if deck.is_outside_pitch_range() {
        text(format!("±{:.0}%", deck.pitch_range_pct))
            .size(8)
            .color(TOKENS.warning)
            .into()
    } else {
        text("").size(8).into()
    };

    column![
        sync,
        text(bpm).size(12).color(TOKENS.text_bright),
        text(percentage).size(10).color(TOKENS.text_muted),
        fader,
        row![nudge_down, nudge_up].spacing(4),
        beyond,
        row![tap, halve, double].spacing(4),
        key_lock,
        range,
    ]
    .spacing(4)
    .align_x(Alignment::Center)
    .width(Length::Fixed(TEMPO_STRIP_WIDTH))
    .into()
}
