// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/level_bars.rs — the drawing of a level bar.
//!
//! One routine serves every bar of the studio: the two bars of the
//! meter of the master output and the two bars of a channel of a deck.
//! A bar is drawn in the colours of the zones of the scale — green
//! while there is headroom, amber when the level is high and red close
//! to the ceiling — and the peak that was held stands on it as a thin
//! line.
//!
//! The helper draws a bar; the caller decides where the bar stands and
//! how big it is.  The direction of the bar is a part of the helper,
//! because the meter of the master is read from the left to the right
//! and the meter of a channel from the bottom to the top.
//!
//! The colours come from the token set of the theme; this module names
//! no colour of its own.

use iced::widget::canvas;
use iced::{Point, Rectangle, Size};

use crate::dj::{linear_to_dbfs, meter_fraction, METER_AMBER_DBFS, METER_RED_DBFS};
use crate::theme::TOKENS;

/// The settings of the level meter.
use phairdj_core::config::MeterSettings;

/// The direction a bar grows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarDirection {
    /// The bar grows to the right: the bars of the meter of the master.
    Horizontal,
    /// The bar grows upwards: the bars of a channel of a deck.
    Vertical,
}

/// The drawing of one level bar.
///
/// The helper owns the arithmetic of the bar: the part of the scale a
/// level fills, the colours of the zones it crosses and the place of the
/// peak that was held.
#[derive(Debug, Clone, Copy)]
pub struct LevelBar<'a> {
    /// The settings of the meter: the floor of the scale and the rest.
    pub meter: &'a MeterSettings,
    /// The direction the bar grows in.
    pub direction: BarDirection,
}

impl<'a> LevelBar<'a> {
    /// The part of the bar a level fills.
    ///
    /// The scale of the bar is stretched in its quiet part, exactly like
    /// the scale of the meter of the master.
    fn fraction(&self, level: f32) -> f32 {
        meter_fraction(linear_to_dbfs(level, self.meter), self.meter)
    }

    /// The part of the bar where the amber zone begins.
    fn amber_fraction(&self) -> f32 {
        meter_fraction(METER_AMBER_DBFS, self.meter)
    }

    /// The part of the bar where the red zone begins.
    fn red_fraction(&self) -> f32 {
        meter_fraction(METER_RED_DBFS, self.meter)
    }

    /// Draw the filled part of the bar.
    ///
    /// The bar is filled in the colours of the scale: green while there
    /// is headroom, amber when the level is high and red close to the
    /// ceiling of the output.  A level that is not a number fills
    /// nothing, because the meter never shows a level it cannot read.
    pub fn draw_level(&self, frame: &mut canvas::Frame, rect: Rectangle, level: f32) {
        let fraction = self.fraction(level);
        let amber = self.amber_fraction();
        let red = self.red_fraction();

        let normal = fraction.min(amber);
        let high = (fraction - amber).clamp(0.0, red - amber);
        let critical = (fraction - red).max(0.0);

        self.fill(frame, rect, 0.0, normal, TOKENS.success);
        self.fill(frame, rect, amber, high, TOKENS.warning);
        self.fill(frame, rect, red, critical, TOKENS.danger);
    }

    /// Draw the peak that was held over the bar.
    ///
    /// The peak is a thin line that stands where the peak was: it stays
    /// visible for a moment and then falls with the held peak, so a
    /// short transient does not vanish between two ticks.
    pub fn draw_peak_hold(&self, frame: &mut canvas::Frame, rect: Rectangle, hold: f32) {
        let fraction = self.fraction(hold);
        if fraction <= 0.0 {
            return;
        }

        match self.direction {
            BarDirection::Horizontal => frame.fill_rectangle(
                Point::new(rect.x + fraction * rect.width - 1.0, rect.y),
                Size::new(2.0, rect.height),
                TOKENS.text_bright,
            ),
            BarDirection::Vertical => frame.fill_rectangle(
                Point::new(rect.x, rect.y + rect.height - fraction * rect.height - 1.0),
                Size::new(rect.width, 2.0),
                TOKENS.text_bright,
            ),
        }
    }

    /// Draw one part of the bar, in the colour of its zone.
    ///
    /// The part starts at a fraction of the scale and is as long as the
    /// extent that is given; the direction of the bar decides where the
    /// part stands.
    fn fill(
        &self,
        frame: &mut canvas::Frame,
        rect: Rectangle,
        start: f32,
        extent: f32,
        color: iced::Color,
    ) {
        if extent <= 0.0 {
            return;
        }

        match self.direction {
            BarDirection::Horizontal => frame.fill_rectangle(
                Point::new(rect.x + start * rect.width, rect.y),
                Size::new(extent * rect.width, rect.height),
                color,
            ),
            BarDirection::Vertical => frame.fill_rectangle(
                Point::new(
                    rect.x,
                    rect.y + rect.height - (start + extent) * rect.height,
                ),
                Size::new(rect.width, extent * rect.height),
                color,
            ),
        }
    }
}
