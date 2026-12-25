// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! waveform.rs — the waveform of a deck and the peak meters.
//!
//! The waveform is drawn from the real peak data of the engine: the
//! analysis of the file runs in the studio module, the drawing happens
//! here.  The waveform is a canvas, so a click in it seeks the deck to
//! the position under the mouse.
//!
//! The colours come from the token set of the `theme` module; the accent
//! of the deck decides the colour of the waveform.

use iced::mouse;
use iced::widget::canvas::{self, Path, Stroke};
use iced::{alignment, Color, Font, Pixels, Point, Rectangle, Renderer, Size, Theme};

use phairdj_audio::WaveformPeaks;

use crate::app::Message;
use crate::dj::{DjMessage, PhraseMarker, DECK_A, HOT_CUE_SLOTS};
use crate::theme::TOKENS;

mod loop_overlay;

use loop_overlay::loop_overlay_bounds;

// The text of a canvas is the text of the graphics of the renderer; the
// name of the widget of the same purpose would shadow it.
use iced::advanced::graphics::core::text::{LineHeight, Shaping};
use iced::widget::canvas::Text as CanvasText;

/// The waveform of one deck.
#[derive(Debug, Clone)]
pub struct WaveformProgram {
    /// The deck the waveform belongs to.
    pub deck: u32,
    /// The peaks of the file, when the analysis is done.
    pub peaks: Option<WaveformPeaks>,
    /// The playhead in frames.
    pub position_frames: u64,
    /// The length of the file in frames.
    pub total_frames: u64,
    /// The cue point, when one is set.
    pub cue_frame: Option<u64>,
    /// The hot cue points of the deck, one per pad.
    ///
    /// The marker of a pad has the colour of the pad, so the cue point
    /// and its pad are recognised as one thing.
    pub hot_cues: [Option<u64>; HOT_CUE_SLOTS],
    /// The names the user gave to the hot cue pads.
    ///
    /// A named pad draws its name on the waveform, so that the cue
    /// points can be told apart without reading the pads.
    pub hot_cue_labels: [Option<String>; HOT_CUE_SLOTS],
    /// The colours the user chose for the hot cue pads.
    ///
    /// A pad without a chosen colour wears the colour of its slot.
    pub hot_cue_colors: [Option<u8>; HOT_CUE_SLOTS],
    /// The tempo of the track, 0.0 when it is unknown.
    pub bpm: f32,
    /// The frame of the first beat of the beatgrid.
    pub first_beat_frame: Option<u64>,
    /// The sample rate the beatgrid frames refer to.
    pub beatgrid_sample_rate: u32,
    /// The length of the file in seconds.
    pub total_seconds: f32,
    /// The hidden playhead of the slip mode, in frames.
    ///
    /// The ghost playhead shows where the deck resumes when the slip
    /// mode is released; it is only drawn while the slip mode runs.
    pub slip_frame: Option<u64>,
    /// The phrases of the track, when they were detected (BPM-004).
    ///
    /// The markers stand on the downbeats of the phrases; the waveform
    /// draws a tick for every phrase and a flag for every section.
    pub phrases: Vec<PhraseMarker>,
    /// The region of the loop that runs on the deck, in frames.
    ///
    /// The region is the pair of the frame the loop starts at and the
    /// frame it ends at.  It is empty while no loop runs.
    pub loop_region: Option<(u64, u64)>,
    /// True while a loop runs on the deck.
    pub loop_enabled: bool,
    /// True while the loop of the deck is a beat-roll.
    ///
    /// A beat-roll is a loop of a fraction of a beat; it is shaded in
    /// another colour, so the DJ tells it apart from an auto loop.
    pub is_beat_roll: bool,
}

impl WaveformProgram {
    /// The accent colour of the deck the waveform belongs to.
    fn accent(&self) -> Color {
        if self.deck == DECK_A {
            TOKENS.deck_a
        } else {
            TOKENS.deck_b
        }
    }
}

impl canvas::Program<Message> for WaveformProgram {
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

        let frame = frame_at_x(position.x - bounds.x, bounds.width, self.total_frames);

        (
            canvas::event::Status::Captured,
            Some(Message::Dj(DjMessage::Seek {
                deck: self.deck,
                frame,
            })),
        )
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

