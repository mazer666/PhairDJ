// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! platter_tests.rs — the tests of the platter of a deck.
//!
//! The tests live in their own file, so that the module of the platter
//! stays inside the limit of 600 lines (`CODE-001`).
//!
//! The wheel is read through the events of the canvas: a click toggles
//! the transport, a turn of the wheel bends the deck, and the hand that
//! leaves the wheel sets the bend back to the normal speed.

use iced::mouse;
use iced::widget::canvas;
use iced::{Point, Rectangle};

use crate::app::Message;
use crate::dj::DjMessage;
use crate::platter::{
    elapsed_label, format_time, platter_angle_rad, platter_geometry, PlatterProgram, PlatterState,
    PLATTER_REVOLUTION_SECONDS, PLATTER_SIZE,
};

/// The sample rate of the tests.
const RATE: u32 = 44_100;

/// A platter of a deck that stands still.
fn program(deck: u32) -> PlatterProgram {
    PlatterProgram {
        deck,
        position_frames: 0,
        sample_rate: RATE,
        playing: false,
        jog_bend: 1.0,
        braking: false,
        elapsed_text: "--:--".to_string(),
    }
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

/// The release of the left mouse button in the tests.
fn release() -> canvas::Event {
    canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
}

/// The mouse moved to a point in the tests.
fn moved(position: Point) -> canvas::Event {
    canvas::Event::Mouse(mouse::Event::CursorMoved { position })
}

/// The centre of the wheel in the tests.
fn centre() -> Point {
    Point::new(PLATTER_SIZE / 2.0, PLATTER_SIZE / 2.0)
}

/// A point on the rim of the wheel, at the given angle in radians.
fn on_the_rim(angle: f32) -> Point {
    let centre = centre();

    Point::new(
        centre.x + angle.cos() * (PLATTER_SIZE / 2.0 - 6.0),
        centre.y + angle.sin() * (PLATTER_SIZE / 2.0 - 6.0),
    )
}

/// The bend of a message of the platter.
fn bend_of(message: Option<Message>) -> Option<f32> {
    match message {
        Some(Message::Dj(DjMessage::SetJogBend { bend_ratio, .. })) => Some(bend_ratio),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// The marker of the record
// ---------------------------------------------------------------------------

#[test]
fn the_marker_starts_at_the_top_of_the_wheel() {
    assert_eq!(platter_angle_rad(0, RATE), 0.0);
}

#[test]
fn the_marker_makes_a_quarter_turn_in_a_ninth_of_a_second() {
    // A quarter of a revolution takes a quarter of 1.8 seconds.
    let frames = (RATE as f32 * 0.45).round() as u64;
    let angle = platter_angle_rad(frames, RATE);
    assert!(
        (angle - std::f32::consts::TAU / 4.0).abs() < 1e-3,
        "{angle}"
    );
}

#[test]
fn the_marker_makes_a_half_turn_in_nine_tenths_of_a_second() {
    let frames = (RATE as f32 * 0.9).round() as u64;
    let angle = platter_angle_rad(frames, RATE);
    assert!(
        (angle - std::f32::consts::TAU / 2.0).abs() < 1e-3,
        "{angle}"
    );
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
        assert!((0.0..std::f32::consts::TAU).contains(&angle), "{angle}");
        frames += RATE as u64 / 8;
    }
}

#[test]
fn a_deck_without_a_clock_keeps_its_marker_at_the_top() {
    assert_eq!(platter_angle_rad(123_456, 0), 0.0);
}

// ---------------------------------------------------------------------------
// The time of the record
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// The click and the turn of the wheel
// ---------------------------------------------------------------------------

#[test]
fn a_click_on_the_platter_toggles_the_transport() {
    let program = program(1);
    let mut state = PlatterState::default();

    let (status, message) = canvas::Program::update(
        &program,
        &mut state,
        press(),
        platter_bounds(),
        mouse::Cursor::Available(Point::new(10.0, 10.0)),
    );

    // The hand is on the wheel: the studio waits for the release to
    // tell a click from a turn.
    assert_eq!(status, canvas::event::Status::Captured);
    assert!(message.is_none(), "{message:?}");

    let (status, message) = canvas::Program::update(
        &program,
        &mut state,
        release(),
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
    let program = program(0);
    let mut state = PlatterState::default();

    let (status, message) = canvas::Program::update(
        &program,
        &mut state,
        press(),
        platter_bounds(),
        mouse::Cursor::Available(Point::new(-5.0, -5.0)),
    );

    assert_eq!(status, canvas::event::Status::Ignored);
    assert!(message.is_none(), "{message:?}");
}

#[test]
fn a_turn_of_the_wheel_bends_the_deck() {
    let program = program(0);
    let mut state = PlatterState::default();

    canvas::Program::update(
        &program,
        &mut state,
        press(),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(0.0)),
    );

    // A quarter of a turn clockwise: the deck plays faster.
    let (_, message) = canvas::Program::update(
        &program,
        &mut state,
        moved(on_the_rim(std::f32::consts::FRAC_PI_2)),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(std::f32::consts::FRAC_PI_2)),
    );

    let bend = bend_of(message).expect("the wheel bends the deck");

    assert!(bend > 1.0, "the deck plays faster: {bend}");
    assert!(
        bend <= 1.5,
        "the bend stays in the range of the engine: {bend}"
    );
}

#[test]
fn a_turn_of_the_wheel_the_other_way_round_slows_the_deck_down() {
    let program = program(0);
    let mut state = PlatterState::default();

    canvas::Program::update(
        &program,
        &mut state,
        press(),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(0.0)),
    );

    let (_, message) = canvas::Program::update(
        &program,
        &mut state,
        moved(on_the_rim(-std::f32::consts::FRAC_PI_2)),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(-std::f32::consts::FRAC_PI_2)),
    );

    let bend = bend_of(message).expect("the wheel bends the deck");

    assert!(bend < 1.0, "the deck plays slower: {bend}");
    assert!(
        bend >= 0.5,
        "the bend stays in the range of the engine: {bend}"
    );
}

