// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings/meters.rs — the level meter and the clip latch.
//!
//! The section shows the four numbers that decide how the level meter
//! of the master behaves and how long a clip stays visible:
//!
//!   * the floor of the scale, the quietest level the meter names;
//!   * the threshold of the limiter, the level from which the meter
//!     warns that the limiter of the engine has to work;
//!   * the time the peak hold keeps a peak before it falls;
//!   * the time the clip latch keeps a clip visible.
//!
//! A click on a chip changes the value at once: the studio takes the
//! new value over, so the meter of the master and the clip latches of
//! the channels follow it without a restart.  The value is written into
//! the settings file with Save, like every other setting of the user.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{column, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::theme::TOKENS;

use super::chip_row;

/// The floors of the scale the meter can show, in dBFS.
const METER_FLOOR_CHOICES: [f32; 3] = [-60.0, -48.0, -36.0];

/// The thresholds of the limiter the meter can warn about, in dBFS.
const LIMITER_THRESHOLD_CHOICES: [f32; 4] = [-0.7, -1.0, -2.0, -3.0];

/// The times the peak hold can keep a peak, in seconds.
const PEAK_HOLD_CHOICES: [f32; 3] = [0.5, 1.0, 2.0];

/// The times the clip latch can keep a clip visible, in seconds.
const CLIP_LATCH_CHOICES: [f32; 3] = [5.0, 10.0, 20.0];

/// The width of a chip of the section, in pixels.
const CHIP_WIDTH: f32 = 86.0;

/// The metering and clip latch section of the settings panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    // The studio works with the clamped values: a hand-edited settings
    // file cannot ask for a floor, a threshold or a time the meter
    // refuses.  The chips therefore show what the studio runs with.
    let meter = state.settings.audio.meter();

    let floor = row![
        text("Meter floor").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            METER_FLOOR_CHOICES
                .iter()
                .map(|value| {
                    (
                        format!("{value:.0} dBFS"),
                        meter.meter_floor_dbfs == *value,
                        Message::MeterFloorSelected(*value),
                    )
                })
                .collect(),
            CHIP_WIDTH,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let limiter = row![
        text("Limiter warning").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            LIMITER_THRESHOLD_CHOICES
                .iter()
                .map(|value| {
                    (
                        format!("{value:.1} dBFS"),
                        meter.limiter_threshold_dbfs == *value,
                        Message::LimiterThresholdSelected(*value),
                    )
                })
                .collect(),
            CHIP_WIDTH,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let peak_hold = row![
        text("Peak hold").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            PEAK_HOLD_CHOICES
                .iter()
                .map(|value| {
                    (
                        format!("{value:.1} s"),
                        meter.peak_hold_seconds == *value,
                        Message::PeakHoldSelected(*value),
                    )
                })
                .collect(),
            CHIP_WIDTH,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let clip_latch = row![
        text("Clip latch").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            CLIP_LATCH_CHOICES
                .iter()
                .map(|value| {
                    (
                        format!("{value:.0} s"),
                        meter.clip_latch_seconds == *value,
                        Message::ClipLatchSelected(*value),
                    )
                })
                .collect(),
            CHIP_WIDTH,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let hint = text(
        "The values are applied to the studio at once: the meter of the master and the clip latches of the channels follow them without a restart. Save writes them into the settings file.",
    )
    .size(11)
    .color(TOKENS.text_muted);

    column![floor, limiter, peak_hold, clip_latch, hint]
        .spacing(8)
        .width(Length::Fill)
        .into()
}
