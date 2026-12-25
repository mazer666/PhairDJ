// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phase_waveform.rs — the zoomed waveform strip of the two decks.
//!
//! The strip shows the two decks at the same moment of their tracks:
//! the upper half carries deck A, the lower half deck B, and both are
//! drawn around their own playhead.  The playhead of a deck therefore
//! always sits in the middle of the strip, and the beats of the two
//! tracks can be compared across the centre line — the beatmatching
//! becomes visible at a glance.
//!
//! The window is narrow — a few seconds on each side of the playhead —
//! so the beats are wide apart and can be read without zooming in.
//!
//! The window follows the zoom of the user: the factor of the
//! [`zoom`] module decides how many seconds the strip shows, so the
//! playhead stays in the middle of the strip and the beats stay in
//! step at every level.
//!
//! The helper [`visible_bin_range`] carries the arithmetic of the
//! window and is covered by unit tests; the colours come from the
//! token set of the `theme` module.

use std::ops::Range;

use iced::mouse;
use iced::widget::canvas::{self, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Theme};

use phairdj_audio::WaveformPeaks;

use crate::app::Message;
use crate::theme::TOKENS;

pub mod zoom;

pub use zoom::PHASE_ZOOM_BASE_SECONDS;

/// The half width of the window the strip shows, in seconds.
///
/// Six seconds on each side of the playhead are enough to see the
/// beats that are coming and the beats that just went by.
pub const PHASE_WINDOW_SECONDS: f32 = PHASE_ZOOM_BASE_SECONDS;

/// The number of beat ticks that are drawn in one half of the strip.
///
/// The limit keeps a track with a very fast tempo from filling the
/// memory with ticks that nobody can see.
const MAX_BEAT_TICKS: usize = 512;

/// One deck in the phase strip.
#[derive(Debug, Clone)]
pub struct PhaseDeck {
    /// The peaks of the file, when the analysis is done.
    pub peaks: Option<WaveformPeaks>,
    /// The playhead in frames.
    pub position_frames: u64,
    /// The length of the file in frames.
    pub total_frames: u64,
    /// The tempo of the track, 0.0 when it is unknown.
    pub bpm: f32,
    /// The frame of the first beat of the beatgrid.
    pub first_beat_frame: Option<u64>,
    /// The sample rate the beatgrid refers to.
    pub beatgrid_sample_rate: u32,
    /// The colour of the deck in the strip.
    pub color: Color,
}

/// The strip with the two decks.
#[derive(Debug, Clone)]
pub struct PhaseWaveformProgram {
    /// The upper half of the strip: deck A.
    pub deck_a: PhaseDeck,
    /// The lower half of the strip: deck B.
    pub deck_b: PhaseDeck,
    /// The sample rate the playheads count in.
    pub sample_rate: u32,
    /// The half width of the window at 1x, in seconds.
    pub window_seconds: f32,
    /// The zoom factor of the user.
    ///
    /// The factor decides how many seconds the strip shows on each
    /// side of the playhead; the playhead itself stays in the middle
    /// of the strip at every level.
    pub zoom_factor: f32,
}

impl canvas::Program<Message> for PhaseWaveformProgram {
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

        let half = bounds.height / 2.0;

        self.draw_deck(&mut frame, bounds, &self.deck_a, 0.0, half);
        self.draw_deck(&mut frame, bounds, &self.deck_b, half, half);

        // The line between the two decks.
        frame.stroke(
            &Path::line(Point::new(0.0, half), Point::new(bounds.width, half)),
            Stroke::default().with_color(TOKENS.border).with_width(1.0),
        );

        // The playhead of both decks: the centre line of the strip.
        let centre_x = bounds.width / 2.0;
        frame.stroke(
            &Path::line(
                Point::new(centre_x, 0.0),
                Point::new(centre_x, bounds.height),
            ),
            Stroke::default()
                .with_color(TOKENS.text_bright)
                .with_width(2.0),
        );

        vec![frame.into_geometry()]
    }
}

