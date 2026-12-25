// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! waveform/loop_overlay.rs — the shaded region of a running loop.
//!
//! While a loop runs on a deck, the region of the loop is shaded on the
//! waveform of the deck: a translucent field over the frames the loop
//! plays, with the in point and the out point marked by two brackets.
//! The DJ sees the loop of the deck without reading the pads.
//!
//! The bounds of the field are the business of this module: a region
//! that lies outside of the file, a file without a length and a region
//! without a length are all cases where nothing is drawn.  The bounds
//! never leave the waveform, so the shading never paints over the edge
//! of the canvas.
//!
//! The colours come from the token set of the theme; this module names
//! no colour of its own and only makes the colour of the caller
//! translucent.

use iced::widget::canvas::{self, Path, Stroke};
use iced::{Color, Point, Size};

/// The transparency of the shaded field of a loop.
///
/// The field is translucent, so the material behind it stays visible.
const SHADE_ALPHA: f32 = 0.22;

/// The length of the caps of the brackets of the in and the out point.
const BRACKET_CAP: f32 = 4.0;

/// The pixel bounds of the shaded region of a loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopOverlayBounds {
    /// The pixel where the region starts.
    pub start_x: f32,
    /// The pixel where the region ends.
    pub end_x: f32,
}

/// The bounds of the shaded region of a loop.
///
/// The region is the pair of the frame the loop starts at and the frame
/// it ends at.  The bounds are the pixels of the two frames on a
/// waveform of the given width; they lie inside the waveform, whatever
/// the region is.
///
/// Nothing is drawn when there is no region, when the region has no
/// length, when the file has no length or when the waveform has no
/// width.  A region that is too narrow for a pixel is drawn as a
/// region of one pixel, so that the DJ still sees that a loop runs.
pub fn loop_overlay_bounds(
    region: Option<(u64, u64)>,
    total_frames: u64,
    width: f32,
) -> Option<LoopOverlayBounds> {
    let (start, end) = region?;

    if total_frames == 0 || width <= 0.0 || end <= start {
        return None;
    }

    let start_x = frame_fraction(start, total_frames) * width;
    let mut end_x = frame_fraction(end, total_frames) * width;

    if end_x <= start_x {
        end_x = (start_x + 1.0).min(width);
    }

    if end_x <= start_x {
        return None;
    }

    Some(LoopOverlayBounds { start_x, end_x })
}

/// The part of the file a frame stands at, between zero and one.
fn frame_fraction(frame: u64, total_frames: u64) -> f32 {
    if total_frames == 0 {
        return 0.0;
    }

    (frame as f32 / total_frames as f32).clamp(0.0, 1.0)
}

/// Draw the shaded region of a running loop.
///
/// The field is translucent, so the peaks of the track stay visible
/// behind it.  The in point and the out point carry a bracket: a
/// hairline with a short cap at the top and at the bottom of the
/// waveform.
pub fn draw_loop_overlay(
    frame: &mut canvas::Frame,
    bounds: LoopOverlayBounds,
    height: f32,
    color: Color,
) {
    let shade = Color::from_rgba(color.r, color.g, color.b, SHADE_ALPHA);

    // The shaded field of the region.
    frame.fill_rectangle(
        Point::new(bounds.start_x, 0.0),
        Size::new(bounds.end_x - bounds.start_x, height),
        shade,
    );

    let hairline = Stroke::default().with_color(color).with_width(1.0);

    // The brackets: the in point opens to the right, the out point
    // opens to the left, so the two of them frame the region.
    for (x, direction) in [(bounds.start_x, 1.0_f32), (bounds.end_x, -1.0_f32)] {
        frame.stroke(
            &Path::line(Point::new(x, 0.0), Point::new(x, height)),
            hairline,
        );

        for y in [0.0, height] {
            frame.stroke(
                &Path::line(Point::new(x, y), Point::new(x + direction * BRACKET_CAP, y)),
                hairline,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_of_the_middle_of_the_file_stands_in_the_middle_of_the_waveform() {
        let bounds = loop_overlay_bounds(Some((500, 750)), 1_000, 400.0).expect("a region");

        assert_eq!(bounds.start_x, 200.0);
        assert_eq!(bounds.end_x, 300.0);
    }

    #[test]
    fn a_region_without_a_length_is_not_drawn() {
        assert!(loop_overlay_bounds(Some((500, 500)), 1_000, 400.0).is_none());
    }

    #[test]
    fn a_deck_without_a_region_shows_nothing() {
        assert!(loop_overlay_bounds(None, 1_000, 400.0).is_none());
    }

    #[test]
    fn a_file_without_a_length_shows_nothing() {
        assert!(loop_overlay_bounds(Some((0, 100)), 0, 400.0).is_none());
    }

    #[test]
    fn a_waveform_without_a_width_shows_nothing() {
        assert!(loop_overlay_bounds(Some((0, 100)), 1_000, 0.0).is_none());
    }

    #[test]
    fn a_region_outside_of_the_file_stays_inside_the_waveform() {
        let bounds = loop_overlay_bounds(Some((900, 1_200)), 1_000, 400.0).expect("a region");

        assert_eq!(bounds.start_x, 360.0);
        assert_eq!(bounds.end_x, 400.0);
        assert!(bounds.end_x <= 400.0, "{bounds:?}");
    }

    #[test]
    fn a_region_that_lies_behind_the_file_shows_nothing() {
        assert!(loop_overlay_bounds(Some((2_000, 3_000)), 1_000, 400.0).is_none());
    }

    #[test]
    fn a_region_that_is_narrower_than_a_pixel_still_shows_one() {
        let bounds = loop_overlay_bounds(Some((100, 101)), 100_000, 400.0).expect("a region");

        assert!(bounds.end_x > bounds.start_x, "{bounds:?}");
        assert!(bounds.end_x <= 400.0, "{bounds:?}");
    }
}
