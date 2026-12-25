// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/level_meters.rs — the meters of a channel of a deck.
//!
//! The strip of a channel carries the badge of the clip and the two bars
//! of the level of the channel: the left channel and the right channel,
//! the peak that was held and the colours of the zones of the scale.
//!
//! The two channels count their clips apart, so the badge names the side
//! that reached the full scale — the same wording the badge of the
//! master output uses.
//!
//! The two channels hold their peak apart: every bar carries the marker
//! of its own channel, so a peak in the left channel never stands on
//! the right one.  The readout names the louder of the two peaks, for
//! that is the peak the DJ has to react to.
//!
//! The bars stand next to the channel fader of the deck, because that
//! is where the DJ looks when the level gets too high: the fader is
//! what he moves, the meter is what tells him why.
//!
//! The bars are drawn by the shared helper of the studio, so the meter
//! of a channel and the meter of the master output look the same and
//! cannot drift apart.
//!
//! The colours come from the token set of the theme.

use iced::widget::canvas;
use iced::widget::canvas::Text as CanvasText;
use iced::widget::{button, column, container, text};
use iced::{
    alignment, mouse, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
};

use crate::app::{AppState, Message};
use crate::dj::{clip_badge_label, linear_to_dbfs, DjMessage, MixerState};
use crate::theme::{self, TOKENS};

use super::super::level_bars::{BarDirection, LevelBar};

// The text of a canvas is the text of the graphics of the renderer; the
// name of the widget of the same purpose would shadow it.
use iced::advanced::graphics::core::text::{LineHeight, Shaping};

/// The width of one bar of the channel meter.
const BAR_WIDTH: f32 = 6.0;

/// The gap between the two bars.
const BAR_GAP: f32 = 3.0;

/// The height of the bars of the channel meter.
const BAR_HEIGHT: f32 = 38.0;

/// The height of the strip that carries the names of the channels.
const LABEL_STRIP_HEIGHT: f32 = 10.0;

/// The width of the whole meter, the two bars and the gap between them.
const METER_WIDTH: f32 = BAR_WIDTH * 2.0 + BAR_GAP;

/// The width of the column of the meters.
///
/// The badge of the clip, the bars of the level and the readout of the
/// held peak stand under each other, so the column stays as narrow as
/// the meter itself and the strip of the channel keeps its room.
pub(super) const METERS_COLUMN_WIDTH: f32 = 64.0;

/// The meters of the channel of a deck: the LED of the clip, the two
/// bars of the level and the readout of the held peak.
///
/// The badge of the clip is a button: a click acknowledges the clip of
/// the channel, the badge goes dark and the counter starts at zero
/// again.
pub(super) fn channel_meters(state: &AppState, index: u32) -> Element<'_, Message> {
    let mixer = state.dj.mixer();
    let deck = state.dj.deck(index);
    let channel = index as usize;

    let program = ChannelMeterProgram {
        left: deck.levels.left,
        right: deck.levels.right,
        peak_hold_left: held_peak(mixer, channel, 0),
        peak_hold_right: held_peak(mixer, channel, 1),
        meter: mixer.meter,
    };

    let bars = container(
        canvas(program)
            .width(Length::Fixed(METER_WIDTH))
            .height(Length::Fixed(BAR_HEIGHT + LABEL_STRIP_HEIGHT)),
    )
    .padding(1)
    .style(theme::meter_style());

    // The three parts of the meter stand under each other: the column
    // of the meters is as wide as the meter itself, and the strip of
    // the channel does not grow because of it.
    column![
        clip_badge(state, index),
        bars,
        peak_hold_readout(state, index),
    ]
    .spacing(4)
    .align_x(iced::Alignment::Center)
    .width(Length::Fixed(METERS_COLUMN_WIDTH))
    .into()
}

/// The peak that a channel of a deck holds.
///
/// The channel is the deck of the strip, the side is the left channel
/// or the right one.  The two sides hold their peak apart, so the
/// marker of one of them never stands for the other.
fn held_peak(mixer: &MixerState, channel: usize, side: usize) -> f32 {
    mixer
        .channel_peak_hold
        .get(channel)
        .and_then(|sides| sides.get(side))
        .copied()
        .unwrap_or(0.0)
}

