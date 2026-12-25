// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_drag.rs — the drag of a track of the library into a crate.
//!
//! The DJ takes a track of the library in his hand with the grip of the
//! row and drops it onto a manual crate.  While a track is in the hand,
//! the manual crates are the targets of the drop and they wear the
//! accent of the interface.
//!
//! The rules of the drag:
//!
//!   * a track in the hand is dropped into the crate under the mouse;
//!   * a mouse button that is let go of anywhere else cancels the drag:
//!     nothing is written and the library stays as it was;
//!   * the drag ends with the drop; the window forgets the track that
//!     was in the hand.

use phairdj_core::TrackId;

use crate::app::{AppState, Message};

/// The track that is in the hand of the DJ.
///
/// The state of the drag lives in the window: the drag belongs to the
/// list of the library and not to the studio.
pub fn start(state: &mut AppState, track_id: TrackId) {
    state.dragged_track = Some(track_id);
    state.crate_drop_target = None;
}

/// The mouse button was let go of.
///
/// The track in the hand goes into the crate under the mouse.  A mouse
/// button that is let go of anywhere else cancels the drag.
pub fn release(state: &mut AppState) -> Option<(TrackId, i64)> {
    let dragged = state.dragged_track.take();
    let target = state.crate_drop_target.take();

    match (dragged, target) {
        (Some(track), Some(crate_id)) => Some((track, crate_id)),
        _ => None,
    }
}

/// The mouse entered a manual crate while a track is dragged.
///
/// A crate is only a target when a track is in the hand: otherwise the
/// mouse is only hovering over it.
pub fn enter_crate(state: &mut AppState, crate_id: i64) {
    if state.dragged_track.is_none() {
        return;
    }

    state.crate_drop_target = Some(crate_id);
}

/// The mouse left a manual crate.
///
/// The crate is not a target any more: the drag stays as it is, but the
/// mouse is not over a crate.
pub fn leave_crate(state: &mut AppState, crate_id: i64) {
    if state.crate_drop_target == Some(crate_id) {
        state.crate_drop_target = None;
    }
}

/// The drag ends without a drop.
///
/// The library stays as it was: the track in the hand is forgotten.
pub fn cancel(state: &mut AppState) {
    state.dragged_track = None;
    state.crate_drop_target = None;
}

/// The message of an event of the window.
///
/// The function listens for the mouse button that is let go of: the
/// release ends a drag.  Every other event of the window belongs to the
/// drop of a file and is left alone.
pub fn window_event_message(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
            Some(Message::DragTrackReleased)
        }
        _ => None,
    }
}