        // The surface of the waveform.
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), TOKENS.background);

        let middle = bounds.height / 2.0;

        // The zero line in the middle of the waveform.
        frame.stroke(
            &Path::line(Point::new(0.0, middle), Point::new(bounds.width, middle)),
            Stroke::default().with_color(TOKENS.border).with_width(1.0),
        );

        if let Some(peaks) = self.peaks.as_ref() {
            self.draw_peaks(&mut frame, bounds, peaks);
        }

        // The ticks of the beatgrid: a hairline for every beat and a
        // brighter line for every bar.
        self.draw_beat_ticks(&mut frame, bounds);

        // The flags of the sections along the top edge of the
        // waveform: the DJ sees the form of the track at a glance
        // (BPM-004).
        self.draw_phrase_flags(&mut frame, bounds);

        // The region of the loop that runs: a shaded field with the in
        // point and the out point of the loop as brackets.  A beat-roll
        // wears another colour than an auto loop.
        if self.loop_enabled {
            if let Some(overlay) =
                loop_overlay_bounds(self.loop_region, self.total_frames, bounds.width)
            {
                let color = if self.is_beat_roll {
                    TOKENS.info
                } else {
                    self.accent()
                };

                loop_overlay::draw_loop_overlay(&mut frame, overlay, bounds.height, color);
            }
        }

        // The cue marker.
        if let Some(cue) = self.cue_frame {
            let x = x_at_frame(cue, self.total_frames, bounds.width);
            frame.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                Stroke::default().with_color(TOKENS.warning).with_width(2.0),
            );
        }

        // The markers of the hot cue points, one per pad.  Every pad has
        // its own colour, so the eight cue points can be told apart.  A
        // pad with a name draws that name on the waveform.
        for slot in 0..HOT_CUE_SLOTS {
            let Some(cue) = self.hot_cues[slot] else {
                continue;
            };

            let x = x_at_frame(cue, self.total_frames, bounds.width);
            let color = self.hot_cue_color(slot);

            frame.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                Stroke::default().with_color(color).with_width(2.0),
            );

            if let Some(label) = self.hot_cue_labels[slot].as_deref() {
                self.draw_hot_cue_label(&mut frame, bounds, x, label, color);
            }
        }

        // The ghost playhead of the slip mode: the place where the deck
        // resumes when the mode is released.  It is drawn translucent,
        // so it never hides the material behind it.
        if let Some(slip) = self.slip_frame {
            let x = x_at_frame(slip, self.total_frames, bounds.width);
            let ghost = Color::from_rgba(TOKENS.info.r, TOKENS.info.g, TOKENS.info.b, 0.45);

            frame.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                Stroke::default().with_color(ghost).with_width(2.0),
            );
        }

        // The playhead.
        let x = x_at_frame(self.position_frames, self.total_frames, bounds.width);
        frame.stroke(
            &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
            Stroke::default()
                .with_color(TOKENS.text_bright)
                .with_width(2.0),
        );

        vec![frame.into_geometry()]
    }
}

impl WaveformProgram {
    /// Draw the peaks of the file.
    fn draw_peaks(&self, frame: &mut canvas::Frame, bounds: Rectangle, peaks: &WaveformPeaks) {
        let count = peaks.peaks_min.len().min(peaks.peaks_max.len());
        if count == 0 {
            return;
        }

        let accent = self.accent();
        let color = Color::from_rgba(accent.r, accent.g, accent.b, 0.85);
        let middle = bounds.height / 2.0;
        let step = bounds.width / count as f32;

        for index in 0..count {
            let low = peaks.peaks_min[index].clamp(-1.0, 1.0);
            let high = peaks.peaks_max[index].clamp(-1.0, 1.0);

            let x = index as f32 * step + step / 2.0;
            let top = middle - high * middle;
            let bottom = middle - low * middle;

            frame.stroke(
                &Path::line(Point::new(x, top), Point::new(x, bottom)),
                Stroke::default().with_color(color).with_width(1.0),
            );
        }
    }
}

impl WaveformProgram {
    /// Draw the ticks of the beatgrid.
    ///
    /// Every beat gets a hairline; every fourth beat — the bar line —
    /// gets a brighter line.  Ticks that would fall on the same pixel
    /// are left out: they would only make the line darker.
    fn draw_beat_ticks(&self, frame: &mut canvas::Frame, bounds: Rectangle) {
        let times = beat_tick_times(
            self.bpm,
            self.first_beat_frame,
            self.beatgrid_sample_rate,
            self.total_seconds,
        );

        let mut last_x = f32::NEG_INFINITY;

        for (index, time) in times.iter().enumerate() {
            let x = (time / self.total_seconds).clamp(0.0, 1.0) * bounds.width;
            if x - last_x < 1.0 {
                continue;
            }
            last_x = x;

            let color = if index % 4 == 0 {
                TOKENS.text_subtle
            } else {
                TOKENS.border
            };

            frame.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                Stroke::default().with_color(color).with_width(1.0),
            );
        }
    }
}