impl PhaseWaveformProgram {
    /// Draw one half of the strip: the waveform and the beats of a deck.
    fn draw_deck(
        &self,
        frame: &mut canvas::Frame,
        bounds: Rectangle,
        deck: &PhaseDeck,
        top: f32,
        height: f32,
    ) {
        let window_seconds = self.effective_window_seconds();
        let window_frames = window_frames(self.sample_rate, window_seconds) as f32;
        if window_frames <= 0.0 || height <= 0.0 {
            return;
        }

        let middle = top + height / 2.0;
        let amplitude = height / 2.0 - 2.0;
        let position = deck.position_frames.min(deck.total_frames) as f32;

        // The waveform of the deck, zoomed in on the playhead.
        if let Some(peaks) = deck.peaks.as_ref() {
            let count = peaks.peaks_min.len().min(peaks.peaks_max.len());
            let visible = visible_bin_range(
                deck.total_frames,
                deck.position_frames,
                self.sample_rate,
                window_seconds,
                count,
            );

            let color = Color::from_rgba(deck.color.r, deck.color.g, deck.color.b, 0.9);

            for bin in visible {
                let bin_frame = bin_start_frame(deck.total_frames, bin, count) as f32;
                let x = self.x_at_offset(bin_frame - position, window_frames, bounds.width);
                if x < -1.0 || x > bounds.width + 1.0 {
                    continue;
                }

                let low = peaks.peaks_min[bin].clamp(-1.0, 1.0);
                let high = peaks.peaks_max[bin].clamp(-1.0, 1.0);

                frame.stroke(
                    &Path::line(
                        Point::new(x, middle - high * amplitude),
                        Point::new(x, middle - low * amplitude),
                    ),
                    Stroke::default().with_color(color).with_width(1.0),
                );
            }
        }

        // The ticks of the beatgrid: the beats that are in the window.
        let position_seconds = if self.sample_rate == 0 {
            0.0
        } else {
            position / self.sample_rate as f32
        };

        let ticks = beat_ticks_in_window(
            deck.bpm,
            deck.first_beat_frame,
            deck.beatgrid_sample_rate,
            position_seconds - window_seconds,
            position_seconds + window_seconds,
        );

        for tick in ticks {
            let offset = (tick.time_seconds - position_seconds) * self.sample_rate as f32;
            let x = self.x_at_offset(offset, window_frames, bounds.width);

            let color = if tick.is_bar {
                TOKENS.text_subtle
            } else {
                TOKENS.border
            };

            frame.stroke(
                &Path::line(Point::new(x, top), Point::new(x, top + height)),
                Stroke::default().with_color(color).with_width(1.0),
            );
        }
    }

    /// The half width of the window, in seconds.
    ///
    /// The window follows the zoom of the user: at 1x it is the
    /// window of the strip, at 4x a quarter of it.
    pub fn effective_window_seconds(&self) -> f32 {
        zoom::zoom_window_seconds(self.window_seconds, self.zoom_factor)
    }

    /// The place on the strip of a frame that lies near the playhead.
    ///
    /// The playhead sits in the middle of the strip; a frame that lies
    /// a whole window before it lies at the left edge, a frame that
    /// lies a whole window after it at the right edge.
    fn x_at_offset(&self, offset_frames: f32, window_frames: f32, width: f32) -> f32 {
        width / 2.0 + (offset_frames / window_frames) * (width / 2.0)
    }
}

/// The range of the bins that lie in the window around the playhead.
///
/// The window reaches `window_seconds` on each side of the playhead.
/// The bins of a file cover the whole track, so only the bins that
/// lie in the window are drawn; the range is clipped at the start and
/// at the end of the track.
///
/// A file without frames and a waveform without bins have no visible
/// range at all.
pub fn visible_bin_range(
    total_frames: u64,
    position_frames: u64,
    sample_rate: u32,
    window_seconds: f32,
    num_bins: usize,
) -> Range<usize> {
    if num_bins == 0 || total_frames == 0 {
        return 0..0;
    }

    let bins = num_bins as u64;
    let position = position_frames.min(total_frames);
    let window = window_frames(sample_rate, window_seconds);

    let start = position.saturating_sub(window);
    let end = position.saturating_add(window).min(total_frames);

    let first = (start * bins / total_frames).min(bins - 1);
    let last = (end * bins / total_frames).saturating_add(1).min(bins);
    let last = last.max(first + 1);

    first as usize..last as usize
}

