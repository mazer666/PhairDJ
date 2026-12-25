// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/update/settings.rs — the answers to the messages of the settings.
//!
//! The module carries the settings of the user: the music folder, the
//! audio stream and its devices, the level meter, the platter, the
//! cache of the library, the diagnostic report and the bridge of the
//! agent.
//!
//! The editor of the music folder is a text field of the DJ: the
//! keyboard belongs to him while he types, and the shortcuts of the
//! studio wait (see `app/typing.rs`).

use iced::Task;

use crate::app::{
    analysis, audio_devices, auto_gain, cache, mcp, settings_apply, settings_writer, stems_model,
    typing, AppState, Message, SavedSettings,
};
use crate::dj::AudioPreset;
use phairdj_core::config::JogBendPreset;

/// The music root field changed.
pub fn set_music_root(state: &mut AppState, text: String) -> Task<Message> {
    state.music_root_input = text;
    typing::begin(state, typing::TextField::MusicRoot);
    Task::none()
}

/// The sample rate of the audio stream was chosen.
pub fn set_sample_rate(state: &mut AppState, rate: u32) -> Task<Message> {
    state.settings.audio.sample_rate = rate;
    Task::none()
}

/// The buffer size of the audio stream was chosen.
pub fn set_buffer_size(state: &mut AppState, size: u32) -> Task<Message> {
    state.settings.audio.buffer_size = size;
    Task::none()
}

/// A named latency preset was chosen.
pub fn set_latency_preset(state: &mut AppState, preset: AudioPreset) -> Task<Message> {
    audio_devices::apply_latency_preset(state, preset);
    Task::none()
}

/// The output devices of the system were read again.
pub fn refresh_output_devices(state: &mut AppState) -> Task<Message> {
    audio_devices::refresh_output_devices(state);
    Task::none()
}

/// The output device of the audio stream was chosen.
pub fn set_output_device(state: &mut AppState, device: String) -> Task<Message> {
    audio_devices::select_output_device(state, device);
    Task::none()
}

/// The device of the headphone cue was chosen.
pub fn set_cue_device(state: &mut AppState, device: String) -> Task<Message> {
    audio_devices::select_cue_device(state, device);
    Task::none()
}

/// The settings were written to the file of the user.
///
/// The write goes through the one writer of the settings file (see
/// `app/settings_writer.rs`), so that the write of the "Save" button
/// cannot overwrite a change of the window that is newer.
pub fn save_settings(state: &mut AppState) -> Task<Message> {
    settings_writer::persist(state)
}

/// The settings were written.
///
/// The write goes through the one writer of the settings file (see
/// `app/settings_writer.rs`), so that the write of the "Save" button
/// cannot overwrite a change of the window that is newer.
///
/// The answer carries the number of the write (Wave 49).  An answer
/// that is older than the state the window already holds is dropped
/// completely: the panel keeps its values and the audio streams are
/// not opened again with the settings of an old write.
pub fn settings_saved(state: &mut AppState, saved: SavedSettings) -> Task<Message> {
    if saved.sequence < state.latest_saved_sequence {
        // The window already took over a newer write: this answer is
        // old and must not take the window back.
        tracing::debug!(
            sequence = saved.sequence,
            latest = state.latest_saved_sequence,
            "an old answer of a write of the settings was dropped"
        );
        return Task::none();
    }

    if saved.sequence < settings_writer::asked_sequence(&state.settings_path) {
        // A newer write was asked for and brings its own answer: this
        // one must not take the window back before the newer one
        // arrives.
        tracing::debug!(
            sequence = saved.sequence,
            "an answer of a write of the settings was dropped: a newer write waits"
        );
        return Task::none();
    }

    state.latest_saved_sequence = saved.sequence;

    let written = settings_writer::current(&state.settings_path).unwrap_or(saved.settings);
    let settings = settings_writer::merge(state, written);

    settings_apply::apply_saved_settings(state, settings);
    Task::none()
}

/// The settings were not written.
pub fn settings_failed(state: &mut AppState, error: String) -> Task<Message> {
    state.settings_notice = Some(format!("The settings were not saved: {error}"));
    state.last_error = Some(error);
    Task::none()
}

/// The audio streams are opened again with the settings of the window.
pub fn apply_audio_settings(state: &mut AppState) -> Task<Message> {
    settings_apply::apply_audio_settings(state);
    Task::none()
}

/// The floor of the scale of the level meter was chosen.
pub fn set_meter_floor(state: &mut AppState, value: f32) -> Task<Message> {
    settings_apply::apply_meter_change(state, settings_apply::MeterChange::Floor(value));
    Task::none()
}

/// The threshold of the limiter was chosen.
pub fn set_limiter_threshold(state: &mut AppState, value: f32) -> Task<Message> {
    settings_apply::apply_meter_change(state, settings_apply::MeterChange::LimiterThreshold(value));
    Task::none()
}

/// The time the peak hold keeps a peak was chosen.
pub fn set_peak_hold(state: &mut AppState, value: f32) -> Task<Message> {
    settings_apply::apply_meter_change(state, settings_apply::MeterChange::PeakHold(value));
    Task::none()
}

/// The time a clip stays visible was chosen.
pub fn set_clip_latch(state: &mut AppState, value: f32) -> Task<Message> {
    settings_apply::apply_meter_change(state, settings_apply::MeterChange::ClipLatch(value));
    Task::none()
}