#[test]
fn a_small_move_is_a_click_and_not_a_turn() {
    let program = program(0);
    let mut state = PlatterState::default();

    canvas::Program::update(
        &program,
        &mut state,
        press(),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(0.0)),
    );

    let (_, message) = canvas::Program::update(
        &program,
        &mut state,
        moved(on_the_rim(0.02)),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(0.02)),
    );

    assert!(message.is_none(), "{message:?}");
}

#[test]
fn the_hand_that_leaves_the_wheel_sets_the_bend_back() {
    let program = program(0);
    let mut state = PlatterState::default();

    canvas::Program::update(
        &program,
        &mut state,
        press(),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(0.0)),
    );

    canvas::Program::update(
        &program,
        &mut state,
        moved(on_the_rim(std::f32::consts::FRAC_PI_2)),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(std::f32::consts::FRAC_PI_2)),
    );

    let (status, message) = canvas::Program::update(
        &program,
        &mut state,
        release(),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(std::f32::consts::FRAC_PI_2)),
    );

    assert_eq!(status, canvas::event::Status::Captured);
    assert_eq!(
        bend_of(message),
        Some(1.0),
        "the deck plays at its tempo again"
    );
}

#[test]
fn a_turn_of_the_wheel_does_not_toggle_the_transport() {
    let program = program(0);
    let mut state = PlatterState::default();

    canvas::Program::update(
        &program,
        &mut state,
        press(),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(0.0)),
    );

    canvas::Program::update(
        &program,
        &mut state,
        moved(on_the_rim(std::f32::consts::FRAC_PI_2)),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(std::f32::consts::FRAC_PI_2)),
    );

    let (_, message) = canvas::Program::update(
        &program,
        &mut state,
        release(),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(std::f32::consts::FRAC_PI_2)),
    );

    assert!(
        !matches!(message, Some(Message::Dj(DjMessage::TogglePlay { .. }))),
        "{message:?}"
    );
}