/// The frame the bin of a waveform starts at.
///
/// The bins cover the file evenly: the first bin starts at the frame
/// zero, the last one at the frame before the end of the file.
pub fn bin_start_frame(total_frames: u64, bin: usize, num_bins: usize) -> u64 {
    if num_bins == 0 {
        return 0;
    }

    let bins = num_bins as u64;
    (bin as u64).min(bins - 1) * total_frames / bins
}

/// A tick of the beatgrid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatTick {
    /// The time of the beat, in seconds from the start of the track.
    pub time_seconds: f32,
    /// True when the beat is the first beat of a bar.
    pub is_bar: bool,
}

/// The beats of a track that lie in a window of seconds.
///
/// The beats are counted from the beatgrid of the track; without a
/// grid the track starts at its first beat.  A track without a tempo
/// has no beats at all.
pub fn beat_ticks_in_window(
    bpm: f32,
    first_beat_frame: Option<u64>,
    sample_rate: u32,
    start_seconds: f32,
    end_seconds: f32,
) -> Vec<BeatTick> {
    if bpm <= 0.0 || sample_rate == 0 || !is_positive_seconds(end_seconds - start_seconds) {
        return Vec::new();
    }

    let seconds_per_beat = 60.0 / bpm;
    if !seconds_per_beat.is_finite() || seconds_per_beat <= 0.0 {
        return Vec::new();
    }

    let first = first_beat_frame.unwrap_or(0) as f32 / sample_rate as f32;

    // The index of the first beat at or after the start of the window.
    let mut index = ((start_seconds - first) / seconds_per_beat).floor();
    if index < 0.0 {
        index = 0.0;
    }

    let mut ticks = Vec::new();
    let mut time = first + index * seconds_per_beat;

    while time <= end_seconds && ticks.len() < MAX_BEAT_TICKS {
        if time >= start_seconds {
            ticks.push(BeatTick {
                time_seconds: time,
                is_bar: (index as i64).rem_euclid(4) == 0,
            });
        }

        index += 1.0;
        time = first + index * seconds_per_beat;
    }

    ticks
}

/// The window around the playhead, in frames.
fn window_frames(sample_rate: u32, window_seconds: f32) -> u64 {
    if sample_rate == 0 || !is_positive_seconds(window_seconds) {
        return 0;
    }

    let frames = (window_seconds * sample_rate as f32).round();
    if !frames.is_finite() || frames < 0.0 {
        return 0;
    }

    frames as u64
}

/// True when a number of seconds is a usable span of time.
///
/// A span that is zero, negative or broken cannot describe a window.
fn is_positive_seconds(seconds: f32) -> bool {
    seconds.is_finite() && seconds > 0.0
}

#[cfg(test)]
mod tests {
    use phairdj_core::config::phase_zoom::PHASE_ZOOM_LEVELS;

    use super::*;

    /// The sample rate of the tests.
    const RATE: u32 = 44_100;

    /// The length of the track of the tests, in frames: three minutes.
    const LENGTH: u64 = RATE as u64 * 180;

    /// The number of bins of the tests.
    const BINS: usize = 1600;

    #[test]
    fn a_file_without_frames_has_no_visible_bins() {
        assert_eq!(visible_bin_range(0, 0, RATE, 6.0, BINS), 0..0);
    }

    #[test]
    fn a_waveform_without_bins_has_no_visible_bins() {
        assert_eq!(visible_bin_range(LENGTH, LENGTH / 2, RATE, 6.0, 0), 0..0);
    }