/// The badge of the clip of the channel of the deck.
///
/// While a clip is latched the badge names the number of the clips since
/// the last reset.
///
/// The two channels of the deck count their clips apart, so the badge
/// names the side that reached the full scale: `CLIP L×3` stands for
/// three clips in the left channel, `CLIP R×2` for two in the right one,
/// and `CLIP L×3 R×2` for both.  The wording comes from the shared
/// helper of the studio, so the badge of a deck and the badge of the
/// master output can never disagree about it.
fn clip_badge(state: &AppState, index: u32) -> Element<'_, Message> {
    let channel = index as usize;
    let events = state.dj.deck_clip_events(channel);
    let latched = state
        .dj
        .deck_clip_latch_remaining(channel)
        .iter()
        .any(|remaining| *remaining > 0.0);

    let label = clip_badge_label(events);

    let color = if latched {
        TOKENS.background
    } else {
        TOKENS.text_subtle
    };

    button(text(label).size(8).color(color))
        .on_press(Message::Dj(DjMessage::ResetDeckClipLatch(channel)))
        .style(theme::meter_clip_button_style(latched))
        .padding(crate::panels::labels::tool_padding())
        .into()
}

/// The readout of the peak that the channel holds.
///
/// The number is the held peak in dBFS; it is the peak the DJ has to
/// react to, even when the level of the channel is already back down.
/// The two channels of the deck hold their peak apart, so the readout
/// names the louder of the two — the peak the DJ has to react to is the
/// one that is the highest.
fn peak_hold_readout(state: &AppState, index: u32) -> Element<'_, Message> {
    let mixer = state.dj.mixer();
    let channel = index as usize;
    let hold = held_peak(mixer, channel, 0).max(held_peak(mixer, channel, 1));
    let decibels = linear_to_dbfs(hold, &mixer.meter);

    column![
        text("PK").size(8).color(TOKENS.text_muted),
        text(format!("{decibels:.1}")).size(9).color(TOKENS.text),
    ]
    .spacing(1)
    .into()
}

/// The program that draws the two bars of the channel of a deck.
#[derive(Debug, Clone)]
struct ChannelMeterProgram {
    /// The level of the left channel, as a linear amplitude.
    left: f32,
    /// The level of the right channel, as a linear amplitude.
    right: f32,
    /// The peak the left channel holds, as a linear amplitude.
    peak_hold_left: f32,
    /// The peak the right channel holds, as a linear amplitude.
    peak_hold_right: f32,
    /// The settings of the meter: the floor of the scale and the rest.
    meter: phairdj_core::config::MeterSettings,
}

impl ChannelMeterProgram {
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

impl canvas::Program<Message> for ChannelMeterProgram {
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

        let bar = LevelBar {
            meter: &self.meter,
            direction: BarDirection::Vertical,
        };

        for (index, level) in [self.left, self.right].iter().enumerate() {
            let x = index as f32 * (BAR_WIDTH + BAR_GAP);
            let rect = Rectangle::new(Point::new(x, 0.0), Size::new(BAR_WIDTH, BAR_HEIGHT));

            // The empty bar.
            frame.fill_rectangle(rect.position(), rect.size(), TOKENS.surface_raised);

            bar.draw_level(&mut frame, rect, *level);

            // The peak that was held stands over its own bar: the left
            // channel and the right channel hold their peak apart.
            bar.draw_peak_hold(&mut frame, rect, self.peak_hold(index));

            // The name of the channel, under its bar.
            frame.fill_text(CanvasText {
                content: if index == 0 { "L" } else { "R" }.to_string(),
                position: Point::new(x + BAR_WIDTH / 2.0, BAR_HEIGHT + LABEL_STRIP_HEIGHT / 2.0),
                color: TOKENS.text_muted,
                size: Pixels(8.0),
                line_height: LineHeight::from(Pixels(9.0)),
                font: Font::DEFAULT,
                horizontal_alignment: alignment::Horizontal::Center,
                vertical_alignment: alignment::Vertical::Center,
                shaping: Shaping::default(),
            });
        }

        vec![frame.into_geometry()]
    }
}
