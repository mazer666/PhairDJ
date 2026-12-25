// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/fx.rs — the effects of a deck: the echo, the reverb, the flanger
//! and the phaser.
//!
//! Every deck carries four effects behind its equaliser: a stereo echo,
//! a stereo reverb, a stereo flanger and a stereo phaser.  The echo can
//! be locked to the beat of the track: its delay is then a quarter, a
//! half, a dotted quarter or a whole beat of the effective tempo of the
//! deck — the tempo of the track multiplied by the speed it is played
//! at.
//!
//! The lock holds itself.  When the tempo of the deck changes, the delay
//! of the echo is computed again and sent to the engine, so the echo
//! stays in time with the track without the DJ touching it.
//!
//! The wet mix of an effect is the share of the effect that is added to
//! the dry signal: a wet mix of zero leaves the deck dry.

use phairdj_core::macro_channels;

use super::*;

// ---------------------------------------------------------------------------
// The beat divisions of the echo
// ---------------------------------------------------------------------------

/// The beat division the echo of a deck is locked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EchoDivision {
    /// A quarter of a beat.
    Quarter,
    /// A half of a beat.
    Half,
    /// A dotted quarter of a beat.
    DottedQuarter,
    /// A whole beat.
    OneBeat,
}

impl EchoDivision {
    /// The length of the division in beats.
    pub fn beats(self) -> f32 {
        match self {
            EchoDivision::Quarter => 0.25,
            EchoDivision::Half => 0.5,
            EchoDivision::DottedQuarter => 0.75,
            EchoDivision::OneBeat => 1.0,
        }
    }

    /// The label of the division on the button of the interface.
    pub fn label(self) -> &'static str {
        match self {
            EchoDivision::Quarter => "1/4",
            EchoDivision::Half => "1/2",
            EchoDivision::DottedQuarter => "3/4",
            EchoDivision::OneBeat => "1B",
        }
    }
}

/// The divisions of the echo, in the order of the buttons of the interface.
pub const ECHO_DIVISIONS: [EchoDivision; 4] = [
    EchoDivision::Quarter,
    EchoDivision::Half,
    EchoDivision::DottedQuarter,
    EchoDivision::OneBeat,
];

// ---------------------------------------------------------------------------
// The slots of the rack
// ---------------------------------------------------------------------------

/// The effect of the rack whose controls the interface shows.
///
/// The rack of a deck carries four effects: the echo, the reverb, the
/// flanger and the phaser.  The slot says which of them the DJ works
/// with; the other effects keep their settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxSlot {
    /// The stereo echo, locked to a beat of the track.
    Echo,
    /// The stereo reverb.
    Reverb,
    /// The stereo flanger, modulated by a low frequency oscillator.
    Flanger,
    /// The stereo phaser, modulated by a low frequency oscillator.
    Phaser,
}

impl FxSlot {
    /// The label of the slot on the pill of the interface.
    pub fn label(self) -> &'static str {
        match self {
            FxSlot::Echo => "ECHO",
            FxSlot::Reverb => "REV",
            FxSlot::Flanger => "FLG",
            FxSlot::Phaser => "PHS",
        }
    }

    /// The slots of the rack, in the order of the pills of the interface.
    pub const fn all() -> [FxSlot; 4] {
        [
            FxSlot::Echo,
            FxSlot::Reverb,
            FxSlot::Flanger,
            FxSlot::Phaser,
        ]
    }

    /// The slot that follows this one.
    ///
    /// The rack cycles through its four effects: the echo, the reverb,
    /// the flanger and the phaser; after the phaser the echo follows
    /// again.  The button that cycles through the slots is the way a DJ
    /// reaches the values of an effect that is not in front.
    pub fn next(self) -> FxSlot {
        match self {
            FxSlot::Echo => FxSlot::Reverb,
            FxSlot::Reverb => FxSlot::Flanger,
            FxSlot::Flanger => FxSlot::Phaser,
            FxSlot::Phaser => FxSlot::Echo,
        }
    }
}

// ---------------------------------------------------------------------------
// The limits of the effects
// ---------------------------------------------------------------------------

/// The lowest delay time of the echo, in milliseconds.
///
/// The value mirrors the limit of the engine.  The engine clamps every
/// value that leaves the range; the interface does the same, so that
/// both agree on what is playing.
pub const ECHO_DELAY_MIN_MS: f32 = 20.0;

