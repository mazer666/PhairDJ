// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/decks_row.rs — the row of the decks of the studio.
//!
//! The row carries deck A, the mixer and deck B.  It keeps the width it
//! needs: a deck never gives up its tempo strip, its platter or its
//! channel strip, so no label of the studio is broken by the edge of the
//! window.
//!
//! When the window is narrower than the row, the row scrolls sideways
//! instead of being cut away: the tempo strip of the second deck stays
//! reachable.  The row scrolls sideways only — the wheel of the mouse
//! still moves the studio up and down, and the row moves sideways with a
//! swipe of the trackpad, with the shift key and with the scrollbar under
//! it.
//!
//! The row keeps the height of its content: a deck is never cut, the
//! mixer keeps its panic mute, and the tabs of the drawer of a deck
//! (CUES, FX, LOOPS, GRID, STEMS) stay whole.  A row that is taller than
//! the window scrolls with the studio around it; a row that is cut would
//! hide a control of the DJ (Wave 50).
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{container, row, scrollable};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DECK_A, DECK_B};
use crate::theme;

use super::deck::deck_view;
use super::mixer_view;

/// The space between a deck and the mixer.
///
/// The gap keeps the decks and the mixer apart: the parts of a deck that
/// stand at its inner edge stay clear of the mixer.
pub(crate) const STUDIO_COLUMN_SPACING: f32 = 8.0;

/// The width of the row of the decks.
///
/// The row carries the two decks and the mixer.  It never becomes
/// narrower than this: a deck keeps its tempo strip, its platter and its
/// channel strip whole, and the mixer keeps the room of its faders.
pub(crate) const STUDIO_ROW_WIDTH: f32 = 2.0 * super::deck::DECK_WIDTH
    + super::MIXER_BODY_WIDTH
    + super::MIXER_CARD_PADDING * 2.0
    + STUDIO_COLUMN_SPACING * 2.0;

/// The band under the row of the decks.
///
/// The scrollbar of the row floats over the content, so the band keeps
/// it away from the controls of the decks.
pub(crate) const DECKS_SCROLLBAR_BAND: f32 = 14.0;

/// The row of the decks: deck A, the mixer and deck B.
///
/// The row keeps the width it needs.  When the window is narrower than
/// the studio, the row scrolls sideways instead of being cut away: the
/// tempo strip of the second deck stays reachable, and no label of a
/// deck is broken by the edge of the window.
///
/// The row keeps the height of its content as well: nothing of a deck
/// and nothing of the mixer is cut away.  The row only scrolls sideways,
/// so the wheel of the mouse moves the studio and not the row.
pub(super) fn view(state: &AppState) -> Element<'_, Message> {
    let decks = row![
        deck_view(state, DECK_A),
        mixer_view(state),
        deck_view(state, DECK_B),
    ]
    .spacing(STUDIO_COLUMN_SPACING)
    .align_y(Alignment::Start)
    .width(Length::Fixed(STUDIO_ROW_WIDTH));

    // The band under the row belongs to the scrollbar: the scrollbar
    // floats over the content of the row, and the band keeps it away
    // from the controls of the decks.
    let content = container(decks)
        .padding(iced::padding::Padding::new(0.0).bottom(DECKS_SCROLLBAR_BAND))
        .width(Length::Fixed(STUDIO_ROW_WIDTH));

    // The row scrolls sideways only, and it keeps the height of its
    // content: a deck is never cut, and the mixer keeps its panic mute.
    // The scrollbar appears only when the row is wider than the window.
    scrollable(content)
        .direction(Direction::Horizontal(Scrollbar::new()))
        .width(Length::Fill)
        .height(Length::Shrink)
        .style(theme::scrollable_style())
        .into()
}