#[test]
fn a_mouse_that_moves_without_a_press_bends_nothing() {
    let program = program(0);
    let mut state = PlatterState::default();

    let (status, message) = canvas::Program::update(
        &program,
        &mut state,
        moved(on_the_rim(std::f32::consts::FRAC_PI_2)),
        platter_bounds(),
        mouse::Cursor::Available(on_the_rim(std::f32::consts::FRAC_PI_2)),
    );

    assert_eq!(status, canvas::event::Status::Ignored);
    assert!(message.is_none(), "{message:?}");
}

// ---------------------------------------------------------------------------
// The geometry of the wheel
// ---------------------------------------------------------------------------
#[test]
fn the_wheel_always_has_a_disc() {
    // The wheel draws its disc, also when the deck stands still and
    // carries no track: the DJ must always see the record of the deck.
    let geometry = platter_geometry(PLATTER_SIZE);

    assert!(
        geometry.disc_radius > 40.0,
        "the disc of the wheel is {} px wide, so it is no disc",
        geometry.disc_radius * 2.0
    );
}

#[test]
fn the_label_of_the_record_lies_inside_its_disc() {
    // The label in the middle of the record is the spindle of the
    // turntable; it lies inside the disc and never outside of it.
    let geometry = platter_geometry(PLATTER_SIZE);

    assert!(geometry.label_radius < geometry.disc_radius);
    assert!(geometry.label_radius > 0.0);
}

#[test]
fn the_bezel_of_the_wheel_lies_around_the_record() {
    // The bezel of the wheel is the ring around the record; it lies
    // outside of the disc and inside of the square of the wheel.
    let geometry = platter_geometry(PLATTER_SIZE);

    assert!(geometry.bezel_radius > geometry.disc_radius);
    assert!(geometry.bezel_radius <= PLATTER_SIZE / 2.0);
}

#[test]
fn the_marker_of_the_record_lies_between_the_label_and_the_bezel() {
    // The marker turns on the record: it starts at the label and ends
    // before the bezel.
    let geometry = platter_geometry(PLATTER_SIZE);

    assert!(geometry.marker_radius > geometry.label_radius);
    assert!(geometry.marker_radius < geometry.bezel_radius);
}

#[test]
fn a_smaller_wheel_keeps_its_parts_in_the_same_order() {
    // The parts of the wheel keep their order, also when the wheel is
    // smaller: the disc, the label, the marker and the bezel.
    let geometry = platter_geometry(PLATTER_SIZE / 2.0);

    assert!(geometry.label_radius < geometry.disc_radius);
    assert!(geometry.marker_radius < geometry.bezel_radius);
}

// ---------------------------------------------------------------------------
// The read-out of the wheel (Wave 50)
// ---------------------------------------------------------------------------

#[test]
fn an_empty_deck_shows_no_time_on_its_wheel() {
    // A deck without a track claims no time: the wheel shows two dashes.
    assert_eq!(elapsed_label(false, 61.0), "--:--");
}

#[test]
fn a_loaded_deck_shows_its_time_on_its_wheel() {
    // The wheel carries the time of the track in its own canvas.
    assert_eq!(elapsed_label(true, 61.0), "01:01");
}

#[test]
fn the_wheel_carries_the_time_of_its_deck() {
    // The wheel draws the time itself: a read-out that stands beside the
    // wheel can be covered by it.
    let mut program = program(0);
    program.elapsed_text = elapsed_label(true, 9.0);

    assert_eq!(program.elapsed_text, "00:09");
}

#[test]
fn the_time_of_the_wheel_is_read_while_the_deck_plays_and_while_it_stands_still() {
    // The time is dark on the bright label of a playing deck and bright
    // on the quiet label of a stopped one: it is read in both states.
    let mut program = program(0);

    let idle = program.time_color();
    program.playing = true;
    let playing = program.time_color();

    assert_ne!(idle, playing, "the time of the wheel keeps its contrast");
}
