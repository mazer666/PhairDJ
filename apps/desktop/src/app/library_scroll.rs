// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_scroll.rs — the scroll of the lists of tracks.
//!
//! The quick library of the studio and the table of the library panel
//! are two scrollables.  The keyboard moves the selection through the
//! tracks of the list, and the list has to follow: the selected row
//! stays on the screen, whatever the filter does.
//!
//! The shell cannot ask a widget how big it is, so the widget tells
//! it: every redraw the list reports the area that shows the rows and
//! the size of its content ([`ListViewport`]).  With those two numbers
//! the shell knows the height of a row and can say where the list has
//! to scroll to.
//!
//! The scrollable carries a stable name ([`quick_library_id`] and
//! [`library_id`]): the name is the address the shell uses to scroll a
//! list that is not on the screen of the panel that has the focus.

use iced::widget::scrollable::{self, AbsoluteOffset, Id};

/// The list of the quick library of the studio.
pub const QUICK_LIBRARY_ID: &str = "phairdj-quick-library-tracks";

/// The table of the tracks of the library panel.
pub const LIBRARY_ID: &str = "phairdj-library-tracks";

/// The number of rows of the head of a table.
///
/// The head of a table is a row of its own: it stands above the tracks
/// and scrolls with them.
pub const HEAD_ROWS: usize = 1;

/// The height of a row of a list, in pixels.
///
/// The value is the height the shell assumes while the list has not
/// reported its content yet.  It is the height of a row of the table of
/// the library panel, which carries the most text.
pub const ASSUMED_ROW_HEIGHT: f32 = 28.0;

/// The name of the scrollable of the quick library of the studio.
///
/// The name is stable: the shell scrolls the list with it, and a list
/// that changes its name would not be found any more.
pub fn quick_library_id() -> Id {
    Id::new(QUICK_LIBRARY_ID)
}

/// The name of the scrollable of the table of the library panel.
pub fn library_id() -> Id {
    Id::new(LIBRARY_ID)
}

/// Which list of tracks the viewport belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackList {
    /// The quick library of the studio.
    QuickLibrary,
    /// The table of the library panel.
    Library,
}

/// The measurements of a list of tracks.
///
/// The list reports them on every redraw: the area that shows the rows
/// and the size of the content behind them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListViewport {
    /// The height of the area that shows the rows, in pixels.
    pub height: f32,
    /// The height of the content of the list, in pixels.
    pub content_height: f32,
    /// The offset the list is scrolled to, in pixels.
    pub offset: f32,
}

impl ListViewport {
    /// The measurements of the viewport of a list.
    pub fn of(viewport: &scrollable::Viewport) -> Self {
        Self {
            height: viewport.bounds().height,
            content_height: viewport.content_bounds().height,
            offset: viewport.absolute_offset().y,
        }
    }
}

/// The scroll of a list of tracks.
///
/// The shell keeps the scroll of the list itself: the widget cannot be
/// asked how far it is scrolled, and the keyboard has to bring the
/// selected row into view without the mouse.
#[derive(Debug, Clone, Copy, Default)]
pub struct ListScroll {
    /// The offset the list was scrolled to, in pixels.
    offset: f32,
    /// The height of the area that shows the rows, in pixels.
    viewport_height: f32,
    /// The height of the content of the list, in pixels.
    content_height: f32,
    /// The number of rows of the list, the head of the table included.
    rows: usize,
}

impl ListScroll {
    /// A list that has not been measured yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Take the measurements the list reported.
    ///
    /// The list reports the offset it is scrolled to as well: a scroll
    /// of the mouse is the truth about the list, and the shell follows
    /// it instead of fighting with it.
    pub fn viewport(&mut self, viewport: ListViewport) {
        self.viewport_height = viewport.height;
        self.content_height = viewport.content_height;
        self.offset = viewport.offset;
    }

    /// Take the number of rows of the list.
    ///
    /// The head of the table counts as a row: it stands above the
    /// tracks and scrolls with them.
    pub fn rows(&mut self, rows: usize) {
        self.rows = rows;
    }

    /// The height of one row of the list, in pixels.
    ///
    /// The rows of a table have the same height, so the height of a
    /// row is the height of the content divided by the number of rows.
    /// A list that has not reported its content yet is measured with
    /// the height the shell assumes.
    pub fn row_height(&self) -> f32 {
        if self.content_height > 0.0 && self.rows > 0 {
            self.content_height / self.rows as f32
        } else {
            ASSUMED_ROW_HEIGHT
        }
    }

    /// The offset that brings the row with the index into view.
    ///
    /// The row keeps its place in the list while it is in view: the
    /// list only moves when the row would leave the screen.  A list
    /// whose area is not known yet puts the row at the top, which keeps
    /// it in view whatever the height of the area is.
    pub fn offset_for(&self, index: usize) -> f32 {
        let row_height = self.row_height();
        let row_top = (index + HEAD_ROWS) as f32 * row_height;

        if self.viewport_height <= 0.0 {
            return row_top;
        }

        let row_bottom = row_top + row_height;

        if row_top < self.offset {
            return row_top;
        }

        if row_bottom > self.offset + self.viewport_height {
            return (row_bottom - self.viewport_height).max(0.0);
        }

        self.offset
    }

    /// The offset the list has to scroll to for the row with the index.
    ///
    /// The value is `None` when the row is already in view: a list
    /// that is not moved does not scroll.
    pub fn scroll_target(&mut self, index: usize) -> Option<f32> {
        let target = self.offset_for(index);

        if (target - self.offset).abs() < f32::EPSILON {
            return None;
        }

        self.offset = target;
        Some(target)
    }

    /// The task that scrolls the list with the given name to the offset.
    pub fn scroll_task(list: TrackList, offset: f32) -> iced::Task<super::Message> {
        let id = match list {
            TrackList::QuickLibrary => quick_library_id(),
            TrackList::Library => library_id(),
        };

        scrollable::scroll_to(id, AbsoluteOffset { x: 0.0, y: offset })
    }
}

/// Take the measurements a list of tracks reported.
///
/// The shell keeps the measurements of both lists: the keyboard moves
/// the selection through a list, and the list has to follow.
pub fn take_viewport(state: &mut super::AppState, list: TrackList, viewport: ListViewport) {
    let scroll = match list {
        TrackList::QuickLibrary => &mut state.quick_library_scroll,
        TrackList::Library => &mut state.library_scroll,
    };

    scroll.viewport(viewport);
}
