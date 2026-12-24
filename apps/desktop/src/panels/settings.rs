// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings.rs — the resolved paths and the music root editor.
//!
//! The panel shows where the application reads and writes its files and
//! lets the user change the music root.  A broken configuration is
//! reported here; it never stops the application.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, container, horizontal_space, row, text, text_input};
use iced::{Alignment, Element, Length};

use phairdj_midi::MidiDeviceInfo;

use crate::app::{AppState, Message};
use crate::dj::{
    configured_cue_device, configured_output_device, AudioPreset, SUPPORTED_BUFFER_SIZES,
    SUPPORTED_SAMPLE_RATES,
};
use crate::midi::MidiCommand;
use crate::theme::{self, StatusBadge, TOKENS};

mod auto_gain;
mod mcp;

/// The sample rates the user can choose for the audio stream.
const SAMPLE_RATE_CHOICES: [u32; 3] = [44_100, 48_000, 96_000];

/// The buffer sizes the user can choose for the audio stream.
const BUFFER_SIZE_CHOICES: [u32; 4] = [64, 128, 256, 512];

/// The number of output device chips in one row.
///
/// The names of the devices are long; three of them fit into a row of
/// the panel without the names being cut off.
const DEVICE_CHIPS_PER_ROW: usize = 3;

/// The supported values as a readable list.
fn supported_values(values: &[u32]) -> String {
    values
        .iter()
        .map(|value| value.to_string())
        .collect::<Vec<String>>()
        .join(", ")
}

/// The settings panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let editor = container(
        row![
            text("Music folder").size(12).color(TOKENS.text_muted),
            text_input("~/Music", state.music_root_input.as_str())
                .on_input(Message::MusicRootChanged)
                .style(theme::text_input_style())
                .width(Length::Fill),
            button(text("Save").size(13))
                .on_press(Message::SaveSettings)
                .style(theme::primary_button_style()),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(10)
    .style(theme::toolbar_style())
    .width(Length::Fill);

    let paths = column![
        path_row(
            "Music root".to_string(),
            format!(
                "{} (present: {})",
                state.music_root.display(),
                if state.music_root_present {
                    "yes"
                } else {
                    "no"
                }
            ),
        ),
        path_row(
            "Library database".to_string(),
            state
                .diagnostics
                .library_database_path
                .display()
                .to_string(),
        ),
        path_row(
            "Cache root".to_string(),
            state.cache_root.display().to_string(),
        ),
        path_row(
            "User settings".to_string(),
            state.settings_path.display().to_string(),
        ),
    ]
    .spacing(4);

    let mut parts: Vec<Element<'_, Message>> = vec![
        text("Paths").size(15).color(TOKENS.text_bright).into(),
        paths.into(),
        text("Music folder")
            .size(15)
            .color(TOKENS.text_bright)
            .into(),
        editor.into(),
        text("Audio").size(15).color(TOKENS.text_bright).into(),
        audio_section(state),
        text("Auto gain").size(15).color(TOKENS.text_bright).into(),
        auto_gain::view(state),
        text("MIDI").size(15).color(TOKENS.text_bright).into(),
        midi_section(state),
        text("MCP Agent Bridge")
            .size(15)
            .color(TOKENS.text_bright)
            .into(),
        mcp::view(state),
    ];

    if let Some(notice) = state.settings_notice.as_ref() {
        parts.push(text(notice.as_str()).size(12).color(TOKENS.text).into());
    }

    if !state.warnings.is_empty() {
        parts.push(text("Warnings").size(15).color(TOKENS.text_bright).into());
        parts.push(warning_list(state));
    }

    column(parts).spacing(10).width(Length::Fill).into()
}

