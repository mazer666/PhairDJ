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
//! Every colour comes from the token set of the `theme` module.

use iced::widget::{column, container, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DECK_A, DECK_B};
use crate::theme::{self, TOKENS};

/// The badges of the decks whose track ends soon.
///
/// The badges of both decks stand next to each other, so the DJ sees
/// which of the two tracks ends first.  A deck that does not end soon
/// contributes no badge.
pub(super) fn ending_alerts(state: &AppState) -> Element<'_, Message> {
    let mut badges = Vec::new();

    for deck in [DECK_A, DECK_B] {
        if let Some(label) = state.dj.ending_alert_text(deck) {
            badges.push(
                container(text(label).size(11).color(TOKENS.danger))
                    .padding([4, 8])
                    .style(theme::badge_style(theme::StatusBadge::Danger))
                    .into(),
            );
        }
    }

    if badges.is_empty() {
        return container(text("").size(11)).width(Length::Fill).into();
    }

    // The badges stand above each other: the mixer column is narrow, and
    // the DJ reads the first badge — the track that ends first — first.
    column(badges)
        .spacing(6)
        .align_x(Alignment::Start)
        .width(Length::Fill)
        .into()
}
