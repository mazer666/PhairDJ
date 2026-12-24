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

use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};

use phairdj_audio::CrossfaderCurve;

use crate::app::{AppState, Message};
use crate::dj::{curve_label, DjMessage};
use crate::theme::{self, TOKENS};

/// The width of one pill of the selector.
const PILL_WIDTH: f32 = 56.0;

/// The selector of the curve of the crossfader.
///
/// The selector shows the curve of the session; a click hands the new
/// curve to the studio, which gives it to the engine and writes it into
/// the settings of the user.
pub fn curve_selector(state: &AppState) -> Element<'_, Message> {
    let current = state.dj.crossfader_curve();

    let pills = row(CrossfaderCurve::ALL
        .iter()
        .map(|curve| pill(*curve, *curve == current))
        .collect::<Vec<_>>())
    .spacing(4)
    .align_y(Alignment::Center);

    column![text("CURVE").size(9).color(TOKENS.text_muted), pills,]
        .spacing(4)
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
        .width(Length::Fixed(PILL_WIDTH))
        .into()
}