/// The audio section of the settings panel.
///
/// The section shows the sample rate and the buffer size of the audio
/// stream and lets the user choose them.  The values are applied live:
/// the streams are opened again when the settings are written, so the
/// panel names the values the engine runs with right now.
fn audio_section(state: &AppState) -> Element<'_, Message> {
    let sample_rate = row![
        text("Sample rate").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            SAMPLE_RATE_CHOICES
                .iter()
                .map(|rate| {
                    (
                        format!("{} Hz", rate / 1000),
                        state.settings.audio.sample_rate == *rate,
                        Message::AudioSampleRate(*rate),
                    )
                })
                .collect(),
            78.0,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let buffer_size = row![
        text("Buffer size").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            BUFFER_SIZE_CHOICES
                .iter()
                .map(|size| {
                    (
                        format!("{size}"),
                        state.settings.audio.buffer_size == *size,
                        Message::AudioBufferSize(*size),
                    )
                })
                .collect(),
            78.0,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // The presets are the named ways a DJ chooses a buffer size: the
    // preset that is active carries the accent of the interface.
    let active = AudioPreset::for_buffer_size(state.settings.audio.buffer_size);

    let presets = row![
        text("Latency preset").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            AudioPreset::all()
                .iter()
                .map(|preset| {
                    (
                        preset.label().to_string(),
                        active == Some(*preset),
                        Message::AudioPresetSelected(*preset),
                    )
                })
                .collect(),
            132.0,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let supported = row![
        text("Supported values").size(11).color(TOKENS.text_muted),
        text(format!(
            "{} Hz; {} frames",
            supported_values(&SUPPORTED_SAMPLE_RATES),
            supported_values(&SUPPORTED_BUFFER_SIZES)
        ))
        .size(11)
        .color(TOKENS.text),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let running = row![
        text("The engine runs at").size(11).color(TOKENS.text_muted),
        text(format!(
            "{} Hz / {} frames",
            state.dj.sample_rate(),
            state.dj.buffer_size()
        ))
        .size(11)
        .color(TOKENS.text),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let apply = row![
        button(text("Apply Audio Settings").size(12))
            .on_press(Message::ApplyAudioSettings)
            .style(theme::primary_button_style()),
        text("Applied live on Save: the audio streams are opened again with the new sample rate, buffer size, output device and cue device. The decks keep their state.")
            .size(11)
            .color(TOKENS.warning),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    column![
        sample_rate,
        buffer_size,
        presets,
        supported,
        running,
        output_device_section(state),
        cue_device_section(state),
        apply,
    ]
    .spacing(8)
    .width(Length::Fill)
    .into()
}

/// The output device section of the settings panel.
///
/// The section lists the device of the system and every device the
/// audio backend offers.  The chosen device carries the accent of the
/// interface.  The device is read when the application starts and
/// whenever the user asks for it, because a device can be plugged in
/// while PhairDJ runs.
fn output_device_section(state: &AppState) -> Element<'_, Message> {
    let toolbar = row![
        text("Output device").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        button(text("Refresh audio devices").size(11))
            .on_press(Message::RefreshOutputDevices)
            .style(theme::secondary_button_style()),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let chips = output_device_chips(state);

    let running = row![
        text("The engine plays through")
            .size(11)
            .color(TOKENS.text_muted),
        text(
            state
                .dj
                .output_device()
                .unwrap_or("the output device of the system")
        )
        .size(11)
        .color(TOKENS.text),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    column![toolbar, chips, running]
        .spacing(8)
        .width(Length::Fill)
        .into()
}

/// The chips of the output devices.
///
/// The first chip is the device of the system; the other chips are the
/// devices the audio backend offers.  The chip of the chosen device
/// carries the accent of the interface.
fn output_device_chips(state: &AppState) -> Element<'static, Message> {
    let chosen = configured_output_device(&state.settings);

    let mut choices: Vec<(String, bool, Message)> = vec![(
        "System Default".to_string(),
        chosen.is_none(),
        Message::OutputDeviceSelected(String::new()),
    )];

    for device in state.output_devices.iter() {
        let selected = chosen.as_deref() == Some(device.as_str());
        choices.push((
            device.clone(),
            selected,
            Message::OutputDeviceSelected(device.clone()),
        ));
    }

    if choices.len() == 1 {
        return column![
            text("No output device was found. The system default is used.")
                .size(11)
                .color(TOKENS.text_muted)
        ]
        .into();
    }

    let rows = choices
        .chunks(DEVICE_CHIPS_PER_ROW)
        .map(|chunk| device_chip_row(chunk.to_vec()))
        .collect::<Vec<Element<'static, Message>>>();

    column(rows).spacing(6).into()
}

/// The section of the headphone cue device.
///
/// The cue bus can play through a second device, so the DJ hears the
/// cued decks in the headphones while the room hears the main output.
/// The chips name the device of the system and every device the audio
/// backend offers; the chosen one carries the accent of the interface.
fn cue_device_section(state: &AppState) -> Element<'_, Message> {
    let chips = cue_device_chips(state);

    let label = text("Headphone / Cue device")
        .size(12)
        .color(TOKENS.text_muted);

    let configured = row![
        text("The settings name").size(11).color(TOKENS.text_muted),
        text(state.dj.cue_device().unwrap_or("no second device"))
            .size(11)
            .color(TOKENS.text),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let running = row![
        text("The headphone cue plays through")
            .size(11)
            .color(TOKENS.text_muted),
        text(state.dj.active_cue_device().unwrap_or("the main output"))
            .size(11)
            .color(TOKENS.text),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    column![label, chips, configured, running]
        .spacing(8)
        .width(Length::Fill)
        .into()
}

/// The chips of the cue devices.
///
/// The first chip is the main output: the cue bus plays through the
/// output of the room.  The other chips are the devices the audio
/// backend offers.
fn cue_device_chips(state: &AppState) -> Element<'static, Message> {
    let chosen = configured_cue_device(&state.settings);

    let mut choices: Vec<(String, bool, Message)> = vec![(
        "None".to_string(),
        chosen.is_none(),
        Message::CueDeviceSelected(String::new()),
    )];

    for device in state.output_devices.iter() {
        let selected = chosen.as_deref() == Some(device.as_str());
        choices.push((
            device.clone(),
            selected,
            Message::CueDeviceSelected(device.clone()),
        ));
    }

    let rows = choices
        .chunks(DEVICE_CHIPS_PER_ROW)
        .map(|chunk| device_chip_row(chunk.to_vec()))
        .collect::<Vec<Element<'static, Message>>>();

    column(rows).spacing(6).into()
}

/// One row of output device chips.
fn device_chip_row(choices: Vec<(String, bool, Message)>) -> Element<'static, Message> {
    let buttons = choices.into_iter().map(|(label, selected, message)| {
        button(text(label).size(11).color(if selected {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(message)
        .style(theme::toggle_button_style(selected, TOKENS.accent))
        .width(Length::Fixed(220.0))
        .into()
    });

    row(buttons).spacing(6).into()
}

/// A row of buttons that choose a value.
///
/// The chosen value carries the accent of the interface; the other
/// buttons stay quiet.  The width is the width of one button, so a
/// long label stays readable.
fn chip_row(choices: Vec<(String, bool, Message)>, width: f32) -> Element<'static, Message> {
    let buttons = choices.into_iter().map(|(label, selected, message)| {
        button(text(label).size(11).color(if selected {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(message)
        .style(theme::toggle_button_style(selected, TOKENS.accent))
        .width(Length::Fixed(width))
        .into()
    });

    row(buttons).spacing(6).into()
}

/// The section of the MIDI devices.
fn midi_section(state: &AppState) -> Element<'_, Message> {
    let toolbar = row![
        button(text("Refresh").size(13))
            .on_press(Message::Midi(MidiCommand::Refresh))
            .style(theme::secondary_button_style()),
        text(state.midi.status_text()).size(12).color(TOKENS.text),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut devices: Vec<Element<'_, Message>> = Vec::new();

    if state.midi.devices().is_empty() {
        devices.push(
            text("No MIDI device was found. Press Refresh to read the list again.")
                .size(12)
                .color(TOKENS.text_muted)
                .into(),
        );
    }

    for device in state.midi.devices().iter() {
        devices.push(device_row(state, device));
    }

    let list = column(devices).spacing(4);

    column![
        container(toolbar)
            .padding(10)
            .style(theme::toolbar_style())
            .width(Length::Fill),
        list,
    ]
    .spacing(8)
    .width(Length::Fill)
    .into()
}

/// One device of the list and the button that opens its session.
fn device_row(state: &AppState, device: &MidiDeviceInfo) -> Element<'static, Message> {
    let connected = state
        .midi
        .connected()
        .map(|open| open.port_index == device.port_index && open.name == device.name)
        .unwrap_or(false);

    let action = if connected {
        button(text("Disconnect").size(12))
            .on_press(Message::Midi(MidiCommand::Disconnect))
            .style(theme::secondary_button_style())
    } else {
        button(text("Connect").size(12))
            .on_press(Message::Midi(MidiCommand::Connect(device.clone())))
            .style(theme::primary_button_style())
    };

    row![
        text(device.name.clone()).size(12).color(TOKENS.text),
        horizontal_space(),
        action,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// One line of the path list.
fn path_row(label: String, value: String) -> Element<'static, Message> {
    row![
        container(text(label).size(12).color(TOKENS.text_muted)).width(Length::Fixed(160.0)),
        text(value).size(12).color(TOKENS.text),
    ]
    .spacing(8)
    .into()
}

/// The list of warnings about the configuration.
fn warning_list(state: &AppState) -> Element<'_, Message> {
    let warnings = column(
        state
            .warnings
            .iter()
            .map(|warning| {
                row![
                    container(text("warning").size(10).color(TOKENS.warning))
                        .padding(3)
                        .style(theme::badge_style(StatusBadge::Warning)),
                    text(warning.as_str()).size(12).color(TOKENS.text),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            })
            .collect::<Vec<Element<'_, Message>>>(),
    )
    .spacing(4);

    container(warnings)
        .padding(10)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into()
}