/// The highest delay time of the echo, in milliseconds.
pub const ECHO_DELAY_MAX_MS: f32 = 1500.0;

/// The delay of the echo when the tempo of the deck is unknown.
///
/// Without a tempo there is no beat to lock to, so the echo falls back
/// to a fixed length instead of going silent.
pub const ECHO_FALLBACK_DELAY_MS: f32 = 375.0;

/// The highest feedback of the echo.
pub const ECHO_FEEDBACK_MAX: f32 = 0.9;

/// The highest decay of the reverb.
pub const REVERB_DECAY_MAX: f32 = 0.95;

/// The feedback the echo starts with.
pub const DEFAULT_ECHO_FEEDBACK: f32 = 0.35;

/// The decay the reverb starts with.
pub const DEFAULT_REVERB_DECAY: f32 = 0.6;

// ---------------------------------------------------------------------------
// The delay of the echo
// ---------------------------------------------------------------------------

/// The delay of the echo for a beat division.
///
/// The delay is the length of the division in the effective tempo of the
/// deck: the tempo of the track multiplied by the speed it is played
/// at.  A deck without a known tempo uses the fallback delay, so the
/// echo always has a length.
pub fn delay_ms_for_division(bpm: f32, tempo_ratio: f32, division: EchoDivision) -> f32 {
    let effective_bpm = bpm * tempo_ratio;

    if !effective_bpm.is_finite() || effective_bpm <= 0.0 {
        return ECHO_FALLBACK_DELAY_MS;
    }

    let beat_ms = 60_000.0 / effective_bpm;
    let delay_ms = beat_ms * division.beats();

    if !delay_ms.is_finite() {
        return ECHO_FALLBACK_DELAY_MS;
    }

    delay_ms.clamp(ECHO_DELAY_MIN_MS, ECHO_DELAY_MAX_MS)
}

// ---------------------------------------------------------------------------
// The handlers
// ---------------------------------------------------------------------------