impl WaveformProgram {
    /// The colour of the marker of a hot cue pad.
    ///
    /// A pad that wears a colour of the user wears that colour; a pad
    /// without a chosen colour wears the colour of its slot.
    fn hot_cue_color(&self, slot: usize) -> Color {
        match self.hot_cue_colors[slot] {
            Some(color_slot) => crate::theme::hot_cue_color(color_slot as usize),
            None => crate::theme::hot_cue_color(slot),
        }
    }
}

impl WaveformProgram {
    /// Draw the ticks and the flags of the phrases.
    ///
    /// Every phrase gets a hairline at its downbeat; every section
    /// gets a short flag at the top edge of the waveform, in the
    /// colour of the section.
    fn draw_phrase_flags(&self, frame: &mut canvas::Frame, bounds: Rectangle) {
        if self.phrases.is_empty() {
            return;
        }

        let flag_height = 6.0_f32;

        for marker in &self.phrases {
            let x = x_at_frame(marker.start_frame, self.total_frames, bounds.width);
            let color = crate::theme::section_color(marker.kind);

            // The hairline of the boundary of the phrase.
            frame.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                Stroke::default().with_color(color).with_width(1.0),
            );

            // The flag of the section at the top edge.
            frame.fill_rectangle(Point::new(x, 0.0), Size::new(3.0, flag_height), color);
        }
    }
}

impl WaveformProgram {
    /// Draw the name of a hot cue pad on the waveform.
    ///
    /// The name stands on a flag at the top edge of the waveform, in the
    /// colour of the pad, so that the cue point of the pad can be found
    /// on the waveform without reading the pads.
    fn draw_hot_cue_label(
        &self,
        frame: &mut canvas::Frame,
        bounds: Rectangle,
        x: f32,
        label: &str,
        color: Color,
    ) {
        let flag_height = 11.0_f32;
        let flag_width = (label.chars().count() as f32 * 5.5 + 4.0).min(bounds.width);

        // The flag of the name; it holds the text of the name.
        frame.fill_rectangle(
            Point::new(x, 0.0),
            Size::new(flag_width, flag_height),
            color,
        );

        frame.fill_text(CanvasText {
            content: label.to_string(),
            position: Point::new(x + 2.0, flag_height / 2.0),
            color: TOKENS.background,
            size: Pixels(9.0),
            line_height: LineHeight::from(Pixels(11.0)),
            font: Font::DEFAULT,
            horizontal_alignment: alignment::Horizontal::Left,
            vertical_alignment: alignment::Vertical::Center,
            shaping: Shaping::default(),
        });
    }
}

// ---------------------------------------------------------------------------
// The maths of the waveform
// ---------------------------------------------------------------------------

/// The largest number of beat ticks that are drawn.
///
/// A tick that is closer than a pixel to the one before it is left out
/// anyway; the limit keeps a very long track from filling the memory
/// with positions nobody can see.
pub const MAX_BEAT_TICKS: usize = 4096;

/// The times of the beats of a track, in seconds.
///
/// The first beat is the one the beatgrid names; without a grid the
/// track starts at the first beat.  The times are counted in seconds,
/// because the grid of the file and the length of the deck may use
/// different sample rates.
pub fn beat_tick_times(
    bpm: f32,
    first_beat_frame: Option<u64>,
    sample_rate: u32,
    total_seconds: f32,
) -> Vec<f32> {
    if bpm <= 0.0 || sample_rate == 0 || total_seconds <= 0.0 {
        return Vec::new();
    }

    let seconds_per_beat = 60.0 / bpm;
    if !seconds_per_beat.is_finite() || seconds_per_beat <= 0.0 {
        return Vec::new();
    }

    let first = first_beat_frame.unwrap_or(0) as f32 / sample_rate as f32;
    let mut times = Vec::new();
    let mut time = first;

    while time < total_seconds && times.len() < MAX_BEAT_TICKS {
        times.push(time);
        time += seconds_per_beat;
    }

    times
}

/// The frame under a position of the mouse.
///
/// A click at the left edge seeks to the start, a click at the right
/// edge seeks to the end.  A click outside of the waveform seeks to the
/// nearest end.
pub fn frame_at_x(x: f32, width: f32, total_frames: u64) -> u64 {
    if total_frames == 0 || width <= 0.0 {
        return 0;
    }

    let ratio = (x / width).clamp(0.0, 1.0);
    (ratio * total_frames as f32).round() as u64
}

