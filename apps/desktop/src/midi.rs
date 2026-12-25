// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi.rs — the MIDI hub of the desktop shell.
//!
//! The hub owns the MIDI side of the application:
//!
//!   * the worker thread that holds the session of the controller; the
//!     session belongs to the thread that opened it, because the
//!     operating system hands the connection out as a handle that must
//!     not travel between threads;
//!   * the commands the interface sends to that thread;
//!   * the bindings of the controller and the soft takeover that keeps a
//!     hardware fader from fighting with a software fader.
//!
//! The events of the controller travel over the subscription channel of
//! the window: the worker pushes them into the channel and the window
//! picks them up as a message.  A machine without a MIDI subsystem simply
//! has no device in its list; the rest of PhairDJ works as before.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::futures::channel::mpsc::UnboundedSender;
use phairdj_midi::{MidiDeviceInfo, MidiEvent, MidiParser, MidiSession};

use crate::dj::{DjMessage, DjState, FxParameter};

pub mod beat_roll;
pub mod binding;
pub mod control_map;
pub mod controls;
pub mod hub;
pub mod map;
pub mod profile;
pub mod takeover;
pub mod target;

pub use hub::MidiHub;

use controls::MidiTarget;

#[cfg(test)]
mod beat_roll_tests;
#[cfg(test)]
mod clone_deck_tests;
#[cfg(test)]
mod cue_split_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod fx_tests;
#[cfg(test)]
mod learn_targets_tests;
#[cfg(test)]
mod learn_tests;
#[cfg(test)]
mod platter_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod quantize_tests;
#[cfg(test)]
mod takeover_tests;
#[cfg(test)]
mod tests;

/// The interval the worker looks for the channel of the window.
///
/// The worker waits for its commands; the timeout lets it look at the
/// outbox from time to time, so that the events which arrived before the
/// window was ready are not lost.
const WORKER_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// A command of the MIDI hub.
#[derive(Debug, Clone)]
pub enum MidiCommand {
    /// Read the list of the connected devices again.
    Refresh,
    /// Open the session of a device.
    Connect(MidiDeviceInfo),
    /// Close the session of the device.
    Disconnect,
}

/// What the MIDI worker tells the window.
#[derive(Debug, Clone)]
pub enum MidiUpdate {
    /// The devices the system knows.
    Devices(Vec<MidiDeviceInfo>),
    /// The session of a device was opened.
    Connected(MidiDeviceInfo),
    /// The session was closed.
    Disconnected,
    /// A message of the controller.
    Event(MidiEvent),
    /// A packet of the controller could not be read.
    ParseError(String),
    /// The worker could not do what was asked.
    Failed(String),
}

// ---------------------------------------------------------------------------
// Outbox
// ---------------------------------------------------------------------------

/// The place where the MIDI events wait for the window.
///
/// The window may not be ready when the first event arrives; the events
/// wait here until the subscription channel is attached.
#[derive(Debug, Default)]
pub(crate) struct Outbox {
    /// The channel into the window, when it is attached.
    sender: Option<UnboundedSender<MidiUpdate>>,
    /// The events that arrived before the channel was attached.
    waiting: VecDeque<MidiUpdate>,
}

impl Outbox {
    /// Put an update into the channel, or wait for it.
    fn send(&mut self, update: MidiUpdate) {
        match self.sender.as_ref() {
            Some(sender) => {
                // A closed channel means that the window is gone.  The
                // update is dropped, like the ones after it.
                let _ = sender.unbounded_send(update);
            }
            None => self.waiting.push_back(update),
        }
    }

    /// Attach the channel of the window and hand over the waiting events.
    pub(crate) fn attach(&mut self, sender: UnboundedSender<MidiUpdate>) {
        self.sender = Some(sender);

        while let Some(update) = self.waiting.pop_front() {
            let closed = self
                .sender
                .as_ref()
                .map(|sender| sender.unbounded_send(update).is_err())
                .unwrap_or(false);

            if closed {
                break;
            }
        }
    }
}

/// Put an update into the outbox of the worker.
fn emit(outbox: &Arc<Mutex<Outbox>>, update: MidiUpdate) {
    // A poisoned lock holds the events of the controller; the lock is
    // taken again instead of panicking, so that a panic of another
    // thread does not take the MIDI subsystem down with it.
    let mut guard = outbox.lock().unwrap_or_else(|error| error.into_inner());
    guard.send(update);
}

// ---------------------------------------------------------------------------
// The worker
// ---------------------------------------------------------------------------