    #[test]
    fn the_window_is_centred_on_the_playhead() {
        let range = visible_bin_range(LENGTH, LENGTH / 2, RATE, 6.0, BINS);

        // Twelve seconds of a track of three minutes: a hundred and six
        // to a hundred and eight bins of a thousand six hundred.
        assert!(range.start >= 744 && range.start <= 748, "{range:?}");
        assert!(range.end >= 852 && range.end <= 856, "{range:?}");
    }

    #[test]
    fn the_window_is_clipped_at_the_start_of_the_track() {
        let range = visible_bin_range(LENGTH, 0, RATE, 6.0, BINS);

        assert_eq!(range.start, 0);
        // Six seconds of a track of three minutes: about fifty-three
        // bins of a thousand six hundred.
        assert!(range.end >= 53 && range.end <= 55, "{range:?}");
    }

    #[test]
    fn the_window_is_clipped_at_the_end_of_the_track() {
        let range = visible_bin_range(LENGTH, LENGTH, RATE, 6.0, BINS);

        assert_eq!(range.end, BINS);
        assert!(range.start >= 1545 && range.start <= 1548, "{range:?}");
    }

    #[test]
    fn a_track_shorter_than_the_window_shows_the_whole_track() {
        let short = RATE as u64 * 2;
        let range = visible_bin_range(short, short / 2, RATE, 6.0, BINS);

        assert_eq!(range.start, 0);
        assert_eq!(range.end, BINS);
    }

    #[test]
    fn a_window_without_a_clock_shows_the_bin_of_the_playhead() {
        let range = visible_bin_range(LENGTH, LENGTH / 2, 0, 6.0, BINS);

        assert_eq!(range.len(), 1);
        assert_eq!(range.start, 800);
    }

    #[test]
    fn the_bins_cover_the_whole_track() {
        assert_eq!(bin_start_frame(LENGTH, 0, BINS), 0);
        assert_eq!(bin_start_frame(LENGTH, 1, BINS), LENGTH / BINS as u64);
        assert_eq!(
            bin_start_frame(LENGTH, BINS - 1, BINS),
            (BINS - 1) as u64 * LENGTH / BINS as u64
        );
    }

    #[test]
    fn the_beats_of_a_track_are_spaced_by_the_tempo() {
        let ticks = beat_ticks_in_window(120.0, None, RATE, 0.0, 2.0);

        assert_eq!(ticks.len(), 5);
        assert!((ticks[0].time_seconds - 0.0).abs() < 1e-4, "{ticks:?}");
        assert!((ticks[1].time_seconds - 0.5).abs() < 1e-4, "{ticks:?}");
        assert!((ticks[4].time_seconds - 2.0).abs() < 1e-4, "{ticks:?}");
    }

    #[test]
    fn every_fourth_beat_starts_a_bar() {
        let ticks = beat_ticks_in_window(120.0, None, RATE, 0.0, 2.0);

        assert!(ticks[0].is_bar);
        assert!(!ticks[1].is_bar);
        assert!(!ticks[2].is_bar);
        assert!(!ticks[3].is_bar);
        assert!(ticks[4].is_bar);
    }

    #[test]
    fn the_beats_follow_the_grid_of_the_track() {
        // 120 BPM is one beat every half second; the grid starts half a
        // second into the file.
        let ticks = beat_ticks_in_window(120.0, Some(22_050), RATE, 0.0, 2.0);

        assert_eq!(ticks.len(), 4);
        assert!((ticks[0].time_seconds - 0.5).abs() < 1e-4, "{ticks:?}");
        assert!((ticks[1].time_seconds - 1.0).abs() < 1e-4, "{ticks:?}");
        assert!((ticks[3].time_seconds - 2.0).abs() < 1e-4, "{ticks:?}");
    }

