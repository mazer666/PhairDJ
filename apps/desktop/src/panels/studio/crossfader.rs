// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/crossfader.rs — the curve of the crossfader (MIXER-003).
//!
//! The three pills of the curve sit under the crossfader of the mixer:
//! POWER, LINEAR and CUT.  The pill of the curve that is active carries
//! the accent of the interface; the other two stay quiet, so the DJ reads
//! the curve of the session at a glance.
//!
//! Every colour comes from the token set of the `theme` module.

use iced::widget::{button, row, text};
use iced::{Alignment, Element, Length};

use phairdj_audio::CrossfaderCurve;

use crate::app::{AppState, Message};
use crate::dj::{curve_label, DjMessage};
use crate::theme::{self, TOKENS};

/// The width of one pill of the selector.
///
/// The pill carries a word, so it gets the narrow padding of a label
/// (`label_padding`): the three pills stand next to each other inside
/// the mixer without reaching over its edge.
const PILL_WIDTH: f32 = 44.0;

/// The selector of the curve of the crossfader.
///
/// The selector shows the curve of the session; a click hands the new
/// curve to the studio, which gives it to the engine and writes it into
/// the settings of the user.
///
/// The name of the curve stands beside the pills and not above them: the
/// row of the mixer keeps its height, and the mixer stands between the
/// two decks.
pub fn curve_selector(state: &AppState) -> Element<'_, Message> {
    let current = state.dj.crossfader_curve();

    let pills = row(CrossfaderCurve::ALL
        .iter()
        .map(|curve| pill(*curve, *curve == current))
        .collect::<Vec<_>>())
    .spacing(4)
    .align_y(Alignment::Center);

    row![text("CURVE").size(9).color(TOKENS.text_muted), pills,]
        .spacing(4)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// One pill of the selector.
///
/// The active pill wears the accent of the interface; the other pills stay
/// quiet until the mouse is over them.
fn pill(curve: CrossfaderCurve, active: bool) -> Element<'static, Message> {
    let label = text(curve_label(curve)).size(9).color(if active {
        TOKENS.background
    } else {
        TOKENS.text_muted
    });

    button(label)
        .on_press(Message::Dj(DjMessage::SetCrossfaderCurve(curve)))
        .style(theme::toggle_button_style(active, TOKENS.accent))
        .padding(crate::panels::labels::label_padding())
        .width(Length::Fixed(PILL_WIDTH))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The width a character of the interface font takes at the size of
    /// the labels of the pills.
    ///
    /// The estimate is deliberately generous: the test guards the pill
    /// against a width that is too small for its longest label, it does
    /// not measure the font.
    const CHARACTER_WIDTH: f32 = 6.0;

    /// The padding the label of a pill carries.
    const LABEL_PADDING: f32 = 8.0;

    /// The gap between two pills.
    const PILL_GAP: f32 = 4.0;

    #[test]
    fn the_three_pills_stay_inside_the_mixer() {
        // The pills of the curve stand in one row of the mixer; the row
        // may not reach over the edge of the card.
        let needed = PILL_WIDTH * 3.0 + PILL_GAP * 2.0;
        let room = super::super::MIXER_BODY_WIDTH - super::super::MIXER_CARD_PADDING * 2.0;

        assert!(
            needed <= room,
            "the pills of the curve need {needed} px, but the mixer offers {room} px"
        );
    }

    #[test]
    fn a_pill_is_wide_enough_for_its_longest_label() {
        // The longest label of the pills is the one of the linear curve.
        let needed = "LINEAR".chars().count() as f32 * CHARACTER_WIDTH + LABEL_PADDING;

        assert!(
            PILL_WIDTH >= needed,
            "a pill of the curve is {PILL_WIDTH} px wide, but the label needs {needed} px"
        );
    }
}
