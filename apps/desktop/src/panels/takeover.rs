// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/takeover.rs — the badge of the soft takeover.
//!
//! A hardware fader that is moved while the software fader stands
//! somewhere else would jump the volume of the deck.  The soft
//! takeover ignores the hardware until it reaches the value of the
//! software (MIDI-007).
//!
//! The badge shows the controls that wait for that: the name of the
//! control and the value the software shows at the moment.  The badge
//! disappears as soon as the hardware has crossed the value of the
//! software.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{container, row, text};
use iced::{Element, Length};

use crate::app::{AppState, Message, PendingTakeover};
use crate::theme::{self, TOKENS};

/// The badge of the soft takeover.
///
/// The badge is empty when no control waits for its takeover; the
/// caller can always put it into a row.
pub fn badge(state: &AppState) -> Element<'_, Message> {
    let pending = crate::app::pending_takeovers(state);

    if pending.is_empty() {
        return container(text("").size(10)).width(Length::Shrink).into();
    }

    let controls = pending
        .iter()
        .map(control_text)
        .collect::<Vec<String>>()
        .join("  ·  ");

    container(
        row![
            text("SOFT TAKEOVER").size(10).color(TOKENS.warning),
            text(controls).size(10).color(TOKENS.warning),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    )
    .padding(4)
    .style(theme::badge_style(theme::StatusBadge::Warning))
    .width(Length::Shrink)
    .into()
}

/// The text of one control that waits for its takeover.
///
/// The text names the control and the value the software shows, so
/// that the user can move the hardware to that value.
fn control_text(control: &PendingTakeover) -> String {
    format!("{} → {:.0} %", control.label, control.percent)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_a_control_names_it_and_its_value() {
        let control = PendingTakeover {
            label: "Fader A".to_string(),
            percent: 42.0,
        };

        assert_eq!(control_text(&control), "Fader A → 42 %");
    }
}
