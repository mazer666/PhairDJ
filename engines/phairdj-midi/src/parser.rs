// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! parser.rs — raw MIDI bytes into semantic events.
//!
//! A MIDI message is a status byte that names the kind of the message
//! and the data bytes that carry its values.  This module turns such a
//! list of bytes into a [`MidiEvent`], so that the rest of the
//! application never has to know the bit layout of the protocol.
//!
//! Two rules hold here:
//!
//!   * a message that is not complete is refused, never guessed;
//!   * the running status of the protocol is honoured: a packet that
//!     carries only data bytes belongs to the status byte of the message
//!     before it.

/// The status byte of a note off message.
const NOTE_OFF: u8 = 0x80;

/// The status byte of a note on message.
const NOTE_ON: u8 = 0x90;

/// The status byte of a control change message.
const CONTROL_CHANGE: u8 = 0xB0;

/// The number of data bytes of the messages this parser knows.
const DATA_BYTES: usize = 2;

/// The highest value a data byte may have.
const MAX_DATA_BYTE: u8 = 0x7F;

/// The number of channels of the MIDI protocol.
const CHANNEL_COUNT: u8 = 16;

/// A semantic MIDI event.
///
/// The events carry the values of the protocol in the units of the
/// protocol: a note number, a velocity and a control value are all
/// 0 … 127.  A control that works with a range from zero to one gets
/// that range from [`MidiEvent::normalized_value`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEvent {
    /// A key was pressed.
    NoteOn {
        /// The channel of the message, 1 … 16.
        channel: u8,
        /// The key that was pressed, 0 … 127.
        note: u8,
        /// The strength of the press, 1 … 127.
        velocity: u8,
    },
    /// A key was released.
    NoteOff {
        /// The channel of the message, 1 … 16.
        channel: u8,
        /// The key that was released, 0 … 127.
        note: u8,
    },
    /// A continuous control was moved.
    ControlChange {
        /// The channel of the message, 1 … 16.
        channel: u8,
        /// The control that was moved, 0 … 127.
        cc: u8,
        /// The new value of the control, 0 … 127.
        value: u8,
    },
}

impl MidiEvent {
    /// The channel of the event, 1 … 16.
    pub fn channel(&self) -> u8 {
        match self {
            MidiEvent::NoteOn { channel, .. }
            | MidiEvent::NoteOff { channel, .. }
            | MidiEvent::ControlChange { channel, .. } => *channel,
        }
    }

    /// The number of the control: the key of a note, the number of a
    /// continuous control.
    pub fn number(&self) -> u8 {
        match self {
            MidiEvent::NoteOn { note, .. } | MidiEvent::NoteOff { note, .. } => *note,
            MidiEvent::ControlChange { cc, .. } => *cc,
        }
    }

    /// The value of the event, from zero to one.
    ///
    /// A note carries its velocity, a continuous control its value; both
    /// run from zero to 127 in the protocol, so both are scaled here.
    pub fn normalized_value(&self) -> f32 {
        let raw = match self {
            MidiEvent::NoteOn { velocity, .. } => *velocity,
            MidiEvent::NoteOff { .. } => 0,
            MidiEvent::ControlChange { value, .. } => *value,
        };
        f32::from(raw) / f32::from(MAX_DATA_BYTE)
    }

    /// True when the event carries an absolute value of a control.
    ///
    /// Only such an event can be learned: a relative wheel or a endless
    /// encoder has no position of its own.
    pub fn is_absolute(&self) -> bool {
        matches!(self, MidiEvent::ControlChange { .. })
    }
}

/// The reason why a packet of bytes is not a MIDI event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiParseError {
    /// The packet holds no byte at all.
    EmptyPacket,
    /// The packet ends before the message is complete.
    IncompletePacket {
        /// The number of bytes the message needs.
        expected: usize,
        /// The number of bytes the packet holds.
        received: usize,
    },
    /// The packet holds more than one message.
    TrailingBytes {
        /// The number of messages that were expected.
        expected: usize,
        /// The number of messages the packet holds.
        received: usize,
    },
    /// The status byte names a message this parser does not know.
    UnknownStatus(u8),
    /// A data byte is not a data byte.
    DataByteOutOfRange(u8),
    /// Data bytes arrived without a status byte before them.
    RunningStatusWithoutStatus,
}

impl MidiParseError {
    /// The message the user sees.
    pub fn message(&self) -> String {
        match self {
            MidiParseError::EmptyPacket => "The MIDI packet was empty.".to_string(),
            MidiParseError::IncompletePacket { expected, received } => format!(
                "The MIDI message needs {expected} byte(s) but the packet holds {received}."
            ),
            MidiParseError::TrailingBytes { expected, received } => {
                format!("The MIDI packet holds {received} message(s) but {expected} was expected.")
            }
            MidiParseError::UnknownStatus(status) => {
                format!("The MIDI status byte {status:#04x} is not supported.")
            }
            MidiParseError::DataByteOutOfRange(byte) => {
                format!("The MIDI data byte {byte:#04x} is not a data byte.")
            }
            MidiParseError::RunningStatusWithoutStatus => {
                "The MIDI packet holds data bytes without a status byte.".to_string()
            }
        }
    }
}

