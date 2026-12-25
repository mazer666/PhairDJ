// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/ending_alert.rs — the alert about a track that ends soon.
//!
//! A DJ has to know which deck ends soon, without looking for it: the
//! track that ends first is the one that has to be cued.  The alert
//! therefore stands in the mixer, between the two decks, and names the
//! deck and the time that is left: "DECK A ENDS IN 14s".
//!
//! The alert wears the danger colour of the token set, so it is read at
//! a glance, and it only appears while a deck really plays and the track
//! really ends within the threshold of the settings.
//!
//! The alert carries the gesture that rescues the set: when the other
//! deck waits with a track, the alert offers the blend into it — one
//! click starts that deck and sweeps the crossfader over to it.  A deck
//! that waits without a track cannot be blended into, so the alert says
//! what is missing instead of offering a gesture that cannot run.
//!
//! Every colour comes from the token set of the `theme` module.

use iced::widget::{button, column, container, text, Space};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, DECK_A, DECK_B};
use crate::theme::{self, TOKENS};

use super::deck::deck_accent;

/// The badges of the decks whose track ends soon.
///
/// The badges of both decks stand next to each other, so the DJ sees
/// which of the two tracks ends first.  A deck that does not end soon
/// contributes no badge.
pub(super) fn ending_alerts(state: &AppState) -> Element<'_, Message> {
    let mut badges = Vec::new();

    for deck in [DECK_A, DECK_B] {
        if let Some(label) = state.dj.ending_alert_text(deck) {
            badges.push(alert_row(state, deck, label));
        }
    }

    if badges.is_empty() {
        // No alert and no row: the mixer keeps the room of the alert for
        // the parts that always stand there.
        return Space::with_height(0.0).into();
    }

    // The badges stand above each other: the mixer column is narrow, and
    // the DJ reads the first badge — the track that ends first — first.
    column(badges)
        .spacing(6)
        .align_x(Alignment::Start)
        .width(Length::Fill)
        .into()
}

/// The badge of a deck and the gesture that rescues the set.
fn alert_row(state: &AppState, deck: u32, label: String) -> Element<'_, Message> {
    let badge = container(text(label).size(11).color(TOKENS.danger))
        .padding([4, 8])
        .style(theme::badge_style(theme::StatusBadge::Danger));

    // The deck that comes in is the other one.
    let target = if deck == DECK_A { DECK_B } else { DECK_A };
    let letter = if target == DECK_B { "B" } else { "A" };

    let action: Element<'_, Message> = if state.dj.deck(target).is_loaded() {
        // The other deck waits with a track: the rescue is one click.
        button(
            text(format!("BLEND → {letter}"))
                .size(10)
                .color(deck_accent(target)),
        )
        .on_press(Message::Dj(DjMessage::RescueBlend {
            from_deck: deck as usize,
        }))
        .style(theme::deck_load_button_style(deck_accent(target)))
        .into()
    } else {
        // The other deck waits without a track: the studio names what
        // is missing instead of offering a blend that cannot run.
        text(format!("LOAD {letter} — NO TRACK ON {letter}"))
            .size(10)
            .color(TOKENS.text_muted)
            .into()
    };

    // The gesture stands under the badge: the mixer column is narrow,
    // and the badge has to stay readable in one line.
    column![badge, action]
        .spacing(4)
        .align_x(Alignment::Start)
        .into()
}
