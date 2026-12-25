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
//! The wheel is more than a button: turning it bends the tempo of the
//! deck, the way a DJ bends a record by hand.  The hand that turns the
//! wheel bends the deck between 0.5 and 1.5 times the speed of its
//! tempo slider; the deck plays at the speed of the slider again when
//! the hand leaves the wheel.  A click without a turn still toggles the
//! transport, as it always did.
//!
//! The angle of the marker is a pure function of the playhead.  A
//! record turns 33 1/3 times per minute, so one revolution takes 1.8
//! seconds; the helper [`platter_angle_rad`] carries that rule and is
//! covered by unit tests.  The rule of the bend lives in the module
//! `platter_bend`.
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
use crate::platter_bend::{angle_at, angle_delta, bend_ratio, is_drag};
use crate::theme::TOKENS;

/// The edge length of the square the platter is drawn in.
///
/// The wheel is as big as a real jog wheel: the record fills the square
/// almost completely, so the DJ reads the state of the deck from the
/// corner of his eye.  The size is a fixed value, because the platter is
/// the one part of a deck that never shrinks.
pub const PLATTER_SIZE: f32 = 156.0;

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
    /// The jog bend of the deck, 1.0 = the normal speed.
    ///
    /// The wheel shows the bend while the platter is turned, so the DJ
    /// sees that the deck plays faster or slower than its tempo slider
    /// says.
    pub jog_bend: f32,
    /// True while the vinyl brake of the deck runs.
    pub braking: bool,
}

/// The state of the platter while the hand is on it.
///
/// The state belongs to the wheel of the deck: it says whether the
/// mouse button is held down and how far the wheel was turned.
#[derive(Debug, Clone, Default)]
pub struct PlatterState {
    /// True while the mouse button is held down on the platter.
    dragging: bool,
    /// True when the drag bent the deck.
    bent: bool,
    /// The angle of the pointer the last time it was read.
    last_angle: Option<f32>,
    /// The angle the platter was turned by, in radians.
    total_angle: f32,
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
    type State = PlatterState;

    fn update(
        &self,
        state: &mut Self::State,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let centre = bounds.center();

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(position) = cursor.position() else {
                    return (canvas::event::Status::Ignored, None);
                };

                if !bounds.contains(position) {
                    return (canvas::event::Status::Ignored, None);
                }

                // The hand is on the platter: the wheel may be turned.
                // Whether the gesture is a click or a drag is only known
                // when the hand leaves the platter again.
                state.dragging = true;
                state.bent = false;
                state.total_angle = 0.0;
                state.last_angle = angle_at(centre, position);

                (canvas::event::Status::Captured, None)
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if !state.dragging {
                    return (canvas::event::Status::Ignored, None);
                }

                state.dragging = false;
                state.total_angle = 0.0;
                state.last_angle = None;

                if state.bent {
                    state.bent = false;

                    // The hand leaves the platter: the deck plays at the
                    // speed of its tempo slider again.
                    return (
                        canvas::event::Status::Captured,
                        Some(Message::Dj(DjMessage::SetJogBend {
                            deck: self.deck,
                            bend_ratio: 1.0,
                        })),
                    );
                }

                // A click without a turn of the wheel: the transport is
                // toggled, as it always was.
                (
                    canvas::event::Status::Captured,
                    Some(Message::Dj(DjMessage::TogglePlay { deck: self.deck })),
                )
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if !state.dragging {
                    return (canvas::event::Status::Ignored, None);
                }

                let Some(angle) = angle_at(centre, position) else {
                    // The hand is too close to the centre: the bend keeps
                    // the value it had.
                    return (canvas::event::Status::Captured, None);
                };

                let Some(last) = state.last_angle else {
                    state.last_angle = Some(angle);
                    return (canvas::event::Status::Captured, None);
                };

                state.total_angle += angle_delta(last, angle);
                state.last_angle = Some(angle);

                if !is_drag(state.total_angle) {
                    return (canvas::event::Status::Captured, None);
                }

                state.bent = true;

                (
                    canvas::event::Status::Captured,
                    Some(Message::Dj(DjMessage::SetJogBend {
                        deck: self.deck,
                        bend_ratio: bend_ratio(state.total_angle),
                    })),
                )
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging {
            return mouse::Interaction::Grabbing;
        }

        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &PlatterState,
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

        // The bend of the platter: an arc on the rim of the wheel that
        // says how far the deck is bent and in which direction.
        if (self.jog_bend - 1.0).abs() > 0.001 {
            let sweep = (self.jog_bend - 1.0) * TAU;

            frame.stroke(
                &arc(centre, radius * 1.02, -TAU / 4.0, -TAU / 4.0 + sweep),
                Stroke::default()
                    .with_color(bend_color(self.jog_bend))
                    .with_width(3.0),
            );
        }

        // The vinyl brake: the rim of the wheel burns while the ramp
        // runs.
        if self.braking {
            frame.stroke(
                &Path::circle(centre, radius * 0.88),
                Stroke::default().with_color(TOKENS.danger).with_width(2.5),
            );
        }

        vec![frame.into_geometry()]
    }
}

/// An arc of the circle around a centre.
///
/// The arc is drawn as a line of short segments; the canvas of the
/// interface has no arc of its own.
fn arc(centre: Point, radius: f32, from: f32, to: f32) -> Path {
    const SEGMENTS: f32 = 32.0;

    Path::new(|builder| {
        for step in 0..=SEGMENTS as u32 {
            let angle = from + (to - from) * step as f32 / SEGMENTS;
            let point = Point::new(
                centre.x + angle.cos() * radius,
                centre.y + angle.sin() * radius,
            );

            if step == 0 {
                builder.move_to(point);
            } else {
                builder.line_to(point);
            }
        }
    })
}

/// The colour of the bend of the platter.
///
/// A deck that plays faster wears the colour of a warning, a deck that
/// plays slower the colour of an information.
fn bend_color(bend: f32) -> Color {
    if bend >= 1.0 {
        TOKENS.warning
    } else {
        TOKENS.info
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
        jog_bend: deck.jog_bend,
        braking: deck.vinyl_braking,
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
    .align_x(Alignment::Center)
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
