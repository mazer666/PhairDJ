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
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use iced::futures::channel::mpsc::UnboundedSender;
use phairdj_midi::{MidiDeviceInfo, MidiEvent, MidiParser, MidiSession};

use crate::dj::DjMessage;

pub mod controls;

use controls::{MidiControlMap, MidiTarget, SoftTakeover, TAKEOVER_TOLERANCE};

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
struct Outbox {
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
    fn attach(&mut self, sender: UnboundedSender<MidiUpdate>) {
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
fn midi_worker(commands: Receiver<MidiCommand>, outbox: Arc<Mutex<Outbox>>) {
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
// The hub
// ---------------------------------------------------------------------------

/// The MIDI hub of the window.
///
/// The hub owns the worker thread, the list of the devices and the
/// bindings of the controller.  It never blocks: the commands go into a
/// channel and the events come back through the outbox.
#[derive(Debug)]
pub struct MidiHub {
    /// The commands of the worker.
    commands: Sender<MidiCommand>,
    /// The outbox the worker and the window share.
    outbox: Arc<Mutex<Outbox>>,
    /// The devices the system knows.
    devices: Vec<MidiDeviceInfo>,
    /// The device whose session is open.
    connected: Option<MidiDeviceInfo>,
    /// The last error of the MIDI subsystem.
    error: Option<String>,
    /// The bindings of the controller.
    control_map: MidiControlMap,
    /// The soft takeover of the continuous controls.
    takeover: SoftTakeover,
}

impl MidiHub {
    /// Build the hub and start the worker thread.
    ///
    /// A machine on which the worker cannot be started still gets a hub:
    /// the window runs, it simply has no controller.
    pub fn new() -> Self {
        let (commands, receiver) = mpsc::channel();
        let outbox = Arc::new(Mutex::new(Outbox::default()));
        let worker_outbox = Arc::clone(&outbox);

        if let Err(error) = thread::Builder::new()
            .name("phairdj-midi".to_string())
            .spawn(move || midi_worker(receiver, worker_outbox))
        {
            tracing::warn!("the MIDI worker could not be started: {}", error);
        }

        Self {
            commands,
            outbox,
            devices: Vec::new(),
            connected: None,
            error: None,
            control_map: MidiControlMap::shipped_defaults(),
            takeover: SoftTakeover::new(TAKEOVER_TOLERANCE),
        }
    }

    /// The devices the system knows.
    pub fn devices(&self) -> &[MidiDeviceInfo] {
        &self.devices
    }

    /// The device whose session is open.
    pub fn connected(&self) -> Option<&MidiDeviceInfo> {
        self.connected.as_ref()
    }

    /// The last error of the MIDI subsystem.
    pub fn last_error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The text the panels show about the MIDI subsystem.
    pub fn status_text(&self) -> String {
        match self.connected.as_ref() {
            Some(device) => format!("Connected to {}.", device.name),
            None => match self.error.as_ref() {
                Some(error) => format!("No device is connected. {error}"),
                None => "No device is connected.".to_string(),
            },
        }
    }

    /// Send a command to the worker.
    pub fn send(&mut self, command: MidiCommand) {
        if self.commands.send(command).is_err() {
            self.error = Some("The MIDI worker is not running any more.".to_string());
        }
    }

    /// Attach the subscription channel of the window.
    ///
    /// The events which arrived before the channel existed are handed
    /// over now.
    pub fn attach(&mut self, sender: UnboundedSender<MidiUpdate>) {
        let mut guard = self
            .outbox
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        guard.attach(sender);
    }

    /// The bindings of the controller.
    pub fn control_map(&self) -> &MidiControlMap {
        &self.control_map
    }

    /// The takeover of the continuous controls.
    pub fn takeover(&mut self) -> &mut SoftTakeover {
        &mut self.takeover
    }

    /// Arm the takeover of a control.
    ///
    /// The software moved the parameter: the hardware is ignored until
    /// it reaches the new value of the software.
    pub fn arm(&mut self, target: MidiTarget) {
        self.takeover.arm(target);
    }

    /// The bindings of the controller, one line each.
    pub fn bindings(&self) -> Vec<String> {
        self.control_map.bindings()
    }

    /// The devices the system knows.
    pub fn set_devices(&mut self, devices: Vec<MidiDeviceInfo>) {
        self.devices = devices;
    }

    /// The session of a device was opened.
    pub fn set_connected(&mut self, device: MidiDeviceInfo) {
        self.connected = Some(device);
        self.error = None;
    }

    /// The session was closed.
    pub fn set_disconnected(&mut self) {
        self.connected = None;
    }

    /// The MIDI subsystem reported an error.
    pub fn set_error(&mut self, message: String) {
        self.error = Some(message);
    }
}

// ---------------------------------------------------------------------------
// The mapping to the studio
// ---------------------------------------------------------------------------

/// The message of the studio that a MIDI target drives.
///
/// The value of the message is the value of the software: the target
/// knows the range of the parameter it drives.
pub fn dj_message_for(target: &MidiTarget, value: f32) -> Option<DjMessage> {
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
        MidiTarget::PflCue { deck } => Some(DjMessage::ToggleDeckCue(*deck)),
        MidiTarget::KeyLock { deck } => Some(DjMessage::ToggleKeyLock(*deck)),
        MidiTarget::Crossfader => Some(DjMessage::SetCrossfader { value }),
        MidiTarget::MasterGain => Some(DjMessage::SetMasterGain { value }),
        MidiTarget::CueMix => Some(DjMessage::SetCueMix(value)),
        MidiTarget::CueGain => Some(DjMessage::SetCueGain(value)),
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
        DjMessage::SetCrossfader { .. } => vec![MidiTarget::Crossfader],
        DjMessage::SetMasterGain { .. } => vec![MidiTarget::MasterGain],
        DjMessage::SetCueMix(_) => vec![MidiTarget::CueMix],
        DjMessage::SetCueGain(_) => vec![MidiTarget::CueGain],
        DjMessage::ResetFilter(deck) => vec![MidiTarget::Filter { deck: *deck }],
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