impl std::fmt::Display for MidiParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.message())
    }
}

impl std::error::Error for MidiParseError {}

/// Read one message out of a packet of MIDI bytes.
///
/// The packet must hold exactly one message: a status byte and its data
/// bytes.  A packet with more messages is refused, so that a caller
/// never believes it has read a message it has not read.
pub fn parse_event(packet: &[u8]) -> Result<MidiEvent, MidiParseError> {
    let (mut events, _) = parse_packet(packet, None)?;

    match events.len() {
        1 => Ok(events.remove(0)),
        0 => Err(MidiParseError::EmptyPacket),
        received => Err(MidiParseError::TrailingBytes {
            expected: 1,
            received,
        }),
    }
}

/// The parser of a MIDI stream.
///
/// The parser remembers the status byte of the last message, so that a
/// packet that carries only data bytes — the running status of the
/// protocol — is read as a message of that kind.
#[derive(Debug, Default, Clone)]
pub struct MidiParser {
    /// The status byte of the last message that was read.
    status: Option<u8>,
}

impl MidiParser {
    /// A parser that has not read a message yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Forget the status byte of the last message.
    ///
    /// The parser is used for one device; a new device starts without
    /// a status byte of its own.
    pub fn reset(&mut self) {
        self.status = None;
    }

    /// Read every message of a packet.
    ///
    /// A packet may hold one message or several; the events are returned
    /// in the order of the packet.
    pub fn parse(&mut self, packet: &[u8]) -> Result<Vec<MidiEvent>, MidiParseError> {
        let (events, status) = parse_packet(packet, self.status)?;
        self.status = status;
        Ok(events)
    }
}

