// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The curve the crossfader follows (MIXER-003).
//!
//! The curve is the shape of the blend between the two decks.  It is a
//! setting of the user: the name of the curve lives in the settings file,
//! and the studio hands the curve to the engine when the session starts
//! and whenever the user changes it.
//!
//! The names of the curves are the names of the settings file:
//! `constant_power`, `linear` and `scratch_cut`.  A settings file of an
//! older build does not mention the curve at all; the loader then uses the
//! constant-power curve, the curve the engine starts with.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The curve the crossfader follows (MIXER-003).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossfaderCurve {
    /// Equal power: the perceived volume of the blend stays constant.
    ///
    /// The two decks are faded with a cosine and a sine, so the energy of
    /// the blend does not sink in the middle of the travel.  This is the
    /// curve the engine starts with and the default of the settings.
    #[default]
    ConstantPower,

    /// Linear: the two decks are faded with the position of the
    /// crossfader itself.
    ///
    /// The level of every deck follows the position of the crossfader
    /// from the one to the zero.  The blend sounds quieter in the middle
    /// of the travel than the equal-power curve.
    Linear,

    /// Scratch cut: a steep cut in the outer region of the travel.
    ///
    /// A deck stays at its level until the outer region begins and is cut
    /// to silence there, so a scratch is clean and fast.  In the middle of
    /// the travel both decks keep their level.
    ScratchCut,
}

impl CrossfaderCurve {
    /// Every curve, in the order the interface offers them.
    pub const ALL: [CrossfaderCurve; 3] = [
        CrossfaderCurve::ConstantPower,
        CrossfaderCurve::Linear,
        CrossfaderCurve::ScratchCut,
    ];

    /// The name the settings file uses for this curve.
    pub fn as_str(self) -> &'static str {
        match self {
            CrossfaderCurve::ConstantPower => "constant_power",
            CrossfaderCurve::Linear => "linear",
            CrossfaderCurve::ScratchCut => "scratch_cut",
        }
    }

    /// The curve of a name of the settings file.
    ///
    /// A name that is not known gives `None`: the caller decides what to
    /// do with it, the curve is never guessed.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim() {
            "constant_power" => Some(CrossfaderCurve::ConstantPower),
            "linear" => Some(CrossfaderCurve::Linear),
            "scratch_cut" => Some(CrossfaderCurve::ScratchCut),
            _ => None,
        }
    }
}

impl fmt::Display for CrossfaderCurve {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
