// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! app/double_click.rs — the double click of the DJ on a row of a
//! track.
//!
//! `iced` 0.13 has no widget that reports a double click: the tree of
//! the widgets knows the press and the release of the mouse button and
//! nothing else.  The window therefore keeps the last click of the DJ
//! in its state and recognises the double click itself.
//!
//! A double click on the row of a track loads the track onto the deck
//! that has the focus — the way djay Pro does it.  A single click
//! changes nothing: the buttons of the row (preview, deck A, deck B,
//! crate) stay the way they are.
//!
//! The time the two clicks of a double click may lie apart is the
//! length of the window [`DOUBLE_CLICK_WINDOW`].

use std::time::{Duration, Instant};

use phairdj_core::TrackId;

/// The time the two clicks of a double click may lie apart.
///
/// The value is the one of a desktop of the system: two clicks that
/// lie further apart are two single clicks.
pub const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(400);

/// The last click of the DJ on the row of a track.
///
/// The state answers one question: "is the click that comes now the
/// second click of a double click?".
#[derive(Debug, Clone, Default)]
pub struct DoubleClick {
    /// The track of the last click.
    track: Option<TrackId>,
    /// The moment of the last click.
    at: Option<Instant>,
}

impl DoubleClick {
    /// A window that has seen no click yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The click of the DJ on the row of a track.
    ///
    /// The answer is `true` when the click is the second one of a
    /// double click: the same track, not longer ago than
    /// [`DOUBLE_CLICK_WINDOW`].
    ///
    /// The click is remembered either way: the next click on the same
    /// track is judged against this one.
    pub fn register(&mut self, track: TrackId, at: Instant) -> bool {
        let double = match (self.track, self.at) {
            (Some(previous), Some(moment)) => {
                previous == track && at.saturating_duration_since(moment) <= DOUBLE_CLICK_WINDOW
            }
            _ => false,
        };

        self.track = Some(track);
        self.at = Some(at);

        double
    }
}
