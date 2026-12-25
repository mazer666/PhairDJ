// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/harmonic_badge.rs — the harmonic badge between the decks.
//!
//! The badge sits in the centre of the studio, between deck A and deck
//! B, and names the relation of the two keys: "8A ↔ 9A HARMONIC" when
//! the tracks fit together, "8A ↔ 2B CLASH" when they do not.
//!
//! A deck without a known key shows no badge at all: the studio never
//! claims a relation it cannot know.
//!
//! The badge is also the switch of the harmonic filter of the library:
//! a click filters the library by the keys on the decks.
//!
//! Beside the badge sits the "match" button: it filters the library and
//! the quick library by the key of the deck that has the focus, so that
//! the DJ sees the tracks that go with the track he mixes with.

use iced::widget::{button, column, container, text, Space};
use iced::{Alignment, Color, Element, Length};

use crate::app::{AppState, Message};
use crate::camelot::CamelotKey;
use crate::dj::HarmonicRelation;
use crate::theme::{self, TOKENS};

/// The badge of the harmonic relation between the two decks.
///
/// The badge is empty when one of the decks has no track with a known
/// key: the studio never claims a relation it cannot know.
pub fn harmonic_badge(state: &AppState) -> Element<'_, Message> {
    let Some(badge) = state.dj.harmonic_badge() else {
        // No relation and no badge: the row of the mixer keeps the room
        // of the badge for the button of the match.
        return Space::with_height(0.0).into();
    };

    let color = relation_color(badge.relation);

    let label = button(text(badge.label()).size(10).color(color))
        .on_press(Message::ToggleHarmonicFilter)
        .style(theme::chip_button_style(state.harmonic_filter))
        .width(Length::Fill);

    let hint = text(hint_of(state)).size(9).color(TOKENS.text_muted);

    container(column![label, hint].spacing(3).align_x(Alignment::Center))
        .padding(4)
        .width(Length::Fill)
        .into()
}

/// The button that filters the library by the key of the focused deck.
///
/// The button is the "match" of the studio: it narrows the library and
/// the quick library down to the tracks that fit to the key of the deck
/// that has the focus.  Without a known key on the focused deck the
/// button cannot decide anything, so it stays quiet and says why.
pub fn match_button(state: &AppState) -> Element<'_, Message> {
    let code = focused_deck_code(state);

    let label = if state.focused_key_filter {
        "FILTER \u{25cf}"
    } else {
        "MATCH"
    };

    let button = button(text(label).size(10))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    let button = match match_button_message(state) {
        Some(message) => button.on_press(message),
        None => button,
    };

    let hint = match code {
        Some(code) => text(format!("match {code}"))
            .size(9)
            .color(TOKENS.text_muted),
        None => text("no key on the focused deck")
            .size(9)
            .color(TOKENS.text_subtle),
    };

    container(column![button, hint].spacing(3).align_x(Alignment::Center))
        .padding(4)
        .width(Length::Fill)
        .into()
}

/// The message the match button sends.
///
/// The answer is `None` when the focused deck carries no track with a
/// known key: the filter would have no reference and could not decide
/// which tracks fit, so the button stays quiet.
pub fn match_button_message(state: &AppState) -> Option<Message> {
    state
        .dj
        .focused_deck_key()
        .map(|_| Message::ToggleFocusedKeyFilter)
}

/// The code of the wheel of the key on the focused deck.
///
/// The answer is `None` when the focused deck carries no track, or a
/// track whose key the library does not know.
fn focused_deck_code(state: &AppState) -> Option<String> {
    let key = state.dj.focused_deck_key()?;
    CamelotKey::parse(key).map(|key| key.format())
}

/// The colour of a relation.
///
/// The colours come from the token set: a relation that fits wears the
/// colour of a good state, a contrast wears the colour of a state that
/// needs attention.
fn relation_color(relation: HarmonicRelation) -> Color {
    if relation.is_compatible() {
        TOKENS.success
    } else {
        TOKENS.warning
    }
}

/// The hint under the badge.
///
/// The hint names the effect of the click: the badge filters the library
/// by the keys on the decks.
fn hint_of(state: &AppState) -> &'static str {
    if state.harmonic_filter {
        "library filtered by key"
    } else {
        "filter library by key"
    }
}