    #[test]
    fn only_the_beats_of_the_window_are_counted() {
        let ticks = beat_ticks_in_window(120.0, None, RATE, 10.0, 12.0);

        assert_eq!(ticks.len(), 5);
        assert!((ticks[0].time_seconds - 10.0).abs() < 1e-4, "{ticks:?}");
        assert!((ticks[4].time_seconds - 12.0).abs() < 1e-4, "{ticks:?}");
    }

    #[test]
    fn a_track_without_a_tempo_has_no_beats() {
        assert!(beat_ticks_in_window(0.0, None, RATE, 0.0, 10.0).is_empty());
        assert!(beat_ticks_in_window(120.0, None, 0, 0.0, 10.0).is_empty());
        assert!(beat_ticks_in_window(120.0, None, RATE, 10.0, 10.0).is_empty());
    }

    /// The number of bins the strip shows at a zoom level.
    fn visible_bins_at_zoom(zoom_factor: f32) -> usize {
        let program = PhaseWaveformProgram {
            deck_a: empty_deck(),
            deck_b: empty_deck(),
            sample_rate: RATE,
            window_seconds: PHASE_WINDOW_SECONDS,
            zoom_factor,
        };

        let window = program.effective_window_seconds();

        visible_bin_range(LENGTH, LENGTH / 2, RATE, window, BINS).len()
    }

    /// A deck without a track, for the tests of the program.
    fn empty_deck() -> PhaseDeck {
        PhaseDeck {
            peaks: None,
            position_frames: 0,
            total_frames: 0,
            bpm: 0.0,
            first_beat_frame: None,
            beatgrid_sample_rate: RATE,
            color: TOKENS.deck_a,
        }
    }

    #[test]
    fn the_window_shrinks_with_the_zoom_of_the_user() {
        let overview = visible_bins_at_zoom(0.5);
        let default = visible_bins_at_zoom(1.0);
        let tight = visible_bins_at_zoom(2.0);
        let transient = visible_bins_at_zoom(4.0);

        // A wider window shows more of the track, a tighter one shows
        // less; the count of the bins follows the window.
        assert!(overview > default, "{overview} {default}");
        assert!(default > tight, "{default} {tight}");
        assert!(tight > transient, "{tight} {transient}");

        // The window of 0.5x is twice as wide as the window of 1x, so
        // it holds about twice the bins.
        let ratio = overview as f32 / default as f32;
        assert!((ratio - 2.0).abs() < 0.1, "{ratio}");
    }

    #[test]
    fn the_beats_stay_inside_the_zoomed_window() {
        let position_seconds = 60.0;

        for zoom_factor in PHASE_ZOOM_LEVELS {
            let window = zoom::zoom_window_seconds(PHASE_WINDOW_SECONDS, zoom_factor);
            let ticks = beat_ticks_in_window(
                120.0,
                None,
                RATE,
                position_seconds - window,
                position_seconds + window,
            );

            assert!(!ticks.is_empty(), "{zoom_factor}");

            for tick in &ticks {
                assert!(
                    tick.time_seconds >= position_seconds - window - 1e-4,
                    "{zoom_factor} {tick:?}"
                );
                assert!(
                    tick.time_seconds <= position_seconds + window + 1e-4,
                    "{zoom_factor} {tick:?}"
                );
            }
        }
    }

    #[test]
    fn the_zoomed_window_keeps_the_beat_around_the_playhead() {
        // The beat of the track that lies on the playhead stays the
        // middle of the strip at every zoom level.
        let position_seconds = 60.0;

        for zoom_factor in PHASE_ZOOM_LEVELS {
            let window = zoom::zoom_window_seconds(PHASE_WINDOW_SECONDS, zoom_factor);
            let ticks = beat_ticks_in_window(
                120.0,
                None,
                RATE,
                position_seconds - window,
                position_seconds + window,
            );

            let on_playhead = ticks
                .iter()
                .find(|tick| (tick.time_seconds - position_seconds).abs() < 1e-3);

            assert!(on_playhead.is_some(), "{zoom_factor} {ticks:?}");
        }
    }
}
