// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! jog_bend_presets.rs — the ranges of the jog bend a DJ chooses from.
//!
//! The Settings panel offers three ranges of the jog bend, the same
//! three that a controller of the trade carries: a narrow bend for the
//! decks that have to stay close to the tempo of the track, the everyday
//! range and the wide bend for the scratch and the manual mix.
//!
//! The ranges are a choice of the interface, not a threshold of the
//! engine: the limits the engine accepts live in
//! `phairdj_core::config` and every range below lies inside them.  The
//! values of a range are written into the `[platter]` section of the
//! user settings file, so that the studio works with them after a
//! restart as well.
//!
//! The table of the ranges belongs to the configuration of the product;
//! it moves into `phairdj_core::config` together with the next wave of
//! the settings, so that the panel and the core share one source of
//! truth.

/// A range of the jog bend a DJ chooses in the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JogBendPreset {
    /// The narrow range: a quarter of the speed around the normal speed.
    Narrow,
    /// The everyday range: half of the speed around the normal speed.
    Standard,
    /// The wide range: three quarters of the speed around the normal
    /// speed.
    Wide,
}

impl JogBendPreset {
    /// The ranges in the order of the chips of the panel.
    pub const fn all() -> [JogBendPreset; 3] {
        [
            JogBendPreset::Narrow,
            JogBendPreset::Standard,
            JogBendPreset::Wide,
        ]
    }

    /// The name of the range on the chip of the panel.
    pub fn label(self) -> &'static str {
        match self {
            JogBendPreset::Narrow => "±25 %",
            JogBendPreset::Standard => "±50 %",
            JogBendPreset::Wide => "±75 %",
        }
    }

    /// The slowest and the fastest speed of the range.
    ///
    /// The normal speed (1.0) always lies between the two limits, so
    /// that the bend can be pushed in both directions.
    pub fn bounds(self) -> (f32, f32) {
        match self {
            JogBendPreset::Narrow => (0.75, 1.25),
            JogBendPreset::Standard => (0.50, 1.50),
            JogBendPreset::Wide => (0.25, 1.75),
        }
    }

    /// True when the range of the user is the range of this preset.
    ///
    /// The comparison allows for the rounding of the file: a range that
    /// was written as 0.7500001 still belongs to the narrow range.
    pub fn matches(self, minimum: f32, maximum: f32) -> bool {
        let (low, high) = self.bounds();

        (minimum - low).abs() <= RANGE_EPSILON && (maximum - high).abs() <= RANGE_EPSILON
    }
}

/// The difference below which two limits are the same limit.
///
/// The value is a rounding of the file: a range that was written with
/// more digits still belongs to the preset it came from.
const RANGE_EPSILON: f32 = 1.0e-4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_presets_offer_three_ranges() {
        assert_eq!(JogBendPreset::all().len(), 3);
    }

    #[test]
    fn the_ranges_are_symmetric_around_the_normal_speed() {
        for preset in JogBendPreset::all() {
            let (minimum, maximum) = preset.bounds();

            assert!(minimum < 1.0, "{preset:?} cannot slow the deck down");
            assert!(maximum > 1.0, "{preset:?} cannot speed the deck up");
            assert!((1.0 - minimum - (maximum - 1.0)).abs() < 1e-6);
        }
    }

    #[test]
    fn the_wide_range_holds_the_narrow_one() {
        let (narrow_minimum, narrow_maximum) = JogBendPreset::Narrow.bounds();
        let (standard_minimum, standard_maximum) = JogBendPreset::Standard.bounds();
        let (wide_minimum, wide_maximum) = JogBendPreset::Wide.bounds();

        assert!(wide_minimum < standard_minimum);
        assert!(standard_minimum < narrow_minimum);
        assert!(wide_maximum > standard_maximum);
        assert!(standard_maximum > narrow_maximum);
    }

    #[test]
    fn a_range_is_recognised() {
        assert!(JogBendPreset::Narrow.matches(0.75, 1.25));
        assert!(JogBendPreset::Standard.matches(0.50, 1.50));
        assert!(JogBendPreset::Wide.matches(0.25, 1.75));

        // A range that was written with more digits still belongs to
        // the preset it came from.
        assert!(JogBendPreset::Wide.matches(0.2500001, 1.75));

        assert!(!JogBendPreset::Narrow.matches(0.50, 1.50));
        assert!(!JogBendPreset::Wide.matches(0.75, 1.25));
    }

    #[test]
    fn the_labels_name_the_share_of_the_speed() {
        assert_eq!(JogBendPreset::Narrow.label(), "±25 %");
        assert_eq!(JogBendPreset::Standard.label(), "±50 %");
        assert_eq!(JogBendPreset::Wide.label(), "±75 %");
    }
}
