// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/diagnostics.rs — the state of the application.
//!
//! The panel lists every resolved path with the information DOC-004 asks
//! for: the path itself, whether it exists and its permissions.  It
//! shows the version of the application and the file the configuration is
//! read from.
//!
//! Only paths are shown.  No token, no environment variable and no other
//! secret is part of this view.

use iced::widget::{button, column, container, row, text};
use iced::{Element, Length};

use phairdj_core::config::describe_permissions;

use crate::app::{AppState, Message};
use crate::theme::{self, TOKENS};

/// The version of the application.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The diagnostics panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let version = column![
        text("Application").size(15).color(TOKENS.text_bright),
        info_row("Version", VERSION),
        info_row(
            "Configuration file",
            &state.settings_path.display().to_string(),
        ),
        info_row(
            "Library database",
            &state
                .diagnostics
                .library_database_path
                .display()
                .to_string(),
        ),
        info_row(
            "Cache root",
            &state.diagnostics.cache_root.display().to_string()
        ),
        info_row(
            "Settings validated against the schema",
            if state.schema_validated { "yes" } else { "no" },
        ),
        info_row(
            "Shipped defaults",
            &optional_path(state.defaults_path.as_deref()),
        ),
        info_row("Schema", &optional_path(state.schema_path.as_deref())),
        info_row(
            "Database at start-up",
            if state.database_present {
                "already present"
            } else {
                "created"
            },
        ),
    ]
    .spacing(4);

    let mut directories: Vec<Element<'static, Message>> = vec![text("Directories")
        .size(15)
        .color(TOKENS.text_bright)
        .into()];
    for directory in state.diagnostics.directories.iter() {
        directories.push(directory_row(
            directory.purpose.label(),
            &directory.path.display().to_string(),
            if directory.exists { "yes" } else { "no" },
            &directory.permissions,
        ));
    }

    let mut files: Vec<Element<'static, Message>> =
        vec![text("Files").size(15).color(TOKENS.text_bright).into()];
    files.push(file_row(
        "Configuration file",
        &state.settings_path.display().to_string(),
    ));
    files.push(file_row(
        "Library database",
        &state
            .diagnostics
            .library_database_path
            .display()
            .to_string(),
    ));

    let report = crate::app::diagnostic_report(state);

    let mut configuration: Vec<Element<'static, Message>> = vec![text("Configuration")
        .size(15)
        .color(TOKENS.text_bright)
        .into()];
    for (key, value) in &report.settings {
        configuration.push(info_row(key, value));
    }

    let mut library: Vec<Element<'static, Message>> =
        vec![text("Library").size(15).color(TOKENS.text_bright).into()];
    for (key, value) in &report.library_counts {
        library.push(info_row(key, value));
    }

    let mut engines: Vec<Element<'static, Message>> =
        vec![text("Engines").size(15).color(TOKENS.text_bright).into()];
    engines.push(info_row("Audio backend", &report.audio_backend));
    engines.push(info_row("Inference backend", &report.inference_backend));
    engines.push(info_row("Platform", &report.platform));
    engines.push(info_row(
        "Output device (configured)",
        &configured_output_device(&state.settings),
    ));
    engines.push(info_row(
        "Output device (active)",
        &active_output_device(state),
    ));
    engines.push(info_row(
        "Cue device (configured)",
        &configured_cue_device(&state.settings),
    ));
    engines.push(info_row("Cue device (active)", &active_cue_device(state)));
    engines.push(info_row(
        "Cue output stream",
        if state.dj.has_cue_output() {
            "a second stream for the headphone cue"
        } else {
            "the headphone cue plays through the main output"
        },
    ));

    let mut midi: Vec<Element<'static, Message>> =
        vec![text("MIDI").size(15).color(TOKENS.text_bright).into()];
    midi.push(info_row(
        "Connected device",
        &match state.midi.connected() {
            Some(device) => device.name.clone(),
            None => "not connected".to_string(),
        },
    ));
    midi.push(info_row(
        "Devices found",
        &state.midi.devices().len().to_string(),
    ));
    midi.push(info_row(
        "Bindings",
        &state.midi.bindings().len().to_string(),
    ));

    let mut agent: Vec<Element<'static, Message>> = vec![text("Agent bridge (MCP)")
        .size(15)
        .color(TOKENS.text_bright)
        .into()];
    agent.push(info_row("Access mode", state.mcp.access().label()));
    agent.push(info_row(
        "Safe mode",
        if state.mcp.safe_mode() {
            "on — the tools that move the decks are out of reach"
        } else {
            "off — the transport tools are reachable"
        },
    ));
    agent.push(info_row(
        "Reachable tools",
        &tool_list(state.mcp.reachable_tools()),
    ));
    agent.push(info_row(
        "Audited calls",
        &state.mcp.audit_entry_count().to_string(),
    ));
    agent.push(info_row(
        "Audit log",
        &optional_path(state.mcp.audit_log_path()),
    ));

    // The live telemetry of the engine: what the engine said the last
    // time it was read.  The rows are the same ones the exported report
    // carries, so a bug report and the panel never disagree.
    let mut telemetry: Vec<Element<'static, Message>> = vec![text("Live Audio Telemetry")
        .size(15)
        .color(TOKENS.text_bright)
        .into()];
    for (label, value) in &state.dj.engine_telemetry_rows() {
        telemetry.push(info_row(label, value));
    }

    let export = row![
        button(text("Export diagnostic report").size(13))
            .on_press(Message::ExportDiagnosticDump)
            .style(theme::primary_button_style()),
        match state.dump_path.as_ref() {
            Some(path) => text(format!("written to {}", path.display()))
                .size(11)
                .color(TOKENS.text_muted),
            None => text("the report contains no track path and no audio data")
                .size(11)
                .color(TOKENS.text_muted),
        },
    ]
    .spacing(10)
    .align_y(iced::Center);

    column![
        version,
        column(directories).spacing(4),
        column(files).spacing(4),
        column(configuration).spacing(4),
        column(engines).spacing(4),
        column(midi).spacing(4),
        column(agent).spacing(4),
        column(library).spacing(4),
        column(telemetry).spacing(4),
        export
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}