/// The position of a frame in the waveform.
pub fn x_at_frame(frame: u64, total_frames: u64, width: f32) -> f32 {
    if total_frames == 0 || width <= 0.0 {
        return 0.0;
    }

    let ratio = (frame as f32 / total_frames as f32).clamp(0.0, 1.0);
    ratio * width
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_at_the_left_edge_seeks_to_the_start() {
        assert_eq!(frame_at_x(0.0, 400.0, 1000), 0);
    }

    #[test]
    fn a_click_at_the_right_edge_seeks_to_the_end() {
        assert_eq!(frame_at_x(400.0, 400.0, 1000), 1000);
    }

    #[test]
    fn a_click_in_the_middle_seeks_to_the_middle() {
        assert_eq!(frame_at_x(200.0, 400.0, 1000), 500);
    }

    #[test]
    fn a_click_outside_of_the_waveform_seeks_to_the_nearest_end() {
        assert_eq!(frame_at_x(-50.0, 400.0, 1000), 0);
        assert_eq!(frame_at_x(900.0, 400.0, 1000), 1000);
    }

    #[test]
    fn an_empty_file_has_no_position_to_seek_to() {
        assert_eq!(frame_at_x(120.0, 400.0, 0), 0);
        assert_eq!(x_at_frame(120, 0, 400.0), 0.0);
    }

    #[test]
    fn the_beat_ticks_start_at_the_first_beat_of_the_grid() {
        // 120 BPM is one beat every half second; the grid starts half a
        // second into the file.
        let times = beat_tick_times(120.0, Some(22_050), 44_100, 10.0);
        assert_eq!(times.len(), 19);
        assert!((times[0] - 0.5).abs() < 1e-4, "{times:?}");
        assert!((times[1] - 1.0).abs() < 1e-4, "{times:?}");
    }

    #[test]
    fn a_track_without_a_grid_starts_at_its_first_beat() {
        let times = beat_tick_times(120.0, None, 44_100, 4.0);
        assert_eq!(times.len(), 8);
        assert!((times[0] - 0.0).abs() < 1e-4, "{times:?}");
        assert!((times[1] - 0.5).abs() < 1e-4, "{times:?}");
    }

    #[test]
    fn a_track_without_a_tempo_has_no_ticks() {
        assert!(beat_tick_times(0.0, None, 44_100, 10.0).is_empty());
        assert!(beat_tick_times(120.0, None, 0, 10.0).is_empty());
        assert!(beat_tick_times(120.0, None, 44_100, 0.0).is_empty());
    }

    #[test]
    fn the_ticks_stop_at_the_end_of_the_track() {
        let times = beat_tick_times(120.0, None, 44_100, 2.5);
        assert_eq!(times.len(), 5);
        assert!(times[4] < 2.5, "{times:?}");
    }

    #[test]
    fn the_position_of_a_frame_is_the_mirror_of_the_seek() {
        let width = 640.0;
        let total = 44_100 * 180;

        for frame in [0, 1_000, total / 2, total - 1, total] {
            let x = x_at_frame(frame, total, width);
            assert_eq!(frame_at_x(x, width, total), frame);
        }
    }

    #[test]
    fn the_shaded_region_of_a_loop_stays_inside_the_waveform() {
        let width = 640.0;
        let total = 44_100 * 180;

        // The region in the middle of the file.
        let bounds =
            loop_overlay_bounds(Some((total / 4, total / 2)), total, width).expect("a region");
        assert!(bounds.start_x >= 0.0 && bounds.end_x <= width, "{bounds:?}");
        assert_eq!(bounds.start_x, 160.0);
        assert_eq!(bounds.end_x, 320.0);
    }

    #[test]
    fn the_shaded_region_of_a_loop_that_leaves_the_file_is_clamped() {
        let width = 640.0;
        let total = 44_100 * 180;

        let bounds = loop_overlay_bounds(Some((total - 100, total + 1_000)), total, width)
            .expect("a region");
        assert!(bounds.start_x >= 0.0 && bounds.end_x <= width, "{bounds:?}");
        assert_eq!(bounds.end_x, width);
    }

    #[test]
    fn a_deck_without_a_loop_shows_no_shaded_region() {
        assert!(loop_overlay_bounds(None, 44_100 * 180, 640.0).is_none());
    }
}
