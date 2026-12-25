// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! platter_bend.rs — the maths of the hand on the platter.
//!
//! A DJ bends the tempo by turning the platter: the angle the hand
//! turns the wheel by says how much faster or slower the deck plays.
//! The functions here hold that rule, so that the platter itself only
//! has to read the mouse.
//!
//! The rule is simple: a full turn of the platter is worth the share of
//! the speed that [`BEND_FULL_TURN`] names, and the bend never leaves
//! the range the engine accepts.

use std::f32::consts::{PI, TAU};

use iced::Point;

use crate::dj::{JOG_BEND_MAX_DEFAULT, JOG_BEND_MIN_DEFAULT};

/// The speed change a full turn of the platter is worth.
///
/// A full turn of the wheel bends the deck to the end of the range of
/// the bend; a quarter of a turn bends it by a quarter of it.
pub const BEND_FULL_TURN: f32 = 0.5;

/// The angle a drag must pass before the deck is bent.
///
/// The threshold tells a click from a drag: a click that does not move
/// the wheel toggles the transport, as it always did.
pub const DRAG_THRESHOLD_RAD: f32 = 0.12;

/// The distance from the centre in which the angle of the pointer is read.
///
/// Close to the centre the angle of the pointer jumps around; the bend
/// then keeps the value it had.
pub const MIN_RADIUS: f32 = 6.0;

/// The angle of a point around a centre, in radians.
///
/// The answer is `None` when the point lies too close to the centre:
/// there is no angle to read there.
pub fn angle_at(centre: Point, position: Point) -> Option<f32> {
    let dx = position.x - centre.x;
    let dy = position.y - centre.y;
    let radius = (dx * dx + dy * dy).sqrt();

    if radius < MIN_RADIUS {
        return None;
    }

    Some(dy.atan2(dx))
}

/// The angle from one angle to another, in radians.
///
/// The answer lies between −pi and pi, so that a turn over the top of
/// the wheel is not mistaken for a turn the other way round.
pub fn angle_delta(from: f32, to: f32) -> f32 {
    let mut delta = (to - from) % TAU;

    if delta > PI {
        delta -= TAU;
    }

    if delta < -PI {
        delta += TAU;
    }

    delta
}

/// The bend of a deck for a turn of the platter, in radians.
///
/// The value never leaves the range of the engine, so that the studio
/// never asks the engine for a bend it would refuse.  The limits the
/// DJ chose in the settings are applied on top of it, when the studio
/// sends the bend to the deck.
pub fn bend_ratio(total_angle: f32) -> f32 {
    let bend = 1.0 + (total_angle / TAU) * BEND_FULL_TURN;

    bend.clamp(JOG_BEND_MIN_DEFAULT, JOG_BEND_MAX_DEFAULT)
}

/// True when a turn of the platter is a drag and not a click.
pub fn is_drag(total_angle: f32) -> bool {
    total_angle.abs() >= DRAG_THRESHOLD_RAD
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The centre of the wheel in the tests.
    fn centre() -> Point {
        Point::new(66.0, 66.0)
    }

    #[test]
    fn the_angle_of_a_point_is_read_around_the_centre() {
        let angle = angle_at(centre(), Point::new(66.0, 16.0)).expect("the angle is read");

        assert!((angle + PI / 2.0).abs() < 1e-4, "{angle}");
    }

    #[test]
    fn a_point_close_to_the_centre_has_no_angle() {
        assert!(angle_at(centre(), Point::new(67.0, 66.0)).is_none());
    }

    #[test]
    fn a_turn_over_the_top_is_a_small_turn() {
        // From the right of the wheel over the top to the left: the
        // short way round is a quarter of a turn.
        let delta = angle_delta(0.0, PI / 2.0);

        assert!((delta - PI / 2.0).abs() < 1e-4, "{delta}");
    }

    #[test]
    fn a_turn_the_other_way_round_is_negative() {
        let delta = angle_delta(0.0, -PI / 2.0);

        assert!((delta + PI / 2.0).abs() < 1e-4, "{delta}");
    }

    #[test]
    fn a_quarter_turn_bends_the_deck_by_a_quarter() {
        let bend = bend_ratio(TAU / 4.0);

        assert!((bend - 1.0 - BEND_FULL_TURN / 4.0).abs() < 1e-4, "{bend}");
    }

    #[test]
    fn a_turn_the_other_way_round_slows_the_deck_down() {
        let bend = bend_ratio(-TAU / 4.0);

        assert!((bend - 1.0 + BEND_FULL_TURN / 4.0).abs() < 1e-4, "{bend}");
    }

    #[test]
    fn the_bend_never_leaves_the_range_of_the_engine() {
        assert!((bend_ratio(TAU * 4.0) - JOG_BEND_MAX_DEFAULT).abs() < 1e-4);
        assert!((bend_ratio(-TAU * 4.0) - JOG_BEND_MIN_DEFAULT).abs() < 1e-4);
        assert!((bend_ratio(0.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_small_move_is_a_click_and_not_a_drag() {
        assert!(!is_drag(0.0));
        assert!(!is_drag(DRAG_THRESHOLD_RAD / 2.0));
        assert!(is_drag(DRAG_THRESHOLD_RAD));
        assert!(is_drag(-DRAG_THRESHOLD_RAD));
    }
}
