// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/crossfader.rs — the curve the crossfader follows (MIXER-003).
//!
//! The curve is the shape of the blend between the two decks.  The engine
//! knows three curves: the equal-power curve, the linear blend and the
//! scratch cut.  The studio carries the curve of the session, hands it to
//! the engine when the session starts and sends it again whenever the
//! audio streams are opened anew — a new engine knows nothing about the
//! session of the user.
//!
//! The curve belongs to the settings of the user: it is read from
//! `settings.toml` at the start of the application and written back when
//! the user chooses another one.

use phairdj_audio::CrossfaderCurve;
use phairdj_core::config::CrossfaderCurve as ConfigCurve;

use super::*;

/// The name the interface shows for a curve.
///
/// The names are short, because the pills of the mixer have room for
/// three letters.
pub fn curve_label(curve: CrossfaderCurve) -> &'static str {
    match curve {
        CrossfaderCurve::ConstantPower => "POWER",
        CrossfaderCurve::Linear => "LINEAR",
        CrossfaderCurve::ScratchCut => "CUT",
    }
}

/// The name the settings panel shows for a curve.
///
/// The settings panel has room for the whole name, so the curve is named
/// the way the documentation names it.
pub fn curve_name(curve: ConfigCurve) -> &'static str {
    match curve {
        ConfigCurve::ConstantPower => "Constant power",
        ConfigCurve::Linear => "Linear",
        ConfigCurve::ScratchCut => "Scratch cut",
    }
}

/// The curve of the settings in the curve of the engine.
///
/// The two crates name the same three curves; the translation lives here,
/// so that the core stays free of the engine.
pub fn engine_curve(curve: ConfigCurve) -> CrossfaderCurve {
    match curve {
        ConfigCurve::ConstantPower => CrossfaderCurve::ConstantPower,
        ConfigCurve::Linear => CrossfaderCurve::Linear,
        ConfigCurve::ScratchCut => CrossfaderCurve::ScratchCut,
    }
}

/// The curve of the engine in the curve of the settings.
pub fn config_curve(curve: CrossfaderCurve) -> ConfigCurve {
    match curve {
        CrossfaderCurve::ConstantPower => ConfigCurve::ConstantPower,
        CrossfaderCurve::Linear => ConfigCurve::Linear,
        CrossfaderCurve::ScratchCut => ConfigCurve::ScratchCut,
    }
}

/// The curve that follows the given one in the cycle of the mixer.
///
/// The cycle is the equal-power curve, then the linear blend, then the
/// scratch cut, then the equal-power curve again.  A trigger of the MIDI
/// controller walks through the cycle, so that one button reaches every
/// curve of the mixer (MIXER-003, MIDI-007).
pub fn next_curve(curve: CrossfaderCurve) -> CrossfaderCurve {
    match curve {
        CrossfaderCurve::ConstantPower => CrossfaderCurve::Linear,
        CrossfaderCurve::Linear => CrossfaderCurve::ScratchCut,
        CrossfaderCurve::ScratchCut => CrossfaderCurve::ConstantPower,
    }
}

impl DjState {
    /// The curve the crossfader follows.
    ///
    /// The answer is the curve of the session, not the one of the engine:
    /// a studio without an engine still knows which curve the user chose.
    pub fn crossfader_curve(&self) -> CrossfaderCurve {
        self.mixer.crossfader_curve
    }

    /// Select the curve the crossfader follows.
    ///
    /// The engine ramps the change like every other continuous parameter,
    /// so switching the curve never clicks.  A studio without an engine
    /// keeps the curve in its state; the engine gets it as soon as it
    /// runs again.
    pub fn set_crossfader_curve(&mut self, curve: CrossfaderCurve) {
        if let Some(engine) = self.engine.clone() {
            match engine.set_crossfader_curve(curve) {
                Ok(()) => self.dispatched.push(EngineCommand::SetCrossfaderCurve {
                    curve: curve.code() as u8,
                }),
                Err(error) => self.errors.push(format!(
                    "The curve of the crossfader could not be changed ({error})."
                )),
            }
        }

        self.mixer.crossfader_curve = curve;
    }
}
