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
//! the shell knows where the list has to scroll to.
//!
//! The height of a row is not part of the measurement: the lists set
//! the height of their rows themselves ([`LIBRARY_ROW_HEIGHT`]), so
//! the arithmetic of the scroll is exact even before the first
//! measurement arrives.
//!
//! The height of the area that shows the rows is a measurement, and it
//! has a second use: the page of the list is as tall as that area (see
//! [`measured_page_rows`]), so that the page keys of the keyboard walk
//! as far as the DJ sees at once.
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

/// The smallest number of rows a page of a list of tracks holds.
///
/// A list that was not measured yet has no page of its own: the page
/// holds one row, so that the page keys still move the selection.
pub const MINIMUM_PAGE_ROWS: usize = 1;

/// The height of a row of a list of tracks, in pixels.
///
/// The value is the truth of the layout and not an assumption: every row
/// of the quick library of the studio and every row of the table of the
/// library panel carries this height, and the head of a table counts as
/// a row of its own.  The arithmetic of the scroll therefore knows the
/// height of a row before the list has reported its size for the first
/// time, and the offset it computes is exact from the first key press.
///
/// The height leaves the room the tallest cell of a row needs (the
/// buttons of the row) and the padding of the row around it.
pub const LIBRARY_ROW_HEIGHT: f32 = 40.0;

/// The number of rows a page of a list of tracks holds.
///
/// The page is as tall as the area that shows the rows: a page of a
/// measured list holds as many rows as the DJ sees at once, so that a
/// jump of a page brings a new part of the list onto the screen.  The
/// quick library of the studio and the table of the library panel are
/// of a different height, and their pages are of a different size as
/// well.
///
/// The height of the area is the truth of the list and not an
/// assumption: the list reports it on every redraw (see
/// [`ListViewport`]).
///
/// A list that was not measured yet, and an area that is too low for a
/// whole row, have a page of one row ([`MINIMUM_PAGE_ROWS`]): the page
/// keys still move the selection, whatever the height of the area is.
pub fn measured_page_rows(viewport_height: f32) -> usize {
    if viewport_height <= 0.0 {
        return MINIMUM_PAGE_ROWS;
    }

    ((viewport_height / LIBRARY_ROW_HEIGHT).floor() as usize).max(MINIMUM_PAGE_ROWS)
}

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
    /// Every row of a list of tracks carries the same height, and the
    /// list sets that height itself: the value is therefore known
    /// before the list has reported its content, and the arithmetic of
    /// the scroll is exact from the first redraw.
    pub fn row_height(&self) -> f32 {
        LIBRARY_ROW_HEIGHT
    }

    /// The height of the area that shows the rows, in pixels.
    ///
    /// The list reports the height of its area on every redraw.  A list
    /// that was not measured yet reports a height of zero: the page of
    /// such a list is the smallest one there is (see
    /// [`measured_page_rows`]).
    pub fn viewport_height(&self) -> f32 {
        self.viewport_height
    }

    /// The offset the list is scrolled to, in pixels.
    ///
    /// The value is the place the list was left at: the keyboard brings
    /// the selected row onto the screen by moving the list, and the
    /// scroll of the mouse overwrites it again.
    ///
    /// The accessor is read by the tests of the navigation of the list:
    /// the shell itself asks the widget for the offset of the list.
    #[cfg(test)]
    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// The height of the content of the list, in pixels.
    ///
    /// The list reports the height of its content on every redraw.  A
    /// list that has not reported yet is measured with the rows it
    /// holds: every row of a list of tracks has the same height.
    pub fn content_height(&self) -> f32 {
        if self.content_height > 0.0 {
            self.content_height
        } else {
            self.rows as f32 * LIBRARY_ROW_HEIGHT
        }
    }

    /// The offset the list cannot scroll past.
    ///
    /// The end of the content is the end of the scroll: a row at the
    /// bottom of the list is brought to the bottom of the area that
    /// shows the rows, and never below it.  A list that knows no end
    /// is not held back.
    fn max_offset(&self) -> f32 {
        let content = self.content_height();

        if content > 0.0 {
            (content - self.viewport_height).max(0.0)
        } else {
            f32::INFINITY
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
        let limit = self.max_offset();

        if row_top < self.offset {
            return row_top.min(limit);
        }

        if row_bottom > self.offset + self.viewport_height {
            return (row_bottom - self.viewport_height).clamp(0.0, limit);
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
