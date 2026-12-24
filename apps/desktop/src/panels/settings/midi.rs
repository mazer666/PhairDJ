// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings/midi.rs — the MIDI devices and the mapping table.
//!
//! The section has two parts: the devices of the system and the
//! mapping of the controller to the studio.  The mapping table lists
//! every target of the studio, the control of the controller that
//! drives it and two actions per row: `Learn` binds the next message
//! of the controller to the target, `Clear` removes the binding.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, container, horizontal_space, row, scrollable, text};
use iced::{Alignment, Length};

use phairdj_midi::MidiDeviceInfo;

use crate::app::{AppState, Message, MidiMappingAction};
use crate::midi::controls::{MidiTarget, TargetGroup};
use crate::midi::profile::ControllerPreset;
use crate::midi::MidiCommand;
use crate::theme::{self, TOKENS};

/// The width of the column of the target.
const TARGET_COLUMN_WIDTH: f32 = 190.0;

/// The width of the column of the binding.
const BINDING_COLUMN_WIDTH: f32 = 150.0;

/// The height of the table of the mapping.
///
/// The table scrolls; the height keeps the rest of the settings panel
/// readable.
const MAPPING_TABLE_HEIGHT: f32 = 320.0;

/// The MIDI section of the settings panel.
pub fn view(state: &AppState) -> iced::Element<'_, Message> {
    let parts: Vec<iced::Element<'_, Message>> = vec![
        devices_section(state),
        text("MIDI Mapping & Learn")
            .size(13)
            .color(TOKENS.text_bright)
            .into(),
        mapping_toolbar(state),
        // The badge of the soft takeover: it names the controls that
        // wait for the value of the software (MIDI-007).
        crate::panels::takeover::badge(state),
        mapping_status(state),
        mapping_table(state),
    ];

    column(parts).spacing(8).width(Length::Fill).into()
}

// ---------------------------------------------------------------------------
// The devices
// ---------------------------------------------------------------------------

/// The section of the MIDI devices.
fn devices_section(state: &AppState) -> iced::Element<'_, Message> {
    let toolbar = row![
        button(text("Refresh").size(13))
            .on_press(Message::Midi(MidiCommand::Refresh))
            .style(theme::secondary_button_style()),
        text(state.midi.status_text()).size(12).color(TOKENS.text),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut devices: Vec<iced::Element<'_, Message>> = Vec::new();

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
fn device_row(state: &AppState, device: &MidiDeviceInfo) -> iced::Element<'static, Message> {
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

// ---------------------------------------------------------------------------
// The toolbar of the mapping
// ---------------------------------------------------------------------------

/// The toolbar of the mapping: the presets and the two actions.
fn mapping_toolbar(state: &AppState) -> iced::Element<'_, Message> {
    let presets = row![
        text("Preset").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        preset_chips(state),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let actions = row![
        button(text("Reset Defaults").size(12))
            .on_press(Message::MidiMapping(Box::new(
                MidiMappingAction::ResetDefaults
            )))
            .style(theme::secondary_button_style()),
        button(text("Save Profile").size(12))
            .on_press(Message::MidiMapping(Box::new(
                MidiMappingAction::SaveProfile
            )))
            .style(theme::primary_button_style()),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    column![presets, actions]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

/// The chips of the built-in presets.
///
/// The preset in use carries the accent of the interface.
fn preset_chips(state: &AppState) -> iced::Element<'static, Message> {
    let chips = ControllerPreset::all().into_iter().map(|preset| {
        let selected = state.midi.preset() == preset;

        button(text(preset.label()).size(11).color(if selected {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::MidiMapping(Box::new(
            MidiMappingAction::PresetSelected(preset),
        )))
        .style(theme::toggle_button_style(selected, TOKENS.accent))
        .into()
    });

    row(chips).spacing(6).into()
}

/// The status line of the mapping.
///
/// The line shows the message of the last action: the result of a
/// learn, the state of the profile or the reason why a message was
/// ignored.
fn mapping_status(state: &AppState) -> iced::Element<'static, Message> {
    let armed = state
        .midi
        .armed_target()
        .map(|target| {
            format!(
                "Learning: {} — move a control of the controller.",
                target.label()
            )
        })
        .unwrap_or_else(|| {
            "Press Learn on a row and move the control of the controller you want to use."
                .to_string()
        });

    let learn_notice = state.midi.learn_notice().unwrap_or("").to_string();
    let profile_status = state.midi.profile_status().unwrap_or("").to_string();
    let profile = format!(
        "Profile: {} ({})",
        state.midi.profile_name(),
        state
            .midi
            .profile_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "no file".to_string())
    );

    let lines = column![
        text(armed).size(11).color(TOKENS.info),
        text(learn_notice).size(11).color(TOKENS.warning),
        text(profile_status).size(11).color(TOKENS.text_muted),
        text(profile).size(11).color(TOKENS.text_subtle),
    ]
    .spacing(2);

    container(lines)
        .padding(8)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// The table of the mapping
// ---------------------------------------------------------------------------

/// The table of the mapping.
///
/// The table shows every target of the studio, grouped by the part of
/// the studio it belongs to.
fn mapping_table(state: &AppState) -> iced::Element<'static, Message> {
    let mut rows: Vec<iced::Element<'static, Message>> = Vec::new();

    for group in TargetGroup::all() {
        rows.push(group_header(group));

        for target in MidiTarget::all() {
            if target.group() == group {
                rows.push(target_row(state, target));
            }
        }
    }

    container(scrollable(column(rows).spacing(2).width(Length::Fill)))
        .height(Length::Fixed(MAPPING_TABLE_HEIGHT))
        .width(Length::Fill)
        .style(theme::toolbar_style())
        .into()
}

/// The header of a group of targets.
fn group_header(group: TargetGroup) -> iced::Element<'static, Message> {
    text(group.label().to_uppercase())
        .size(10)
        .color(TOKENS.deck_a)
        .into()
}

/// One row of the table: the target, its binding and the two actions.
fn target_row(state: &AppState, target: MidiTarget) -> iced::Element<'static, Message> {
    let armed = state.midi.armed_target() == Some(target);
    let binding = state.midi.binding_for(target);

    let binding_text = match binding.as_ref() {
        Some(binding) => binding.label(),
        None => "Unassigned".to_string(),
    };

    let binding_color = if armed {
        TOKENS.accent
    } else if binding.is_some() {
        TOKENS.text
    } else {
        TOKENS.text_subtle
    };

    let learn_button = if armed {
        button(text("Listening...").size(11))
            .on_press(Message::MidiMapping(Box::new(
                MidiMappingAction::LearnToggled(target),
            )))
            .style(theme::primary_button_style())
    } else {
        button(text("Learn").size(11))
            .on_press(Message::MidiMapping(Box::new(
                MidiMappingAction::LearnToggled(target),
            )))
            .style(theme::secondary_button_style())
    };

    let clear_button = match binding {
        Some(_) => button(text("Clear").size(11))
            .on_press(Message::MidiMapping(Box::new(
                MidiMappingAction::BindingCleared(target),
            )))
            .style(theme::secondary_button_style()),
        None => button(text("Clear").size(11)).style(theme::secondary_button_style()),
    };

    row![
        container(text(target.label()).size(12).color(TOKENS.text_bright))
            .width(Length::Fixed(TARGET_COLUMN_WIDTH)),
        container(text(binding_text).size(12).color(binding_color))
            .width(Length::Fixed(BINDING_COLUMN_WIDTH)),
        horizontal_space(),
        learn_button,
        clear_button,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