/// The length of the ramp of the vinyl brake was chosen.
pub fn set_vinyl_brake_duration(state: &mut AppState, milliseconds: u32) -> Task<Message> {
    settings_apply::apply_platter_change(
        state,
        settings_apply::PlatterChange::VinylBrakeDuration(milliseconds),
    );
    Task::none()
}

/// A range of the jog bend was chosen in the settings panel.
pub fn set_jog_bend_preset(state: &mut AppState, preset: JogBendPreset) -> Task<Message> {
    settings_apply::apply_platter_change(
        state,
        settings_apply::PlatterChange::JogBendRange(preset),
    );
    Task::none()
}

/// The diagnostic report was asked for.
pub fn export_diagnostic_dump(state: &mut AppState) -> Task<Message> {
    let report = crate::app::diagnostic_report(state);
    // The telemetry is read now and not later: the report has to show
    // the state of the engine at the moment the user asked for it.
    let telemetry = state.dj.engine_telemetry_rows();
    let target = state.cache_root.join("diagnostics");
    Task::perform(
        async move { crate::app::write_diagnostic_dump(&report, &telemetry, &target) },
        Message::DiagnosticDumpExported,
    )
}

/// The diagnostic report was written.
pub fn diagnostic_dump_written(state: &mut AppState, path: std::path::PathBuf) -> Task<Message> {
    state.dump_path = Some(path.clone());
    state.settings_notice = Some(format!(
        "The diagnostic report was written to {}.",
        path.display()
    ));
    state.last_error = None;
    Task::none()
}

/// The diagnostic report was not written.
pub fn diagnostic_dump_failed(state: &mut AppState, error: String) -> Task<Message> {
    state.dump_path = None;
    state.settings_notice = Some(format!("The diagnostic report was not written: {error}"));
    state.last_error = Some(error);
    Task::none()
}

/// The access the user granted to the agent.
pub fn set_mcp_access(state: &mut AppState, access: crate::mcp::McpAccess) -> Task<Message> {
    mcp::handle_access_selected(state, access)
}

/// The auto gain of the settings panel changed.
pub fn set_auto_gain(state: &mut AppState, change: crate::app::AutoGainChange) -> Task<Message> {
    auto_gain::handle(state, change);
    Task::none()
}

/// The audit log of the agent was asked for.
pub fn export_mcp_audit_log(state: &mut AppState) -> Task<Message> {
    mcp::handle_export_audit_log(state)
}

/// The download of the separation model was asked for.
pub fn download_stems_model(state: &mut AppState) -> Task<Message> {
    // The download starts only here, on an explicit action of the
    // user.  A separation never fetches the weights.
    state.stems_model_downloading = true;
    state.stems_model_progress = 0.0;
    state.stems_model_notice =
        Some("The separation model is being downloaded (about 290 MB).".to_string());
    stems_model::start_download(state)
}

/// The subscription channel of the model download is ready.
pub fn stems_model_channel_ready(
    state: &mut AppState,
    sender: iced::futures::channel::mpsc::UnboundedSender<crate::app::StemsModelUpdate>,
) -> Task<Message> {
    stems_model::attach_sender(state, sender);
    Task::none()
}

/// The download of the separation model reports something.
pub fn stems_model_progress(state: &mut AppState, progress: f32) -> Task<Message> {
    state.stems_model_progress = progress;
    Task::none()
}

/// The download of the separation model finished.
pub fn stems_model_finished(
    state: &mut AppState,
    outcome: Result<String, String>,
) -> Task<Message> {
    state.stems_model_downloading = false;
    match outcome {
        Ok(path) => {
            state.stems_model_progress = 1.0;
            state.stems_model_notice = Some(format!(
                "The separation model is ready and was checked ({path})."
            ));
        }
        Err(reason) => {
            state.stems_model_notice = Some(format!(
                "The separation model could not be downloaded ({reason})."
            ));
        }
    }
    Task::none()
}

/// Every track of the library that has no tempo yet is analysed.
pub fn analyse_pending(state: &mut AppState) -> Task<Message> {
    analysis::start_pending_analysis(state)
}

/// The numbers of the cache of the library were read again.
pub fn refresh_cache_stats(state: &mut AppState) -> Task<Message> {
    cache::refresh_stats(state)
}

/// The user asked to clear the waveform cache.
pub fn request_clear_waveform_cache(state: &mut AppState) -> Task<Message> {
    cache::request_clear(state)
}

/// The user keeps the waveform cache.
pub fn cancel_clear_waveform_cache(state: &mut AppState) -> Task<Message> {
    cache::cancel_clear(state)
}

/// The user confirmed that the waveform cache may be cleared.
pub fn confirm_clear_waveform_cache(state: &mut AppState) -> Task<Message> {
    cache::clear_waveform_cache(state)
}

/// The user asked to clear the stem cache.
pub fn request_clear_stem_cache(state: &mut AppState) -> Task<Message> {
    cache::request_clear_stems(state)
}

/// The user keeps the stem cache.
pub fn cancel_clear_stem_cache(state: &mut AppState) -> Task<Message> {
    cache::cancel_clear_stems(state)
}

/// The user confirmed that the stem cache may be cleared.
pub fn confirm_clear_stem_cache(state: &mut AppState) -> Task<Message> {
    cache::clear_stems_cache(state)
}