/// The thread that holds the session of the controller.
///
/// The session is opened here and stays here: dropping it closes the
/// port of the controller.
pub(crate) fn midi_worker(commands: Receiver<MidiCommand>, outbox: Arc<Mutex<Outbox>>) {
    let mut session: Option<MidiSession> = None;

    loop {
        match commands.recv_timeout(WORKER_POLL_INTERVAL) {
            Ok(command) => handle_command(command, &mut session, &outbox),
            // The worker waits for its next command; the session stays
            // open in the meantime.
            Err(RecvTimeoutError::Timeout) => {}
            // The window is gone: the worker ends with it.
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// Answer a command of the window.
fn handle_command(
    command: MidiCommand,
    session: &mut Option<MidiSession>,
    outbox: &Arc<Mutex<Outbox>>,
) {
    match command {
        MidiCommand::Refresh => match phairdj_midi::list_devices() {
            Ok(devices) => emit(outbox, MidiUpdate::Devices(devices)),
            Err(error) => emit(outbox, MidiUpdate::Failed(error.to_string())),
        },
        MidiCommand::Connect(device) => {
            // The old session is dropped first: its port is closed.
            *session = None;

            match open_session(&device, outbox) {
                Ok(opened) => {
                    *session = Some(opened);
                    emit(outbox, MidiUpdate::Connected(device));
                }
                Err(error) => emit(outbox, MidiUpdate::Failed(error.to_string())),
            }
        }
        MidiCommand::Disconnect => {
            *session = None;
            emit(outbox, MidiUpdate::Disconnected);
        }
    }
}

/// Open the session of a device.
///
/// The callback reads the packets of the controller and turns them into
/// events.  The parser belongs to the device: it is dropped with the
/// session.
fn open_session(
    device: &MidiDeviceInfo,
    outbox: &Arc<Mutex<Outbox>>,
) -> phairdj_core::Result<MidiSession> {
    let outbox = Arc::clone(outbox);
    let mut parser = MidiParser::new();

    MidiSession::open_device(device, move |_stamp, packet| match parser.parse(packet) {
        Ok(events) => {
            for event in events {
                emit(&outbox, MidiUpdate::Event(event));
            }
        }
        Err(error) => emit(&outbox, MidiUpdate::ParseError(error.to_string())),
    })
}

// ---------------------------------------------------------------------------
// The mapping to the studio
// ---------------------------------------------------------------------------

/// The message of the studio that a MIDI target drives.
///
/// The value of the message is the value of the software: the target
/// knows the range of the parameter it drives.
///
/// The studio is part of the signature because one target needs its
/// state: the cycle of the curve of the crossfader has to know which
/// curve the mixer follows at the moment (MIXER-003).
pub fn dj_message_for(studio: &DjState, target: &MidiTarget, value: f32) -> Option<DjMessage> {
    match target {
        MidiTarget::TogglePlay { deck } => Some(DjMessage::TogglePlay { deck: *deck as u32 }),
        MidiTarget::JumpToCue { deck } => Some(DjMessage::JumpToCue { deck: *deck as u32 }),
        MidiTarget::SyncDeck { deck } => Some(DjMessage::SyncDeck(*deck)),
        MidiTarget::Fader { deck } => Some(DjMessage::SetFader {
            deck: *deck as u32,
            value,
        }),
        MidiTarget::Trim { deck } => Some(DjMessage::SetTrim {
            deck: *deck as u32,
            value,
        }),
        MidiTarget::Eq { deck, band } => Some(DjMessage::SetEq {
            deck: *deck as u32,
            band: *band as u32,
            gain: value,
        }),
        MidiTarget::Filter { deck } => Some(DjMessage::SetFilter {
            deck: *deck as u32,
            value,
        }),
        MidiTarget::FilterResonance { deck } => Some(DjMessage::SetFilterResonance {
            deck: *deck as u32,
            resonance: value,
        }),
        MidiTarget::PflCue { deck } => Some(DjMessage::ToggleDeckCue(*deck)),
        MidiTarget::KeyLock { deck } => Some(DjMessage::ToggleKeyLock(*deck)),
        MidiTarget::HotCue { deck, slot } => Some(DjMessage::HotCuePad {
            deck: *deck as u32,
            slot: *slot as u32,
        }),
        MidiTarget::BeatJump { deck, beats } => Some(DjMessage::BeatJump {
            deck: *deck,
            beats: *beats,
        }),
        MidiTarget::LoopToggle4 { deck } => Some(DjMessage::SetLoopBeats {
            deck: *deck as u32,
            beats: controls::LOOP_TOGGLE_BEATS,
        }),
        MidiTarget::SlipToggle { deck } => Some(DjMessage::ToggleSlip { deck: *deck as u32 }),
        MidiTarget::QuantizeToggle { deck } => {
            Some(DjMessage::ToggleQuantize { deck: *deck as u32 })
        }
        // A beat-roll pad runs a loop of a fraction of a beat; a size
        // the studio does not know drives nothing.
        MidiTarget::BeatRoll {
            deck,
            quarter_beats,
        } => controls::beat_roll_beats(*quarter_beats).map(|beats| DjMessage::ToggleBeatRoll {
            deck: *deck as u32,
            beats,
        }),
        MidiTarget::FxMix { deck } => Some(DjMessage::SetFxMix {
            deck: *deck as u32,
            value,
        }),
        MidiTarget::FxFlangerWet { deck } => Some(DjMessage::SetFxParameter {
            deck: *deck as u32,
            parameter: FxParameter::FlangerWet,
            value,
        }),
        MidiTarget::FxPhaserWet { deck } => Some(DjMessage::SetFxParameter {
            deck: *deck as u32,
            parameter: FxParameter::PhaserWet,
            value,
        }),
        // The slot cycle walks through the four effects of the rack:
        // the echo, the reverb, the flanger and the phaser.
        MidiTarget::FxSlotCycle { deck } => Some(DjMessage::SelectFxSlot {
            deck: *deck as u32,
            slot: studio.deck(*deck as u32).selected_fx_slot.next(),
        }),
        MidiTarget::FxFlangerRate { deck } => Some(DjMessage::SetFxParameter {
            deck: *deck as u32,
            parameter: FxParameter::FlangerRate,
            value,
        }),
        MidiTarget::FxFlangerDepth { deck } => Some(DjMessage::SetFxParameter {
            deck: *deck as u32,
            parameter: FxParameter::FlangerDepth,
            value,
        }),
        MidiTarget::FxFlangerFeedback { deck } => Some(DjMessage::SetFxParameter {
            deck: *deck as u32,
            parameter: FxParameter::FlangerFeedback,
            value,
        }),
        MidiTarget::FxPhaserRate { deck } => Some(DjMessage::SetFxParameter {
            deck: *deck as u32,
            parameter: FxParameter::PhaserRate,
            value,
        }),
        MidiTarget::FxPhaserDepth { deck } => Some(DjMessage::SetFxParameter {
            deck: *deck as u32,
            parameter: FxParameter::PhaserDepth,
            value,
        }),
        MidiTarget::FxPhaserFeedback { deck } => Some(DjMessage::SetFxParameter {
            deck: *deck as u32,
            parameter: FxParameter::PhaserFeedback,
            value,
        }),
        // The feedback of the echo and the decay of the reverb have
        // their own messages: they are not parameters of the modulated
        // effects.
        MidiTarget::FxEchoFeedback { deck } => Some(DjMessage::SetFxEchoFeedback {
            deck: *deck as u32,
            value,
        }),
        MidiTarget::FxReverbDecay { deck } => Some(DjMessage::SetFxReverbDecay {
            deck: *deck as u32,
            value,
        }),
        MidiTarget::Crossfader => Some(DjMessage::SetCrossfader { value }),
        // The cycle walks through the curves of the mixer: the
        // equal-power curve, the linear blend, the scratch cut and back
        // to the equal-power curve.
        MidiTarget::CrossfaderCurveCycle => Some(DjMessage::SetCrossfaderCurve(
            crate::dj::next_curve(studio.crossfader_curve()),
        )),
        MidiTarget::MasterGain => Some(DjMessage::SetMasterGain { value }),
        MidiTarget::CueMix => Some(DjMessage::SetCueMix(value)),
        MidiTarget::CueGain => Some(DjMessage::SetCueGain(value)),
        // The split of the cue bus is a switch: the button of the
        // controller carries no value.
        MidiTarget::CueSplitToggle => Some(DjMessage::ToggleCueSplit),
        MidiTarget::SamplerPad { slot } => Some(DjMessage::TriggerSample { slot: *slot }),
        // The focus moves to the other deck: the button of the
        // controller does not carry a value.
        MidiTarget::FocusDeckToggle => Some(DjMessage::ToggleFocusedDeck),
        // The jog bend: the value is the position of the platter of the
        // controller, the studio maps it onto the range of the bend the
        // DJ chose in the settings.
        MidiTarget::JogBend { deck } => Some(DjMessage::SetJogBend {
            deck: *deck as u32,
            bend_ratio: studio.platter().jog_bend_from_normalized(value),
        }),
        // The vinyl brake: the button of the controller carries no
        // value, the length of the ramp is a setting of the product.
        MidiTarget::VinylBrake { deck } => Some(DjMessage::VinylBrake(*deck as u32)),
        // The instant double: the track of the deck is put onto the
        // other one.  The button of the controller carries no value.
        MidiTarget::CloneDeck { deck } => Some(DjMessage::CloneDeckToOther(*deck)),
        // The window actions change the window and not the studio:
        // the window answers them itself (see `app/midi.rs`).
        MidiTarget::QuickLibraryExpandToggle | MidiTarget::ShortcutsToggle => None,
    }
}

/// The controls whose takeover the studio has to arm after a change.
///
/// The software moved the parameter: the hardware has to reach the new
/// value of the software before it drives the parameter again.
pub fn takeover_targets_for(message: &DjMessage) -> Vec<MidiTarget> {
    match message {
        DjMessage::SetFader { deck, .. } => vec![MidiTarget::Fader {
            deck: *deck as usize,
        }],
        DjMessage::SetTrim { deck, .. } => vec![MidiTarget::Trim {
            deck: *deck as usize,
        }],
        DjMessage::ResetDeckTrim(deck) => vec![MidiTarget::Trim { deck: *deck }],
        DjMessage::SetEq { deck, band, .. } => vec![MidiTarget::Eq {
            deck: *deck as usize,
            band: *band as usize,
        }],
        DjMessage::SetFilter { deck, .. } => vec![MidiTarget::Filter {
            deck: *deck as usize,
        }],
        DjMessage::SetFilterResonance { deck, .. } => vec![MidiTarget::FilterResonance {
            deck: *deck as usize,
        }],
        DjMessage::SetFxMix { deck, .. } => vec![MidiTarget::FxMix {
            deck: *deck as usize,
        }],
        // Every value of the effect rack that a controller can move
        // needs a takeover: the hardware has to reach the value of the
        // software before it drives the parameter again.
        DjMessage::SetFxParameter {
            deck, parameter, ..
        } => match parameter {
            FxParameter::FlangerWet => vec![MidiTarget::FxFlangerWet {
                deck: *deck as usize,
            }],
            FxParameter::PhaserWet => vec![MidiTarget::FxPhaserWet {
                deck: *deck as usize,
            }],
            FxParameter::FlangerRate => vec![MidiTarget::FxFlangerRate {
                deck: *deck as usize,
            }],
            FxParameter::FlangerDepth => vec![MidiTarget::FxFlangerDepth {
                deck: *deck as usize,
            }],
            FxParameter::FlangerFeedback => vec![MidiTarget::FxFlangerFeedback {
                deck: *deck as usize,
            }],
            FxParameter::PhaserRate => vec![MidiTarget::FxPhaserRate {
                deck: *deck as usize,
            }],
            FxParameter::PhaserDepth => vec![MidiTarget::FxPhaserDepth {
                deck: *deck as usize,
            }],
            FxParameter::PhaserFeedback => vec![MidiTarget::FxPhaserFeedback {
                deck: *deck as usize,
            }],
        },
        DjMessage::SetFxEchoFeedback { deck, .. } => vec![MidiTarget::FxEchoFeedback {
            deck: *deck as usize,
        }],
        DjMessage::SetFxReverbDecay { deck, .. } => vec![MidiTarget::FxReverbDecay {
            deck: *deck as usize,
        }],
        DjMessage::SetCrossfader { .. } => vec![MidiTarget::Crossfader],
        // The software bent the deck by hand: the platter of the
        // controller has to reach the bend before it drives the deck
        // again, so that the two hands do not fight.
        DjMessage::SetJogBend { deck, .. } => vec![MidiTarget::JogBend {
            deck: *deck as usize,
        }],
        DjMessage::SetMasterGain { .. } => vec![MidiTarget::MasterGain],
        DjMessage::SetCueMix(_) => vec![MidiTarget::CueMix],
        DjMessage::SetCueGain(_) => vec![MidiTarget::CueGain],
        DjMessage::ResetFilter(deck) => vec![
            MidiTarget::Filter { deck: *deck },
            MidiTarget::FilterResonance { deck: *deck },
        ],
        DjMessage::ResetFilterResonance(deck) => {
            vec![MidiTarget::FilterResonance { deck: *deck }]
        }
        DjMessage::ResetDeckEq(deck) => (0..controls::EQ_BAND_COUNT)
            .map(|band| MidiTarget::Eq { deck: *deck, band })
            .collect(),
        DjMessage::ResetCrossfader => vec![MidiTarget::Crossfader],
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// The subscription
// ---------------------------------------------------------------------------

/// The subscription that brings the MIDI events into the window.
///
/// The channel of the events is built here, inside the stream: the
/// sender of the channel is handed to the window as a message, so that
/// the worker can push the events of the controller into it.
pub fn subscription() -> iced::Subscription<crate::app::Message> {
    iced::Subscription::run(event_stream)
}

/// The stream of the MIDI events.
fn event_stream() -> iced::futures::stream::BoxStream<'static, crate::app::Message> {
    use iced::futures::StreamExt;

    let (sender, receiver) = iced::futures::channel::mpsc::unbounded::<MidiUpdate>();
    let ready =
        iced::futures::stream::once(async move { crate::app::Message::MidiChannelReady(sender) });
    let events = receiver.map(crate::app::Message::MidiUpdate);

    iced::futures::stream::select(ready, events).boxed()
}
