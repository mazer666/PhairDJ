// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! macro_channels.rs — the curated channels a transition macro may drive.
//!
//! Requirements: PLUG-007 (curated tool set), MACRO-003 (beat-relative
//! anchoring), MACRO-008 (fidelity of the replay).
//!
//! This module is the single source of truth for the vocabulary of the
//! macros: the name of every channel, the control it drives, whether it
//! belongs to the mixer or to a deck, and the values it accepts.
//!
//! Three parts of the repository speak about these channels:
//!
//!   * the studio (`apps/desktop/src/dj/macro_controls.rs`) records and
//!     replays them,
//!   * the bridge of the agents
//!     (`platform/phairdj-plugins/src/mcp/`) refuses a step that names a
//!     channel outside the curated set,
//!   * the schema of the tool `create_macro` lists them for the agent.
//!
//! All three read the definitions from here, so that they cannot disagree
//! about a name or about a range.
//!
//! The set is closed on purpose.  A macro that drives a control the studio
//! does not know would sit in the store and do nothing when it is replayed
//! — a promise the application cannot keep.
//!
//! The ranges mirror the defaults of the native engine
//! (`engines/phairdj-audio/native/src/engine_defaults.hpp`): the studio
//! clamps every value into them, and the bridge refuses a value outside
//! them, so a macro an agent writes can always be replayed.

// ---------------------------------------------------------------------------
// The shape of the studio
// ---------------------------------------------------------------------------

/// The number of decks the studio has.
///
/// The decks are named by their place in the studio: 0 = deck A,
/// 1 = deck B.
pub const DECKS: u32 = 2;

/// The number of bands of the equaliser of a deck.
pub const EQ_BANDS: u32 = 3;

/// The place of the low band of the equaliser of a deck.
pub const EQ_BAND_LOW: u32 = 0;

/// The place of the middle band of the equaliser of a deck.
pub const EQ_BAND_MID: u32 = 1;

/// The place of the high band of the equaliser of a deck.
pub const EQ_BAND_HIGH: u32 = 2;

/// The name of the channel of the crossfader of the mixer.
///
/// The crossfader belongs to the mixer and drives both decks at once.
pub const CROSSFADER: &str = "crossfader";

// ---------------------------------------------------------------------------
// The ranges of the controls
//
// The values are the ones the engine accepts; the studio clamps every
// value into them before it reaches the engine.
// ---------------------------------------------------------------------------

/// The smallest value of the channel fader of a deck.
pub const FADER_MIN: f32 = 0.0;

/// The largest value of the channel fader of a deck.
pub const FADER_MAX: f32 = 1.0;

/// The smallest value of the crossfader of the mixer.
pub const CROSSFADER_MIN: f32 = 0.0;

/// The largest value of the crossfader of the mixer.
pub const CROSSFADER_MAX: f32 = 1.0;

/// The smallest value of the channel trim of a deck (about −12 dB).
pub const TRIM_MIN: f32 = 0.25;

/// The largest value of the channel trim of a deck (about +6 dB).
pub const TRIM_MAX: f32 = 2.0;

/// The channel trim a deck starts with: 1.0 is 0 dB.
pub const TRIM_DEFAULT: f32 = 1.0;

/// The smallest value of the sweep of the filter of a deck.
///
/// The sweep is bipolar: negative values sweep the low-pass down, positive
/// values sweep the high-pass up, zero bypasses the filter.
pub const FILTER_SWEEP_MIN: f32 = -1.0;

/// The largest value of the sweep of the filter of a deck.
pub const FILTER_SWEEP_MAX: f32 = 1.0;

/// The smallest resonance (Q) the engine accepts.
pub const FILTER_RESONANCE_MIN: f32 = 0.5;

/// The largest resonance (Q) the engine accepts.
pub const FILTER_RESONANCE_MAX: f32 = 10.0;

/// The resonance a deck starts with: the Butterworth value `1 / √2`.
///
/// The filter rings not at all at that value, so it is the neutral one.
pub const FILTER_RESONANCE_DEFAULT: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The smallest gain of a band of the equaliser of a deck.
pub const EQ_GAIN_MIN: f32 = 0.0;

/// The largest gain of a band of the equaliser of a deck (about +10 dB).
pub const EQ_GAIN_MAX: f32 = 2.0;

/// The smallest value of the wet mix of an effect of a deck.
///
/// Every effect of the rack of a deck shares the range: the wet mix is
/// the share of the effect that is added to the dry signal.
pub const FX_WET_MIN: f32 = 0.0;

/// The largest value of the wet mix of an effect of a deck.
pub const FX_WET_MAX: f32 = 1.0;

// ---------------------------------------------------------------------------
// The scope of a channel
// ---------------------------------------------------------------------------

