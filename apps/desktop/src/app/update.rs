// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/update.rs — the answer to a message of the window.
//!
//! Every message of the window is answered here.  The function lives in
//! its own file, so that the state module of the window stays readable
//! in one go.
//!
//! The answers themselves live in the modules of `app/update/`: the
//! shortcuts of the studio, the library, the settings of the user and
//! the studio itself carry their own part of the work.  Every file of
//! the window therefore stays short enough to be read in one go.

use super::*;
use crate::app::{library_drag, library_scroll, typing};

pub(crate) mod library;
mod settings;
mod shortcuts;
mod studio;

/// Answer a message.
pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::SelectPanel(panel) => {
            // The preview belongs to the panel it was started in: a
            // panel that is left silences the cue bus (LIB-010).
            state.dj.stop_preview();

            // A drag that is not finished belongs to the panel as well.
            library_drag::cancel(state);

            // The reference of the shortcuts closes back to the panel
            // the DJ came from.
            if panel.is_shortcuts() {
                super::shortcuts::open(state);
            } else {
                state.panel = panel;
                // The reference is left: a binding waits for no key.
                state.shortcuts_rebind = None;
            }

            // A panel that is changed gives the keyboard back to the
            // studio.
            typing::end(state);
            Task::none()
        }
        Message::ToggleShortcuts => shortcuts::toggle(state),
        Message::ShortcutsSearchChanged(text) => shortcuts::set_search(state, text),
        Message::ClearShortcutsSearch => shortcuts::clear_search(state),
        Message::ShortcutsFilterChanged(filter) => shortcuts::set_filter(state, filter),
        Message::ShortcutsConflictSwap => shortcuts::resolve_conflict_swap(state),
        Message::ShortcutsConflictTake => shortcuts::resolve_conflict_take(state),
        Message::ShortcutsConflictCancel => shortcuts::cancel_conflict(state),
        Message::ShortcutsRebindRequested(intent) => shortcuts::arm_rebind(state, intent),
        Message::ShortcutsRebindCancelled => shortcuts::cancel_rebind(state),
        Message::RevertShortcut(intent) => shortcuts::revert(state, intent),
        Message::ResetShortcuts => shortcuts::reset(state),
        Message::KeyPressed(key, modifiers) => shortcuts::key_pressed(state, key, modifiers),
        Message::Hotkey(intent) => shortcuts::hotkey(state, intent),
        Message::FilterChanged(text) => library::set_filter(state, text),
        Message::ClearSearch => library::clear_search(state),
        Message::ToggleHarmonicFilter => library::toggle_harmonic_filter(state),
        Message::ToggleFocusedKeyFilter => library::toggle_focused_key_filter(state),
        Message::SelectSmartCrate(id) => library::select_smart_crate(state, id),
        Message::SelectAllTracks => library::select_all_tracks(state),
        Message::SaveSmartCrate => library::save_smart_crate(state),
        Message::DeleteSmartCrate(id) => library::delete_smart_crate(state, id),
        Message::SmartCratesLoaded(Ok(crates)) => library::take_smart_crates(state, crates),
        Message::SmartCratesLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::BpmMinChanged(text) => library::set_bpm_min(state, text),
        Message::BpmMaxChanged(text) => library::set_bpm_max(state, text),
        Message::ManualCrateNameChanged(text) => library::set_manual_crate_name(state, text),
        Message::CreateManualCrate => library::create_manual_crate(state),
        Message::SelectManualCrate(id) => library::select_manual_crate(state, id),
        Message::DeleteManualCrate(id) => library::delete_manual_crate(state, id),
        Message::AddTrackToManualCrate(track) => library::add_track(state, track),
        Message::RemoveTrackFromManualCrate(track) => library::remove_track(state, track),
        Message::ManualCrateCreated(Ok(crates)) => library::take_created_crates(state, crates),
        Message::ManualCrateCreated(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::ManualCratesLoaded(Ok(crates)) => library::take_manual_crates(state, crates),
        Message::ManualCratesLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::ManualCrateMembersLoaded(Ok((crate_id, members))) => {
            library::take_crate_members(state, crate_id, members)
        }
        Message::ManualCrateMembersLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::SortBy(key) => library::set_sort(state, key),
        Message::ReloadLibrary => library::reload_library(state),
        Message::TracksLoaded(Ok(loaded)) => library::take_tracks(state, loaded),
        Message::TracksLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::ScanMusicFolder => library::scan_music_folder(state),
        Message::ChooseMusicFolder => library::choose_music_folder(state),
        Message::MusicFolderChosen(answer) => library::music_folder_chosen(state, answer),
        Message::RemoveMusicFolder(path) => library::remove_music_folder(state, path),
        Message::CleanOrphanTracks => library::clean_orphan_tracks(state),
        Message::OrphanTracksCleaned(Ok(report)) => library::orphan_tracks_cleaned(state, report),
        Message::OrphanTracksCleaned(Err(error)) => {
            state.busy = false;
            state.last_error = Some(error);
            Task::none()
        }
        Message::ScanFinished(Ok(report)) => library::scan_finished(state, report),
        Message::ScanFinished(Err(error)) => {
            state.busy = false;
            state.last_error = Some(error);
            Task::none()
        }
        Message::MusicRootChanged(text) => settings::set_music_root(state, text),
        Message::AudioSampleRate(rate) => settings::set_sample_rate(state, rate),
        Message::AudioBufferSize(size) => settings::set_buffer_size(state, size),
        Message::AudioPresetSelected(preset) => settings::set_latency_preset(state, preset),
        Message::RefreshOutputDevices => settings::refresh_output_devices(state),
        Message::OutputDeviceSelected(device) => settings::set_output_device(state, device),
        Message::CueDeviceSelected(device) => settings::set_cue_device(state, device),
        Message::SaveSettings => settings::save_settings(state),
        Message::SettingsSaved(Ok(saved)) => settings::settings_saved(state, *saved),
        Message::SettingsSaved(Err(error)) => settings::settings_failed(state, error),
        Message::ApplyAudioSettings => settings::apply_audio_settings(state),
        Message::MeterFloorSelected(value) => settings::set_meter_floor(state, value),
        Message::LimiterThresholdSelected(value) => settings::set_limiter_threshold(state, value),
        Message::PeakHoldSelected(value) => settings::set_peak_hold(state, value),
        Message::ClipLatchSelected(value) => settings::set_clip_latch(state, value),
        Message::VinylBrakeDurationSelected(milliseconds) => {
            settings::set_vinyl_brake_duration(state, milliseconds)
        }
        Message::JogBendPresetSelected(preset) => settings::set_jog_bend_preset(state, preset),
        Message::ExportDiagnosticDump => settings::export_diagnostic_dump(state),
        Message::DiagnosticDumpExported(Ok(path)) => settings::diagnostic_dump_written(state, path),
        Message::DiagnosticDumpExported(Err(error)) => {
            settings::diagnostic_dump_failed(state, error)
        }
        Message::McpAccessSelected(access) => settings::set_mcp_access(state, access),
        Message::AutoGainChanged(change) => settings::set_auto_gain(state, *change),
        Message::ExportMcpAuditLog => settings::export_mcp_audit_log(state),
        Message::HoverTrackEntered(track) => {
            library::hover_track_entered(state, track);
            Task::none()
        }
        Message::HoverTrackLeft(track) => {
            library::hover_track_left(state, track);
            Task::none()
        }
        Message::AnalysePending => settings::analyse_pending(state),
        Message::RefreshCacheStats => settings::refresh_cache_stats(state),
        Message::RequestClearWaveformCache => settings::request_clear_waveform_cache(state),
        Message::CancelClearWaveformCache => settings::cancel_clear_waveform_cache(state),
        Message::ConfirmClearWaveformCache => settings::confirm_clear_waveform_cache(state),
        Message::RequestClearStemCache => settings::request_clear_stem_cache(state),
        Message::CancelClearStemCache => settings::cancel_clear_stem_cache(state),
        Message::ConfirmClearStemCache => settings::confirm_clear_stem_cache(state),
        Message::AnalysisFinished {
            track_id,
            path,
            result,
        } => analysis::finish_analysis(state, track_id, path, result),
        Message::Dj(message) => studio::handle_dj(state, message),
        Message::Midi(command) => studio::handle_midi_command(state, command),
        Message::MidiMapping(action) => studio::handle_midi_mapping(state, *action),
        Message::MidiChannelReady(sender) => studio::midi_channel_ready(state, sender),
        Message::MidiUpdate(update) => studio::handle_midi_update(state, update),
        Message::DownloadStemsModel => settings::download_stems_model(state),
        Message::StemsModelChannelReady(sender) => {
            settings::stems_model_channel_ready(state, sender)
        }
        Message::StemsModelUpdate(update) => match update {
            StemsModelUpdate::Progress(progress) => settings::stems_model_progress(state, progress),
        },
        Message::StemsModelDownloadFinished(outcome) => {
            settings::stems_model_finished(state, outcome)
        }
        Message::FileDropped(path) => studio::file_dropped(state, path),
        Message::FileHovered(path) => studio::file_hovered(state, path),
        Message::FilesHoveredLeft => studio::files_hovered_left(state),
        Message::PreviewTrack { track_id, path } => {
            library::preview_track(state, track_id, path);
            Task::none()
        }
        Message::DragTrackStarted(track) => {
            library::drag_track_started(state, track);
            Task::none()
        }
        Message::DragTrackReleased => match library::drag_track_released(state) {
            Some((track, crate_id)) => manual_crates::add_track_to_crate(state, crate_id, track),
            None => Task::none(),
        },
        Message::CrateDropTargetEntered(crate_id) => {
            library::crate_drop_target_entered(state, crate_id);
            Task::none()
        }
        Message::CrateDropTargetLeft(crate_id) => {
            library::crate_drop_target_left(state, crate_id);
            Task::none()
        }
        Message::WindowClosed => studio::window_closed(state),
        Message::ToggleDeckDrawer { deck, drawer } => {
            studio::toggle_deck_drawer(state, deck, drawer)
        }
        Message::ToggleStudioDrawer(drawer) => studio::toggle_studio_drawer(state, drawer),
        Message::ToggleQuickLibraryExpanded => studio::toggle_quick_library_expanded(state),
        Message::MousePressed => studio::mouse_pressed(state),
        Message::MouseReleased => {
            // The mouse button was let go of: the gesture of the mouse
            // is over (see `app/typing.rs`).
            typing::mouse_released(state);
            Task::none()
        }
        Message::TrackRowClicked(track) => library::track_row_clicked(state, track),
        Message::TextFieldClicked(field) => {
            // The DJ clicked into a text field: the field takes the
            // keyboard of the DJ from now on, even before the first
            // character is typed (see `app/typing.rs`).
            typing::field_clicked(state, field);
            Task::none()
        }
        Message::TrackListViewport(list, viewport) => {
            // A list of tracks reported its size: the shell needs it to
            // know where the list has to scroll to when the keyboard
            // moves the selection (see `app/library_scroll.rs`).
            library_scroll::take_viewport(state, list, viewport);
            Task::none()
        }
    }
}
