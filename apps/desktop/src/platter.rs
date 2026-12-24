// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! platter.rs — the vinyl jog wheel of a deck.
//!
//! The platter is the part of the studio a DJ reads at a glance: it
//! turns while the deck plays, it carries the colour of its deck and
//! it shows the time of the track.  The wheel is a canvas, so a click
//! on it starts or stops the deck — the same gesture as on a real
//! turntable.
//!
//! The angle of the marker is a pure function of the playhead.  A
//! record turns 33 1/3 times per minute, so one revolution takes 1.8
//! seconds; the helper [`platter_angle_rad`] carries that rule and is
//! covered by unit tests.
//!
//! The colours come from the token set of the `theme` module; this
//! module never names a colour of its own.

use std::f32::consts::TAU;

use iced::mouse;
use iced::widget::canvas;
use iced::widget::canvas::{Path, Stroke};
use iced::widget::{column, horizontal_space, row, stack, text, vertical_space};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Theme};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, DECK_A};
use crate::theme::TOKENS;

/// The edge length of the square the platter is drawn in.
pub const PLATTER_SIZE: f32 = 132.0;

/// The time one revolution of the platter takes.
///
/// A record turns 33 1/3 times per minute, so one revolution takes
/// 1.8 seconds.
pub const PLATTER_REVOLUTION_SECONDS: f32 = 1.8;

/// The number of grooves drawn on the record.
const GROOVE_COUNT: usize = 7;

/// The share of the radius that the label in the middle covers.
const LABEL_SHARE: f32 = 0.34;

/// The angle of the marker of the platter, in radians.
///
/// The angle counts from the top of the wheel and grows with the
/// playhead: a record turns once every 1.8 seconds, so the marker
/// makes one turn in 1.8 seconds of playing time.  The angle stays
/// between zero and two pi, so it can be used directly for the
/// trigonometry of the drawing.
///
/// A sample rate of zero means that no time passes at all; the marker
/// then stays at the top of the wheel.
pub fn platter_angle_rad(position_frames: u64, sample_rate: u32) -> f32 {
    if sample_rate == 0 {
        return 0.0;
    }

    let seconds = position_frames as f32 / sample_rate as f32;
    if !seconds.is_finite() {
        return 0.0;
    }

    let turns = seconds / PLATTER_REVOLUTION_SECONDS;
    if !turns.is_finite() {
        return 0.0;
    }

    (turns - turns.floor()) * TAU
}

/// The platter of a deck.
#[derive(Debug, Clone)]
pub struct PlatterProgram {
    /// The deck the platter belongs to.
    pub deck: u32,
    /// The playhead in frames.
    pub position_frames: u64,
    /// The sample rate the playhead counts in.
    pub sample_rate: u32,
    /// True while the deck plays.
    ///
    /// The wheel is brighter while the deck plays and quiet while it
    /// is stopped, so the state of the deck is read from the corner of
    /// the eye.
    pub playing: bool,
}

impl PlatterProgram {
    /// The accent colour of the deck the platter belongs to.
    fn accent(&self) -> Color {
        if self.deck == DECK_A {
            TOKENS.deck_a
        } else {
            TOKENS.deck_b
        }
    }
}

impl canvas::Program<Message> for PlatterProgram {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event else {
            return (canvas::event::Status::Ignored, None);
        };

        let Some(position) = cursor.position() else {
            return (canvas::event::Status::Ignored, None);
        };

        if !bounds.contains(position) {
            return (canvas::event::Status::Ignored, None);
        }

        (
            canvas::event::Status::Captured,
            Some(Message::Dj(DjMessage::TogglePlay { deck: self.deck })),
        )
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());

        let accent = self.accent();
        let ring = fade(accent, if self.playing { 1.0 } else { 0.35 });
        let marker = fade(accent, if self.playing { 1.0 } else { 0.55 });
        let label = if self.playing {
            accent
        } else {
            TOKENS.surface_hover
        };

        let centre = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (bounds.width.min(bounds.height) / 2.0 - 2.0).max(1.0);

        // The record: a dark disc that fills the wheel.
        frame.fill(&Path::circle(centre, radius * 0.94), TOKENS.surface_raised);

        // The grooves: concentric rings around the label.
        for groove in 0..GROOVE_COUNT {
            let share = 0.42 + 0.50 * groove as f32 / (GROOVE_COUNT - 1) as f32;
            frame.stroke(
                &Path::circle(centre, radius * share),
                Stroke::default().with_color(TOKENS.border).with_width(1.0),
            );
        }

        // The ring of the wheel, in the colour of the deck.
        frame.stroke(
            &Path::circle(centre, radius * 0.97),
            Stroke::default()
                .with_color(ring)
                .with_width(if self.playing { 3.0 } else { 2.0 }),
        );

        // The label in the middle of the record.
        frame.fill(&Path::circle(centre, radius * LABEL_SHARE), label);

        // The marker that turns with the record.
        let angle = platter_angle_rad(self.position_frames, self.sample_rate);
        let inner = radius * LABEL_SHARE;
        let outer = radius * 0.93;

        let start = Point::new(
            centre.x + angle.sin() * inner,
            centre.y - angle.cos() * inner,
        );
        let end = Point::new(
            centre.x + angle.sin() * outer,
            centre.y - angle.cos() * outer,
        );

        frame.stroke(
            &Path::line(start, end),
            Stroke::default().with_color(marker).with_width(2.5),
        );
        frame.fill(&Path::circle(end, 3.0), marker);

        vec![frame.into_geometry()]
    }
}