/// Where a channel lives.
///
/// A mixer-scoped channel drives the whole mixer at once; a deck-scoped
/// channel drives one deck only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroChannelScope {
    /// The control belongs to the mixer.
    Mixer,
    /// The control belongs to one deck.
    Deck {
        /// The place of the deck in the studio: 0 = deck A, 1 = deck B.
        deck: u32,
    },
}

// ---------------------------------------------------------------------------
// The range of a channel
// ---------------------------------------------------------------------------

/// The values a channel accepts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacroChannelRange {
    /// The smallest value the channel accepts.
    pub min: f32,
    /// The largest value the channel accepts.
    pub max: f32,
}

impl MacroChannelRange {
    /// Build a range.
    pub const fn new(min: f32, max: f32) -> Self {
        Self { min, max }
    }

    /// Whether the value lies inside the range.
    ///
    /// The comparison happens in double precision, because the arguments
    /// of the bridge of the agents carry their values as `f64`.
    pub fn contains(&self, value: f64) -> bool {
        value >= self.min as f64 && value <= self.max as f64
    }

    /// The value inside the range.
    ///
    /// A value that is not a number has no place in the range and falls
    /// back to the smallest value of it.
    pub fn clamp(&self, value: f32) -> f32 {
        if value.is_nan() {
            return self.min;
        }

        value.clamp(self.min, self.max)
    }
}

// ---------------------------------------------------------------------------
// The controls
// ---------------------------------------------------------------------------

/// The control a channel drives.
///
/// The enum is the machine-readable form of the vocabulary: the studio
/// reads the name of an event of a macro and turns it into a control, and
/// the bridge turns a control back into a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroControl {
    /// The crossfader of the mixer.
    Crossfader,
    /// The channel fader of a deck.
    Fader {
        /// The place of the deck in the studio.
        deck: u32,
    },
    /// The channel trim of a deck.
    Trim {
        /// The place of the deck in the studio.
        deck: u32,
    },
    /// The sweep of the filter of a deck.
    Filter {
        /// The place of the deck in the studio.
        deck: u32,
    },
    /// The resonance (Q) of the filter of a deck.
    FilterResonance {
        /// The place of the deck in the studio.
        deck: u32,
    },
    /// A band of the equaliser of a deck.
    EqBand {
        /// The place of the deck in the studio.
        deck: u32,
        /// The band of the equaliser: 0 = low, 1 = mid, 2 = high.
        band: u32,
    },
    /// The wet mix of the echo of a deck.
    EchoWet {
        /// The place of the deck in the studio.
        deck: u32,
    },
    /// The wet mix of the flanger of a deck.
    FxFlangerWet {
        /// The place of the deck in the studio.
        deck: u32,
    },
    /// The wet mix of the phaser of a deck.
    FxPhaserWet {
        /// The place of the deck in the studio.
        deck: u32,
    },
}

impl MacroControl {
    /// The name of the channel of the control.
    pub fn name(&self) -> String {
        match self {
            Self::Crossfader => CROSSFADER.to_string(),
            Self::Fader { deck } => format!("deck.{deck}.fader"),
            Self::Trim { deck } => format!("deck.{deck}.trim"),
            Self::Filter { deck } => format!("deck.{deck}.filter"),
            Self::FilterResonance { deck } => format!("deck.{deck}.filter_resonance"),
            Self::EqBand { deck, band } => format!("deck.{deck}.eq.{}", band_name(*band)),
            Self::EchoWet { deck } => format!("deck.{deck}.fx.echo.wet"),
            Self::FxFlangerWet { deck } => format!("deck.{deck}.fx.flanger.wet"),
            Self::FxPhaserWet { deck } => format!("deck.{deck}.fx.phaser.wet"),
        }
    }

    /// Where the control of the channel lives.
    pub fn scope(&self) -> MacroChannelScope {
        match self {
            Self::Crossfader => MacroChannelScope::Mixer,
            Self::Fader { deck }
            | Self::Trim { deck }
            | Self::Filter { deck }
            | Self::FilterResonance { deck }
            | Self::EqBand { deck, .. }
            | Self::EchoWet { deck }
            | Self::FxFlangerWet { deck }
            | Self::FxPhaserWet { deck } => MacroChannelScope::Deck { deck: *deck },
        }
    }

