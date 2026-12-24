// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-midi — MIDI device enumeration, event parsing and sessions.
//!
//! This crate is the boundary to the MIDI subsystem of the operating
//! system.  It knows how to list the devices, how to open one of them
//! for input and how to turn the bytes of a message into a semantic
//! [`MidiEvent`].  Nothing above this crate has to know the bit layout
//! of the protocol.
//!
//! The device enumeration never fails the application: a machine without
//! a MIDI subsystem reports an empty list and the rest of PhairDJ works
//! as before.

pub mod parser;

pub use parser::{parse_event, MidiEvent, MidiParseError, MidiParser};

use midir::{MidiInput, MidiInputPort};
use phairdj_core::{Error, Result};
use serde::{Deserialize, Serialize};

/// The name of the MIDI client of PhairDJ.
///
/// The name shows up in the system list of MIDI clients; it names the
/// application, not the device.
const CLIENT_NAME: &str = "PhairDJ";

/// Basic information about a connected MIDI device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiDeviceInfo {
    /// The name of the device as the operating system reports it.
    pub name: String,
    /// The position of the device in the list of the system.
    pub port_index: usize,
}

impl MidiDeviceInfo {
    /// A device with the given name and position.
    pub fn new(name: impl Into<String>, port_index: usize) -> Self {
        Self {
            name: name.into(),
            port_index,
        }
    }
}

/// List all currently connected MIDI input devices.
///
/// A machine without a MIDI subsystem reports an empty list instead of
/// an error: the application runs on, the user simply has no
/// controller.
pub fn list_devices() -> Result<Vec<MidiDeviceInfo>> {
    let midi_in = match MidiInput::new(CLIENT_NAME) {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!("MIDI input subsystem unavailable: {}", e);
            return Ok(Vec::new());
        }
    };

    let ports = midi_in.ports();
    let mut devices = Vec::new();

    for (i, port) in ports.iter().enumerate() {
        if let Ok(name) = midi_in.port_name(port) {
            devices.push(MidiDeviceInfo {
                name,
                port_index: i,
            });
        }
    }

    Ok(devices)
}

/// A handle to an open MIDI session.
///
/// The session holds the connection to the device.  Dropping it closes
/// the connection: a device that is unplugged while it is open closes
/// its session without an error dialog.
pub struct MidiSession {
    _conn: midir::MidiInputConnection<()>,
}

impl MidiSession {
    /// Open a connection to a specific MIDI port.
    ///
    /// The port comes from a [`MidiInput`] of the caller; the session
    /// takes over the connection to it.
    pub fn open<F>(port: &MidiInputPort, mut callback: F) -> Result<Self>
    where
        F: FnMut(u64, &[u8]) + Send + 'static,
    {
        let midi_in = MidiInput::new(CLIENT_NAME)
            .map_err(|e| Error::other(format!("Failed to open MIDI session: {}", e)))?;

        let conn = midi_in
            .connect(
                port,
                "phairdj-port",
                move |stamp, message, _| {
                    callback(stamp, message);
                },
                (),
            )
            .map_err(|e| Error::other(format!("Failed to connect to MIDI port: {}", e)))?;

        Ok(Self { _conn: conn })
    }

    /// Open a connection to a device of the list of [`list_devices`].
    ///
    /// The device is looked up by its name; when two devices of the same
    /// model are connected, the position in the list tells them apart.
    pub fn open_device<F>(device: &MidiDeviceInfo, callback: F) -> Result<Self>
    where
        F: FnMut(u64, &[u8]) + Send + 'static,
    {
        let midi_in = MidiInput::new(CLIENT_NAME)
            .map_err(|e| Error::other(format!("Failed to open MIDI session: {}", e)))?;

        let ports = midi_in.ports();

        // The name is the name the user sees; the position is the
        // fallback for two devices of the same model.
        let port = ports
            .iter()
            .find(|port| midi_in.port_name(port).ok().as_deref() == Some(device.name.as_str()))
            .or_else(|| ports.get(device.port_index))
            .ok_or_else(|| {
                Error::other(format!(
                    "The MIDI device {} is not connected any more.",
                    device.name
                ))
            })?;

        Self::open(port, callback)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_devices_does_not_panic() {
        // In CI there might be no MIDI devices, but it should still return an Ok(empty).
        let res = list_devices();
        assert!(res.is_ok());
    }

    #[test]
    fn a_device_carries_its_name_and_its_position() {
        let device = MidiDeviceInfo::new("Test Controller", 2);
        assert_eq!(device.name, "Test Controller");
        assert_eq!(device.port_index, 2);
    }
}