/// The platter of a deck with its time read-out.
///
/// The elapsed time sits in the middle of the record, on the label; the
/// remaining time and the length of the track stand below the wheel.
pub fn platter_view(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let sample_rate = state.dj.sample_rate();

    let elapsed = deck.position_seconds(sample_rate);
    let total = deck.total_seconds(sample_rate);
    let remaining = (total - elapsed).max(0.0);

    // An empty deck has no time to show.
    let (elapsed_text, remaining_text, total_text) = if deck.is_loaded() {
        (
            format_time(elapsed),
            format!("-{}", format_time(remaining)),
            format_time(total),
        )
    } else {
        (
            "--:--".to_string(),
            "--:--".to_string(),
            "--:--".to_string(),
        )
    };

    let program = PlatterProgram {
        deck: index,
        position_frames: deck.position_frames,
        sample_rate,
        playing: deck.playing,
    };

    // The elapsed time stands on the label of the record: dark on the
    // bright label of a playing deck, bright on the quiet label of a
    // stopped one.
    let time_color = if deck.playing {
        TOKENS.background
    } else {
        TOKENS.text_bright
    };

    let wheel = stack![
        canvas(program)
            .width(Length::Fixed(PLATTER_SIZE))
            .height(Length::Fixed(PLATTER_SIZE)),
        column![
            vertical_space(),
            text(elapsed_text).size(13).color(time_color),
            vertical_space(),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center),
    ]
    .width(Length::Fixed(PLATTER_SIZE))
    .height(Length::Fixed(PLATTER_SIZE));

    column![
        wheel,
        row![
            text(remaining_text).size(10).color(TOKENS.text_muted),
            horizontal_space(),
            text(total_text).size(10).color(TOKENS.text_subtle),
        ]
        .width(Length::Fixed(PLATTER_SIZE)),
    ]
    .spacing(4)
    .into()
}

/// A time in seconds as minutes and seconds.
pub fn format_time(seconds: f32) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "00:00".to_string();
    }

    let total = seconds.round() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// A colour with a changed opacity.
fn fade(color: Color, alpha: f32) -> Color {
    Color::from_rgba(color.r, color.g, color.b, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sample rate of the tests.
    const RATE: u32 = 44_100;

    #[test]
    fn the_marker_starts_at_the_top_of_the_wheel() {
        assert_eq!(platter_angle_rad(0, RATE), 0.0);
    }

    #[test]
    fn the_marker_makes_a_quarter_turn_in_a_ninth_of_a_second() {
        // A quarter of a revolution takes a quarter of 1.8 seconds.
        let frames = (RATE as f32 * 0.45).round() as u64;
        let angle = platter_angle_rad(frames, RATE);
        assert!((angle - TAU / 4.0).abs() < 1e-3, "{angle}");
    }

    #[test]
    fn the_marker_makes_a_half_turn_in_nine_tenths_of_a_second() {
        let frames = (RATE as f32 * 0.9).round() as u64;
        let angle = platter_angle_rad(frames, RATE);
        assert!((angle - TAU / 2.0).abs() < 1e-3, "{angle}");
    }

    #[test]
    fn one_revolution_ends_where_it_began() {
        let frames = (RATE as f32 * PLATTER_REVOLUTION_SECONDS).round() as u64;
        let angle = platter_angle_rad(frames, RATE);
        assert!(angle < 1e-3, "{angle}");
    }

    #[test]
    fn the_marker_never_leaves_the_circle() {
        let mut frames = 0;

        for _ in 0..64 {
            let angle = platter_angle_rad(frames, RATE);
            assert!((0.0..TAU).contains(&angle), "{angle}");
            frames += RATE as u64 / 8;
        }
    }

    #[test]
    fn a_deck_without_a_clock_keeps_its_marker_at_the_top() {
        assert_eq!(platter_angle_rad(123_456, 0), 0.0);
    }

    #[test]
    fn a_time_is_shown_as_minutes_and_seconds() {
        assert_eq!(format_time(0.0), "00:00");
        assert_eq!(format_time(9.4), "00:09");
        assert_eq!(format_time(61.0), "01:01");
        assert_eq!(format_time(599.0), "09:59");
    }

    #[test]
    fn a_broken_time_is_shown_as_zero() {
        assert_eq!(format_time(-1.0), "00:00");
        assert_eq!(format_time(f32::NAN), "00:00");
        assert_eq!(format_time(f32::INFINITY), "00:00");
    }

    #[test]
    fn a_click_on_the_platter_toggles_the_transport() {
        let program = PlatterProgram {
            deck: 1,
            position_frames: 0,
            sample_rate: RATE,
            playing: false,
        };

        let (status, message) = canvas::Program::update(
            &program,
            &mut (),
            press(),
            platter_bounds(),
            mouse::Cursor::Available(Point::new(10.0, 10.0)),
        );

        assert_eq!(status, canvas::event::Status::Captured);
        assert!(
            matches!(
                message,
                Some(Message::Dj(DjMessage::TogglePlay { deck: 1 }))
            ),
            "{message:?}"
        );
    }

    #[test]
    fn a_click_outside_of_the_platter_is_ignored() {
        let program = PlatterProgram {
            deck: 0,
            position_frames: 0,
            sample_rate: RATE,
            playing: true,
        };

        let (status, message) = canvas::Program::update(
            &program,
            &mut (),
            press(),
            platter_bounds(),
            mouse::Cursor::Available(Point::new(-5.0, -5.0)),
        );

        assert_eq!(status, canvas::event::Status::Ignored);
        assert!(message.is_none(), "{message:?}");
    }

    /// The bounds of the platter in the tests.
    fn platter_bounds() -> Rectangle {
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: PLATTER_SIZE,
            height: PLATTER_SIZE,
        }
    }

    /// A click with the left mouse button in the tests.
    fn press() -> canvas::Event {
        canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    }
}
