// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/master_meter.rs — the level meter of the master output.
//!
//! The meter shows what the engine measures behind the limiter of the
//! master output: a bar for every channel, the peak that was held, the
//! level of the louder channel in dBFS, the state of the limiter and
//! the clip that was latched.
//!
//! The two channels hold their peak apart: every bar carries the marker
//! of its own channel, so a peak in the left channel never stands on
//! the right one.  The readout names the louder of the two held peaks,
//! for that is the peak the DJ has to react to.
//!
//! The two channels count their clips apart as well: the badge of the
//! clip names the side that reached the full scale, so a DJ sees which
//! channel of the output clipped and not only that something clipped.
//!
//! The scale of the bar is named: a tick and a number stand at every
//! point of the scale, so the DJ can read the level of the bar without
//! guessing.  The numbers are short on purpose — they stand under a bar
//! that is only a few pixels wide.
//!
//! The numbers come from the mixer state of the studio and the colours
//! from the token set of the theme, so that the meter never names a
//! colour of its own.

use iced::widget::canvas;
use iced::widget::canvas::Text as CanvasText;
use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{
    alignment, mouse, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
};

use crate::app::{AppState, Message};
use crate::dj::{
    is_limiter_active, linear_to_dbfs, meter_fraction, meter_zone, scale_label, DjMessage, DjState,
    MeterZone, METER_SCALE_LABELS,
};
use crate::theme::{self, TOKENS};

use super::level_bars::{BarDirection, LevelBar};

// The text of a canvas is the text of the graphics of the renderer; the
// name of the widget of the same purpose would shadow it.
use iced::advanced::graphics::core::text::{LineHeight, Shaping};

/// The height of one bar of the meter.
const BAR_HEIGHT: f32 = 11.0;

/// The gap between the two bars.
const BAR_GAP: f32 = 5.0;

/// The height of the strip that carries the numbers of the scale.
const SCALE_STRIP_HEIGHT: f32 = 11.0;

/// The height of the whole meter.
const METER_HEIGHT: f32 = BAR_HEIGHT * 2.0 + BAR_GAP + SCALE_STRIP_HEIGHT;

/// The space at the left of the bars for the name of the channel.
const LABEL_GUTTER: f32 = 13.0;

/// The level meter of the master output.
pub fn master_meter(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();
    let meter = mixer.meter;
    let peak = mixer.master_levels.peak();
    let decibels = linear_to_dbfs(peak, &meter);

    // The readout names the louder of the two held peaks: that is the
    // peak the DJ has to react to, even when the level of the output is
    // already back down.
    let held_peak = mixer.master_peak_hold[0].max(mixer.master_peak_hold[1]);
    let hold_decibels = linear_to_dbfs(held_peak, &meter);

    // The readout wears the colour of the zone the level is in: the
    // number is then the one the DJ has to act on.
    let readout_color = match meter_zone(decibels) {
        MeterZone::Normal => TOKENS.text_bright,
        MeterZone::High => TOKENS.warning,
        MeterZone::Critical => TOKENS.danger,
    };

    let bars = container(
        canvas(MasterMeterProgram {
            left: mixer.master_levels.left,
            right: mixer.master_levels.right,
            peak_hold_left: mixer.master_peak_hold[0],
            peak_hold_right: mixer.master_peak_hold[1],
            meter,
        })
        .width(Length::Fill)
        .height(Length::Fixed(METER_HEIGHT)),
    )
    .padding(1)
    .style(theme::meter_style())
    .width(Length::Fill);

    column![
        row![
            text("MASTER OUT").size(9).color(TOKENS.text_muted),
            horizontal_space(),
            text(format!("{decibels:.1} dBFS"))
                .size(13)
                .color(readout_color),
        ]
        .spacing(6),
        bars,
        row![
            led("LIMIT", is_limiter_active(peak, &meter)),
            clip_badge(&state.dj),
            horizontal_space(),
            text(format!("PK {hold_decibels:.1}"))
                .size(9)
                .color(TOKENS.text_muted),
        ]
        .spacing(4),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

/// One LED of the meter of the master.
///
/// The LED is lit while the state it names is true; a LED that is not
/// lit keeps the quiet surface, so the strip of the LEDs reads the same
/// way whether the LEDs burn or not.
fn led(label: &str, lit: bool) -> Element<'_, Message> {
    let color = if lit {
        TOKENS.background
    } else {
        TOKENS.text_subtle
    };

    container(text(label).size(8).color(color))
        .padding(2)
        .style(theme::meter_led_style(lit, TOKENS.danger))
        .into()
}

/// The badge of the clip of the master output.
///
/// The badge is a button: a click acknowledges the clip, the badge goes
/// dark and the counter starts at zero again — on both channels, since
/// the badge shows one latch.
///
/// The two channels of the master count their clips apart, so the badge
/// names the side that clipped: `CLIP L×3` stands for three clips in
/// the left channel, `CLIP R×2` for two in the right one, and
/// `CLIP L×3 R×2` for both.  A side that never clipped is left out, so
/// the badge stays as short as the DJ needs it.
fn clip_badge(dj: &DjState) -> Element<'_, Message> {
    let left_events = dj.master_clip_events(0);
    let right_events = dj.master_clip_events(1);

    let latched =
        dj.master_clip_latch_remaining(0) > 0.0 || dj.master_clip_latch_remaining(1) > 0.0;

    let label = match (left_events, right_events) {
        (0, 0) => "CLIP".to_string(),
        (left, 0) => format!("CLIP L×{left}"),
        (0, right) => format!("CLIP R×{right}"),
        (left, right) => format!("CLIP L×{left} R×{right}"),
    };

    let color = if latched {
        TOKENS.background
    } else {
        TOKENS.text_subtle
    };

    button(text(label).size(8).color(color))
        .on_press(Message::Dj(DjMessage::ResetClipLatch))
        .style(theme::meter_clip_button_style(latched))
        .into()
}