/// One line of the header block.
fn info_row(label: &str, value: &str) -> Element<'static, Message> {
    row![
        container(text(label.to_string()).size(12).color(TOKENS.text_muted))
            .width(Length::Fixed(240.0)),
        text(value.to_string()).size(12).color(TOKENS.text),
    ]
    .spacing(8)
    .into()
}

/// The output device the settings name.
///
/// The empty setting means the device of the system.
fn configured_output_device(settings: &phairdj_core::config::Settings) -> String {
    let name = settings.audio.output_device.trim();

    if name.is_empty() {
        "the output device of the system".to_string()
    } else {
        name.to_string()
    }
}

/// The output device the engine plays through.
///
/// The device of the active engine differs from the configured one when
/// the configured device was not there any more and the engine fell
/// back to the device of the system.
fn active_output_device(state: &AppState) -> String {
    match state.dj.output_device() {
        Some(name) => name.to_string(),
        None => "the output device of the system".to_string(),
    }
}

/// The cue device the settings name.
///
/// The empty setting and the name `none` mean the headphone cue plays
/// through the main output.
fn configured_cue_device(settings: &phairdj_core::config::Settings) -> String {
    match crate::dj::configured_cue_device(settings) {
        Some(name) => name,
        None => "the main output".to_string(),
    }
}

/// The device the headphone cue plays through.
///
/// The device of the active engine differs from the configured one when
/// the configured device was not there any more and the cue bus moved
/// back into the main output.
fn active_cue_device(state: &AppState) -> String {
    match state.dj.active_cue_device() {
        Some(name) => name.to_string(),
        None => "the main output".to_string(),
    }
}

/// One line of the directory list.
fn directory_row(
    label: &str,
    path: &str,
    exists: &str,
    permissions: &str,
) -> Element<'static, Message> {
    row![
        container(text(label.to_string()).size(12).color(TOKENS.text_muted))
            .width(Length::Fixed(120.0)),
        container(text(path.to_string()).size(12).color(TOKENS.text)).width(Length::Fixed(420.0)),
        container(
            text(format!("exists: {exists}"))
                .size(12)
                .color(TOKENS.text)
        )
        .width(Length::Fixed(120.0)),
        text(format!("permissions: {permissions}"))
            .size(12)
            .color(TOKENS.text),
    ]
    .spacing(8)
    .into()
}

/// One line of the file list.
fn file_row(label: &str, path: &str) -> Element<'static, Message> {
    row![
        container(text(label.to_string()).size(12).color(TOKENS.text_muted))
            .width(Length::Fixed(240.0)),
        container(text(path.to_string()).size(12).color(TOKENS.text)).width(Length::Fixed(420.0)),
        container(
            text(format!("exists: {}", path_exists(path)))
                .size(12)
                .color(TOKENS.text)
        )
        .width(Length::Fixed(120.0)),
        text(format!(
            "permissions: {}",
            describe_permissions(std::path::Path::new(path))
        ))
        .size(12)
        .color(TOKENS.text),
    ]
    .spacing(8)
    .into()
}

/// Whether a path exists.
fn path_exists(path: &str) -> bool {
    std::path::Path::new(path).exists()
}

/// A path that may be absent.
fn optional_path(path: Option<&std::path::Path>) -> String {
    match path {
        Some(path) => path.display().to_string(),
        None => "not found".to_string(),
    }
}

/// The tools the agent may call, as a readable list.
///
/// An empty list means that the bridge is in the default-deny mode and
/// that no tool is reachable at all.
fn tool_list(tools: Vec<&'static str>) -> String {
    if tools.is_empty() {
        return "none — the bridge is in the default-deny mode".to_string();
    }

    tools.join(", ")
}