impl DjState {
    /// Set the wet mix of the echo of a deck.
    pub(super) fn set_fx_echo_wet(&mut self, deck: u32, value: f32) {
        let value = value.clamp(macro_channels::FX_WET_MIN, macro_channels::FX_WET_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.echo_wet = value;
        }

        self.apply_fx_echo(deck);

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_channels::echo_wet(deck), value);
    }

    /// Set the feedback of the echo of a deck.
    pub(super) fn set_fx_echo_feedback(&mut self, deck: u32, value: f32) {
        let value = value.clamp(0.0, ECHO_FEEDBACK_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.echo_feedback = value;
        }

        self.apply_fx_echo(deck);
    }

    /// Lock the echo of a deck to a beat division.
    pub(super) fn set_fx_echo_division(&mut self, deck: u32, division: EchoDivision) {
        if let Some(slot) = self.deck_mut(deck) {
            slot.echo_division = division;
        }

        self.apply_fx_echo(deck);
    }

    /// Set the wet mix of the reverb of a deck.
    pub(super) fn set_fx_reverb_wet(&mut self, deck: u32, value: f32) {
        let value = value.clamp(macro_channels::FX_WET_MIN, macro_channels::FX_WET_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.reverb_wet = value;
        }

        self.apply_fx_reverb(deck);
    }

    /// Set the decay of the reverb of a deck.
    pub(super) fn set_fx_reverb_decay(&mut self, deck: u32, value: f32) {
        let value = value.clamp(0.0, REVERB_DECAY_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.reverb_decay = value;
        }

        self.apply_fx_reverb(deck);
    }

    /// Show another effect of the rack of a deck.
    ///
    /// The switch changes nothing in the sound: it only says which
    /// effect the controls of the rack belong to.
    pub(super) fn select_fx_slot(&mut self, deck: u32, slot: FxSlot) {
        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.selected_fx_slot = slot;
        }
    }

    /// Set the wet/dry mix of the effect rack of a deck.
    ///
    /// The mix scales the wet share of every effect of the rack: at
    /// zero the deck is dry, at one the effects are as wet as their own
    /// wet mix says.  The wet mixes of the effects stay as they are, so
    /// the DJ gets the same sound back when the mix is opened again.
    pub(super) fn set_fx_mix(&mut self, deck: u32, value: f32) {
        let value = value.clamp(0.0, 1.0);

        if let Some(slot) = self.deck_mut(deck) {
            slot.fx_mix = value;
        }

        self.apply_fx_echo(deck);
        self.apply_fx_reverb(deck);
        self.apply_fx_flanger(deck);
        self.apply_fx_phaser(deck);
    }

    /// Switch the effect panel of a deck on or off.
    ///
    /// The panel is a view of the studio; opening it changes nothing
    /// in the sound.
    pub(super) fn toggle_fx_panel(&mut self, deck: u32) {
        if let Some(slot) = self.deck_mut(deck) {
            slot.fx_expanded = !slot.fx_expanded;
        }
    }

    /// Clear the effects of a deck.
    ///
    /// Every wet mix goes back to zero, so the deck is dry again.  The
    /// feedback, the decay, the division and the modulation stay as they
    /// are: the DJ gets the same sound back when the effect is switched
    /// on again.
    pub(super) fn clear_fx(&mut self, deck: u32) {
        if let Some(engine) = self.engine.clone() {
            match engine.clear_fx(deck) {
                Ok(()) => self.dispatched.push(EngineCommand::ClearFx { deck }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.echo_wet = 0.0;
            slot.reverb_wet = 0.0;
            slot.flanger_wet = 0.0;
            slot.phaser_wet = 0.0;
        }
    }

    /// Send the echo of a deck to the engine.
    ///
    /// The delay is computed from the tempo of the deck, so the echo is
    /// in time with the track.
    fn apply_fx_echo(&mut self, deck: u32) {
        let (wet, feedback) = match self.deck_at(deck as usize) {
            Some(slot) => (slot.fx_wet(slot.echo_wet), slot.echo_feedback),
            None => return,
        };

        let Some(delay_ms) = self.echo_delay_ms(deck) else {
            return;
        };

        self.dispatch_fx_echo(deck, wet, feedback, delay_ms);
    }

    /// Send the echo of a deck to the engine.
    fn dispatch_fx_echo(&mut self, deck: u32, wet: f32, feedback: f32, delay_ms: f32) {
        if let Some(engine) = self.engine.clone() {
            match engine.set_fx_echo(deck, wet, feedback, delay_ms) {
                Ok(()) => self.dispatched.push(EngineCommand::SetFxEcho {
                    deck,
                    wet,
                    feedback,
                    delay_ms,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                }
            }
        }
    }

    /// Send the reverb of a deck to the engine.
    fn apply_fx_reverb(&mut self, deck: u32) {
        let (wet, decay) = match self.deck_at(deck as usize) {
            Some(slot) => (slot.fx_wet(slot.reverb_wet), slot.reverb_decay),
            None => return,
        };

        if let Some(engine) = self.engine.clone() {
            match engine.set_fx_reverb(deck, wet, decay) {
                Ok(()) => self
                    .dispatched
                    .push(EngineCommand::SetFxReverb { deck, wet, decay }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                }
            }
        }
    }

    /// Synchronise the delay of the echo with the tempo of a deck.
    ///
    /// The delay of the echo follows the tempo: a deck whose tempo
    /// changes gets a new delay, so the echo stays in time with the
    /// track.  The delay of the deck is kept up to date in every case;
    /// only an audible echo is sent to the engine.
    pub(super) fn resync_echo_delay(&mut self, deck: u32) {
        let Some(delay_ms) = self.echo_delay_ms(deck) else {
            return;
        };

        let (wet, feedback) = match self.deck_at(deck as usize) {
            Some(slot) => (slot.fx_wet(slot.echo_wet), slot.echo_feedback),
            None => return,
        };

        if wet <= 0.0 {
            return;
        }

        self.dispatch_fx_echo(deck, wet, feedback, delay_ms);
    }

    /// The delay of the echo of a deck, in milliseconds.
    ///
    /// The delay is computed from the tempo of the deck and from the
    /// beat division of the echo, and it is kept on the deck: the
    /// interface shows the delay the engine plays with.
    fn echo_delay_ms(&mut self, deck: u32) -> Option<f32> {
        let (bpm, tempo_ratio, division) = {
            let slot = self.deck_at(deck as usize)?;
            (slot.bpm, slot.tempo_ratio, slot.echo_division)
        };

        let delay_ms = delay_ms_for_division(bpm, tempo_ratio, division);

        if let Some(slot) = self.deck_mut(deck) {
            slot.echo_delay_ms = delay_ms;
        }

        Some(delay_ms)
    }
}