/// The program that draws the two bars of the meter of the master.
#[derive(Debug, Clone)]
pub struct MasterMeterProgram {
    /// The level of the left channel, as a linear amplitude.
    pub left: f32,
    /// The level of the right channel, as a linear amplitude.
    pub right: f32,
    /// The peak the left channel holds, as a linear amplitude.
    pub peak_hold_left: f32,
    /// The peak the right channel holds, as a linear amplitude.
    pub peak_hold_right: f32,
    /// The settings of the meter: the floor of the scale and the rest.
    pub meter: phairdj_core::config::MeterSettings,
}

impl MasterMeterProgram {
    /// The peak that a bar holds.
    ///
    /// The left bar follows the left channel and the right bar the
    /// right one: the two markers stand for their own channel and never
    /// for the other one.
    fn peak_hold(&self, side: usize) -> f32 {
        match side {
            0 => self.peak_hold_left,
            _ => self.peak_hold_right,
        }
    }
}

impl canvas::Program<Message> for MasterMeterProgram {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());

        frame.fill_rectangle(Point::ORIGIN, bounds.size(), TOKENS.background);

        let bar_width = (bounds.width - LABEL_GUTTER).max(1.0);

        for (index, (label, level)) in [("L", self.left), ("R", self.right)].iter().enumerate() {
            let top = index as f32 * (BAR_HEIGHT + BAR_GAP);
            let rect = Rectangle::new(
                Point::new(LABEL_GUTTER, top),
                Size::new(bar_width, BAR_HEIGHT),
            );

            // The empty bar.
            frame.fill_rectangle(
                Point::new(LABEL_GUTTER, top),
                Size::new(bar_width, BAR_HEIGHT),
                TOKENS.surface_raised,
            );

            // The name of the channel.
            frame.fill_text(CanvasText {
                content: (*label).to_string(),
                position: Point::new(0.0, top + BAR_HEIGHT / 2.0),
                color: TOKENS.text_muted,
                size: Pixels(9.0),
                line_height: LineHeight::from(Pixels(11.0)),
                font: Font::DEFAULT,
                horizontal_alignment: alignment::Horizontal::Left,
                vertical_alignment: alignment::Vertical::Center,
                shaping: Shaping::default(),
            });

            self.draw_level(&mut frame, rect, *level);

            // The peak that was held stands over its own bar: the left
            // channel and the right channel hold their peak apart.
            self.bar()
                .draw_peak_hold(&mut frame, rect, self.peak_hold(index));
        }

        self.draw_scale(&mut frame, bar_width, bounds.width);

        vec![frame.into_geometry()]
    }
}

impl MasterMeterProgram {
    /// Draw the filled part of one bar.
    ///
    /// The bar is filled in the colours of the scale: green while there
    /// is headroom, amber when the level is high and red close to the
    /// ceiling of the output.  The drawing itself is the shared helper
    /// of the studio, so the meter of the master and the meter of a
    /// channel of a deck can never drift apart.
    fn draw_level(&self, frame: &mut canvas::Frame, rect: Rectangle, level: f32) {
        self.bar().draw_level(frame, rect, level);
    }

    /// The helper that draws the bars of the meter.
    fn bar(&self) -> LevelBar<'_> {
        LevelBar {
            meter: &self.meter,
            direction: BarDirection::Horizontal,
        }
    }

    /// Draw the ticks and the numbers of the scale under the two bars.
    ///
    /// A tick stands at every point the scale names, and the number of
    /// the point stands under it.  A number near the right edge of the
    /// bar is written to the left of its tick, so that it never falls
    /// out of the meter.
    fn draw_scale(&self, frame: &mut canvas::Frame, bar_width: f32, width: f32) {
        let bars = BAR_HEIGHT * 2.0 + BAR_GAP;

        for decibels in METER_SCALE_LABELS {
            let fraction = meter_fraction(decibels, &self.meter);
            let x = LABEL_GUTTER + fraction * bar_width;

            frame.fill_rectangle(
                Point::new(x.min(width - 1.0), 0.0),
                Size::new(1.0, bars),
                TOKENS.border,
            );

            let alignment = if fraction >= 0.7 {
                alignment::Horizontal::Right
            } else {
                alignment::Horizontal::Left
            };

            frame.fill_text(CanvasText {
                content: scale_label(decibels),
                position: Point::new(x, bars + SCALE_STRIP_HEIGHT / 2.0),
                color: TOKENS.text_muted,
                size: Pixels(8.0),
                line_height: LineHeight::from(Pixels(9.0)),
                font: Font::DEFAULT,
                horizontal_alignment: alignment,
                vertical_alignment: alignment::Vertical::Center,
                shaping: Shaping::default(),
            });
        }
    }
}