    /// The values the control accepts.
    pub fn range(&self) -> MacroChannelRange {
        match self {
            Self::Crossfader => MacroChannelRange::new(CROSSFADER_MIN, CROSSFADER_MAX),
            Self::Fader { .. } => MacroChannelRange::new(FADER_MIN, FADER_MAX),
            Self::Trim { .. } => MacroChannelRange::new(TRIM_MIN, TRIM_MAX),
            Self::Filter { .. } => MacroChannelRange::new(FILTER_SWEEP_MIN, FILTER_SWEEP_MAX),
            Self::FilterResonance { .. } => {
                MacroChannelRange::new(FILTER_RESONANCE_MIN, FILTER_RESONANCE_MAX)
            }
            Self::EqBand { .. } => MacroChannelRange::new(EQ_GAIN_MIN, EQ_GAIN_MAX),
            Self::EchoWet { .. } => MacroChannelRange::new(FX_WET_MIN, FX_WET_MAX),
            Self::FxFlangerWet { .. } => MacroChannelRange::new(FX_WET_MIN, FX_WET_MAX),
            Self::FxPhaserWet { .. } => MacroChannelRange::new(FX_WET_MIN, FX_WET_MAX),
        }
    }

    /// The control a channel name drives.
    ///
    /// The name has to be one of the curated set: a name that names a deck
    /// the studio does not have, or a band the equaliser does not have, is
    /// not a control of the studio and is refused.
    pub fn parse(name: &str) -> Option<Self> {
        if name == CROSSFADER {
            return Some(Self::Crossfader);
        }

        let rest = name.strip_prefix("deck.")?;
        let (deck, control) = rest.split_once('.')?;
        let deck: u32 = deck.parse().ok()?;
        if deck >= DECKS {
            return None;
        }

        match control {
            "fader" => Some(Self::Fader { deck }),
            "trim" => Some(Self::Trim { deck }),
            "filter" => Some(Self::Filter { deck }),
            "filter_resonance" => Some(Self::FilterResonance { deck }),
            "fx.echo.wet" => Some(Self::EchoWet { deck }),
            "fx.flanger.wet" => Some(Self::FxFlangerWet { deck }),
            "fx.phaser.wet" => Some(Self::FxPhaserWet { deck }),
            "eq.low" => Some(Self::EqBand {
                deck,
                band: EQ_BAND_LOW,
            }),
            "eq.mid" => Some(Self::EqBand {
                deck,
                band: EQ_BAND_MID,
            }),
            "eq.high" => Some(Self::EqBand {
                deck,
                band: EQ_BAND_HIGH,
            }),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// The channels
// ---------------------------------------------------------------------------

/// A channel a macro may drive.
#[derive(Debug, Clone, PartialEq)]
pub struct MacroChannel {
    /// The name of the channel, as it is written in the store of the macros.
    pub name: String,
    /// The control the channel drives.
    pub control: MacroControl,
    /// Where the channel lives.
    pub scope: MacroChannelScope,
    /// The values the channel accepts.
    pub range: MacroChannelRange,
}

// ---------------------------------------------------------------------------
// The curated set
// ---------------------------------------------------------------------------

/// Every channel a macro may drive.
///
/// The list is the contract of the tool `create_macro`: the schema of the
/// tool carries the same names, so an agent never has to guess one.
pub fn channels() -> &'static [MacroChannel] {
    use std::sync::OnceLock;

    static CHANNELS: OnceLock<Vec<MacroChannel>> = OnceLock::new();

    CHANNELS.get_or_init(build_channels).as_slice()
}

/// The names of every channel a macro may drive.
pub fn names() -> Vec<String> {
    channels()
        .iter()
        .map(|channel| channel.name.clone())
        .collect()
}

/// The channel a name drives.
///
/// The name has to be one of the curated set.
pub fn find(name: &str) -> Option<&'static MacroChannel> {
    channels().iter().find(|channel| channel.name == name)
}

/// True when the name is one of the curated channels.
pub fn is_curated(name: &str) -> bool {
    find(name).is_some()
}

/// The values a channel accepts.
///
/// A name outside the curated set has no range.
pub fn range_of(name: &str) -> Option<MacroChannelRange> {
    find(name).map(|channel| channel.range)
}

/// Where a channel lives.
///
/// A name outside the curated set has no scope.
pub fn scope_of(name: &str) -> Option<MacroChannelScope> {
    find(name).map(|channel| channel.scope)
}

/// Whether a channel accepts the value.
///
/// A name outside the curated set accepts nothing.
pub fn accepts(name: &str, value: f64) -> bool {
    range_of(name).is_some_and(|range| range.contains(value))
}

/// The control a channel name drives.
///
/// A name outside the curated set drives nothing.
pub fn parse_control(name: &str) -> Option<MacroControl> {
    MacroControl::parse(name)
}

/// The ranges of the channels, as a sentence for the schema of a tool.
///
/// The sentence is built from the table of the curated set, so it cannot
/// drift away from the ranges the bridge enforces.  The decks are written
/// as `N`, because the range of a channel does not depend on the deck.
pub fn value_ranges_description() -> String {
    let mut groups: Vec<(MacroChannelRange, Vec<String>)> = Vec::new();

    for channel in channels() {
        let template = template_of(&channel.name);
        match groups.iter_mut().find(|(range, _)| *range == channel.range) {
            Some((_, templates)) => templates.push(template),
            None => groups.push((channel.range, vec![template])),
        }
    }

    groups
        .iter()
        .map(|(range, templates)| {
            format!(
                "{} … {} for {}",
                format_number(range.min),
                format_number(range.max),
                templates.join(", ")
            )
        })
        .collect::<Vec<String>>()
        .join("; ")
}

/// The name of a channel with the place of the deck written as `N`.
fn template_of(name: &str) -> String {
    match name.strip_prefix("deck.") {
        Some(rest) => match rest.split_once('.') {
            Some((deck, control)) if deck.parse::<u32>().is_ok() => {
                format!("deck.N.{control}")
            }
            _ => name.to_string(),
        },
        None => name.to_string(),
    }
}

/// A number as it is written in a sentence.
fn format_number(value: f32) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

// ---------------------------------------------------------------------------
// The names of the channels
// ---------------------------------------------------------------------------

/// The name of the channel of the channel fader of a deck.
pub fn fader(deck: u32) -> String {
    MacroControl::Fader { deck }.name()
}

/// The name of the channel of the channel trim of a deck.
///
/// The trim is the gain in front of the fader; a macro that moves the trim
/// moves the level of the whole channel.
pub fn trim(deck: u32) -> String {
    MacroControl::Trim { deck }.name()
}

/// The name of the channel of the filter of a deck.
pub fn filter(deck: u32) -> String {
    MacroControl::Filter { deck }.name()
}

/// The name of the channel of the resonance of the filter of a deck.
pub fn filter_resonance(deck: u32) -> String {
    MacroControl::FilterResonance { deck }.name()
}

/// The name of the channel of a band of the equaliser of a deck.
///
/// The band is 0 = low, 1 = mid, 2 = high.
pub fn eq_band(deck: u32, band: u32) -> String {
    MacroControl::EqBand { deck, band }.name()
}

/// The name of the channel of the wet mix of the echo of a deck.
///
/// The echo is one of the two effects of the rack of a deck; the wet mix is
/// the share of the effect that is heard.  The name is the one the built-in
/// transition *Echo Out* uses, so that a macro an agent writes drives the
/// same control as the transition of the studio (MACRO-005, MACRO-008).
pub fn echo_wet(deck: u32) -> String {
    MacroControl::EchoWet { deck }.name()
}

/// The name of the channel of the wet mix of the flanger of a deck.
///
/// The flanger is one of the four effects of the rack of a deck; the wet
/// mix is the share of the effect that is heard.
pub fn flanger_wet(deck: u32) -> String {
    MacroControl::FxFlangerWet { deck }.name()
}

/// The name of the channel of the wet mix of the phaser of a deck.
///
/// The phaser is one of the four effects of the rack of a deck; the wet
/// mix is the share of the effect that is heard.
pub fn phaser_wet(deck: u32) -> String {
    MacroControl::FxPhaserWet { deck }.name()
}

/// The name of the channel of the low band of the equaliser of a deck.
///
/// The low band is the one the built-in transition *EQ Bass Swap* trades
/// between the decks; the name is the one of the curated set, so that a
/// transition and a macro an agent writes drive the same control
/// (MACRO-005, MACRO-008).
pub fn eq_low(deck: u32) -> String {
    eq_band(deck, EQ_BAND_LOW)
}

/// The name of a band of the equaliser.
fn band_name(band: u32) -> &'static str {
    match band {
        EQ_BAND_LOW => "low",
        EQ_BAND_MID => "mid",
        _ => "high",
    }
}

/// The table of the curated channels.
fn build_channels() -> Vec<MacroChannel> {
    let mut channels = vec![channel(MacroControl::Crossfader)];

    for deck in 0..DECKS {
        channels.push(channel(MacroControl::Fader { deck }));
        channels.push(channel(MacroControl::Trim { deck }));
        channels.push(channel(MacroControl::Filter { deck }));
        channels.push(channel(MacroControl::FilterResonance { deck }));
        channels.push(channel(MacroControl::EchoWet { deck }));
        channels.push(channel(MacroControl::FxFlangerWet { deck }));
        channels.push(channel(MacroControl::FxPhaserWet { deck }));
        for band in 0..EQ_BANDS {
            channels.push(channel(MacroControl::EqBand { deck, band }));
        }
    }

    channels
}

/// The descriptor of a control.
fn channel(control: MacroControl) -> MacroChannel {
    MacroChannel {
        name: control.name(),
        scope: control.scope(),
        range: control.range(),
        control,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
#[path = "macro_channels_tests.rs"]
mod tests;