/// Read every message of a packet.
///
/// The status byte of the last message is returned with the events, so
/// that the caller can keep it for the next packet.
fn parse_packet(
    packet: &[u8],
    previous_status: Option<u8>,
) -> Result<(Vec<MidiEvent>, Option<u8>), MidiParseError> {
    let mut events: Vec<MidiEvent> = Vec::new();
    let mut status = previous_status;
    let mut index = 0;

    while index < packet.len() {
        let byte = packet[index];

        // A byte with the high bit set is a status byte; a byte without
        // it is a data byte that belongs to the status byte before it.
        let status_byte = if byte >= 0x80 {
            status = Some(byte);
            index += 1;
            byte
        } else {
            match status {
                Some(status_byte) => status_byte,
                None => return Err(MidiParseError::RunningStatusWithoutStatus),
            }
        };

        let kind = status_byte & 0xF0;
        if !matches!(kind, NOTE_OFF | NOTE_ON | CONTROL_CHANGE) {
            return Err(MidiParseError::UnknownStatus(status_byte));
        }

        if packet.len() < index + DATA_BYTES {
            return Err(MidiParseError::IncompletePacket {
                expected: index + DATA_BYTES,
                received: packet.len(),
            });
        }

        let first = packet[index];
        let second = packet[index + 1];
        if first >= 0x80 {
            return Err(MidiParseError::DataByteOutOfRange(first));
        }
        if second >= 0x80 {
            return Err(MidiParseError::DataByteOutOfRange(second));
        }
        index += DATA_BYTES;

        // The channel of the protocol runs from zero to fifteen; it is
        // counted from one here, the way the manuals count it.
        let channel = (status_byte & 0x0F) + 1;
        debug_assert!((1..=CHANNEL_COUNT).contains(&channel));

        match kind {
            NOTE_OFF => events.push(MidiEvent::NoteOff {
                channel,
                note: first,
            }),
            NOTE_ON => {
                // A note on with the velocity zero is a note off; the
                // protocol says so and the controllers rely on it.
                if second == 0 {
                    events.push(MidiEvent::NoteOff {
                        channel,
                        note: first,
                    });
                } else {
                    events.push(MidiEvent::NoteOn {
                        channel,
                        note: first,
                        velocity: second,
                    });
                }
            }
            CONTROL_CHANGE => events.push(MidiEvent::ControlChange {
                channel,
                cc: first,
                value: second,
            }),
            _ => unreachable!("the kind of the message was checked before"),
        }
    }

    Ok((events, status))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_on_is_read_with_its_channel_and_velocity() {
        let event = parse_event(&[0x90, 0x3C, 0x64]).expect("the packet is a note on");
        assert_eq!(
            event,
            MidiEvent::NoteOn {
                channel: 1,
                note: 60,
                velocity: 100
            }
        );
    }

    #[test]
    fn a_note_off_is_read_with_its_channel() {
        let event = parse_event(&[0x81, 0x3C, 0x00]).expect("the packet is a note off");
        assert_eq!(
            event,
            MidiEvent::NoteOff {
                channel: 2,
                note: 60
            }
        );
    }

    #[test]
    fn a_control_change_is_read_with_its_controller_and_value() {
        let event = parse_event(&[0xB5, 0x07, 0x40]).expect("the packet is a control change");
        assert_eq!(
            event,
            MidiEvent::ControlChange {
                channel: 6,
                cc: 7,
                value: 64
            }
        );
    }

    #[test]
    fn a_note_on_with_the_velocity_zero_is_a_note_off() {
        let event = parse_event(&[0x90, 0x3C, 0x00]).expect("the packet is a note off");
        assert_eq!(
            event,
            MidiEvent::NoteOff {
                channel: 1,
                note: 60
            }
        );
    }

    #[test]
    fn an_empty_packet_is_refused() {
        assert_eq!(parse_event(&[]), Err(MidiParseError::EmptyPacket));
    }

    #[test]
    fn a_short_packet_is_refused() {
        assert_eq!(
            parse_event(&[0x90, 0x3C]),
            Err(MidiParseError::IncompletePacket {
                expected: 3,
                received: 2
            })
        );
    }

    #[test]
    fn a_packet_with_an_unknown_status_byte_is_refused() {
        assert_eq!(
            parse_event(&[0xC0, 0x05]),
            Err(MidiParseError::UnknownStatus(0xC0))
        );
    }

    #[test]
    fn a_packet_with_a_data_byte_out_of_range_is_refused() {
        assert_eq!(
            parse_event(&[0x90, 0x90, 0x40]),
            Err(MidiParseError::DataByteOutOfRange(0x90))
        );
    }

    #[test]
    fn a_packet_with_two_messages_is_refused() {
        assert_eq!(
            parse_event(&[0x90, 0x3C, 0x40, 0x80, 0x3C, 0x00]),
            Err(MidiParseError::TrailingBytes {
                expected: 1,
                received: 2
            })
        );
    }

    #[test]
    fn data_bytes_without_a_status_byte_are_refused() {
        assert_eq!(
            parse_event(&[0x3C, 0x40]),
            Err(MidiParseError::RunningStatusWithoutStatus)
        );
    }

    #[test]
    fn the_running_status_carries_the_message_before_it() {
        let mut parser = MidiParser::new();

        let events = parser
            .parse(&[0x90, 0x3C, 0x40])
            .expect("the note on is read");
        assert_eq!(events.len(), 1);

        // The next packet holds only the data bytes; they belong to the
        // note on of the packet before.
        let events = parser
            .parse(&[0x3E, 0x50])
            .expect("the running status is read");
        assert_eq!(
            events,
            vec![MidiEvent::NoteOn {
                channel: 1,
                note: 62,
                velocity: 80
            }]
        );
    }

    #[test]
    fn a_packet_may_hold_several_messages() {
        let mut parser = MidiParser::new();
        let events = parser
            .parse(&[0x90, 0x3C, 0x40, 0xB0, 0x07, 0x20])
            .expect("both messages are read");
        assert_eq!(events.len(), 2);
        assert_eq!(
            events[1],
            MidiEvent::ControlChange {
                channel: 1,
                cc: 7,
                value: 32
            }
        );
    }

    #[test]
    fn a_broken_packet_does_not_change_the_running_status() {
        let mut parser = MidiParser::new();
        let _ = parser
            .parse(&[0x90, 0x3C, 0x40])
            .expect("the note on is read");
        assert!(parser.parse(&[0xC0, 0x05]).is_err());

        // The status byte of the note on is still the one in force.
        let events = parser
            .parse(&[0x3E, 0x50])
            .expect("the running status is read");
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn the_value_of_an_event_is_scaled_to_the_range_of_one() {
        let event = parse_event(&[0xB0, 0x07, 0x7F]).expect("the packet is a control change");
        assert!((event.normalized_value() - 1.0).abs() < 1e-6);

        let event = parse_event(&[0xB0, 0x07, 0x00]).expect("the packet is a control change");
        assert!(event.normalized_value().abs() < 1e-6);
    }

    #[test]
    fn only_a_control_change_is_an_absolute_event() {
        let control = parse_event(&[0xB0, 0x07, 0x40]).expect("the packet is a control change");
        assert!(control.is_absolute());

        let note = parse_event(&[0x90, 0x3C, 0x40]).expect("the packet is a note on");
        assert!(!note.is_absolute());
    }
}
