// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/update.rs — the answer to a message of the window.
//!
//! Every message of the window is answered here.  The function lives in
//! its own file, so that the state module of the window stays readable
//! in one go.

use super::*;
use crate::dj::BackgroundMessage;
use phairdj_core::config::keymap::Intent;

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
                shortcuts::open(state);
            } else {
                state.panel = panel;
                // The reference is left: the keyboard belongs to the DJ
                // again and a binding waits for no key.
                state.shortcuts_search_focused = false;
                state.shortcuts_rebind = None;
            }

            Task::none()
        }
        Message::ToggleShortcuts => {
            shortcuts::toggle(state);
            Task::none()
        }
        Message::ShortcutsSearchChanged(text) => {
            shortcuts::set_search(state, text);
            Task::none()
        }
        Message::ClearShortcutsSearch => {
            shortcuts::clear_search(state);
            Task::none()
        }
        Message::ShortcutsRebindRequested(intent) => {
            shortcuts::arm_rebind(state, intent);
            Task::none()
        }
        Message::ShortcutsRebindCancelled => {
            shortcuts::cancel_rebind(state);
            Task::none()
        }
        Message::ShortcutsFilterChanged(filter) => {
            shortcuts::set_filter(state, filter);
            Task::none()
        }
        Message::ShortcutsConflictSwap => {
            shortcuts::resolve_conflict_swap(state);
            Task::none()
        }
        Message::ShortcutsConflictTake => {
            shortcuts::resolve_conflict_take(state);
            Task::none()
        }
        Message::ShortcutsConflictCancel => {
            shortcuts::cancel_conflict(state);
            Task::none()
        }
        Message::RevertShortcut(intent) => {
            shortcuts::revert(state, intent);
            Task::none()
        }
        Message::ResetShortcuts => {
            shortcuts::reset(state);
            Task::none()
        }
        Message::KeyPressed(key, modifiers) => {
            // A binding that waits for a new key takes the key first:
            // the key the DJ presses becomes the key of the action.
            // A key that waits for the decision of the DJ takes it as
            // well: the question stands in the way of the studio.
            if state.shortcuts_rebind.is_some() || state.pending_shortcut_conflict.is_some() {
                shortcuts::capture_rebind(state, key, modifiers);
                return Task::none();
            }

            // The keyboard belongs to the search field of the
            // reference: the keys are the DJ's and not the studio's.
            if state.shortcuts_search_focused {
                return Task::none();
            }

            // The map of the window decides what the key means.  It is
            // the live map: a key the DJ has just rebound is in force
            // at once.
            match state.keymap.resolve(key, modifiers) {
                Some(intent) => update(state, Message::Hotkey(intent)),
                None => Task::none(),
            }
        }
        Message::FilterChanged(text) => {
            state.set_filter(text);
            Task::none()
        }
        Message::ClearSearch => library_filter::clear_search(state),
        Message::ToggleHarmonicFilter => library_filter::toggle_harmonic_filter(state),
        Message::ToggleFocusedKeyFilter => library_filter::toggle_focused_key_filter(state),
        Message::SelectSmartCrate(id) => smart_crates::select(state, id),
        Message::SelectAllTracks => library_filter::select_all_tracks(state),
        Message::SaveSmartCrate => smart_crates::save(state),
        Message::DeleteSmartCrate(id) => smart_crates::delete(state, id),
        Message::SmartCratesLoaded(Ok(crates)) => {
            smart_crates::take_crates(state, crates);
            Task::none()
        }
        Message::SmartCratesLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::BpmMinChanged(text) => {
            smart_crates::set_bpm_min(state, text);
            Task::none()
        }
        Message::BpmMaxChanged(text) => {
            smart_crates::set_bpm_max(state, text);
            Task::none()
        }
        Message::ManualCrateNameChanged(text) => {
            manual_crates::set_name(state, text);
            Task::none()
        }
        Message::CreateManualCrate => manual_crates::create(state),
        Message::SelectManualCrate(id) => manual_crates::select(state, id),
        Message::DeleteManualCrate(id) => manual_crates::delete(state, id),
        Message::AddTrackToManualCrate(track) => manual_crates::add_track(state, track),
        Message::RemoveTrackFromManualCrate(track) => manual_crates::remove_track(state, track),
        Message::ManualCrateCreated(Ok(crates)) => {
            manual_crates::take_created_crates(state, crates);
            Task::none()
        }
        Message::ManualCrateCreated(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::ManualCratesLoaded(Ok(crates)) => {
            manual_crates::take_crates(state, crates);
            Task::none()
        }
        Message::ManualCratesLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::ManualCrateMembersLoaded(Ok((crate_id, members))) => {
            manual_crates::take_members(state, crate_id, members);
            Task::none()
        }
        Message::ManualCrateMembersLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::SortBy(key) => {
            state.set_sort(key);
            Task::none()
        }
        Message::ReloadLibrary => {
            let path = state.library_path.clone();
            let crates_path = path.clone();
            let manual_path = path.clone();
            Task::batch([
                Task::perform(async move { load_tracks(&path) }, Message::TracksLoaded),
                // The crates are read again: a library that was created
                // by the scan carries the shipped crates from now on.
                Task::perform(
                    async move { crate::app::io::load_smart_crates(&crates_path) },
                    Message::SmartCratesLoaded,
                ),
                // The manual crates belong to the user and are read from
                // the same database.
                Task::perform(
                    async move { crate::app::io::load_manual_crates(&manual_path) },
                    Message::ManualCratesLoaded,
                ),
            ])
        }
        Message::TracksLoaded(Ok(loaded)) => {
            state.tracks = loaded.tracks;
            state.track_count = loaded.count;
            state.recompute_visible();
            Task::none()
        }
        Message::TracksLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::ScanMusicFolder => {
            let root = state.music_root.clone();
            if !root.exists() {
                state.last_error = Some(format!(
                    "The music folder {} does not exist.",
                    root.display()
                ));
                return Task::none();
            }
            let options = state.scan_options();
            let path = state.library_path.clone();
            state.busy = true;
            Task::perform(
                async move { scan_music_folder(&path, &root, &options) },
                Message::ScanFinished,
            )
        }
        Message::ScanFinished(Ok(report)) => {
            state.busy = false;
            state.last_scan_at_ms = Some(model::now_unix_ms());
            state.last_scan_summary = Some(model::scan_summary(&report));
            state.last_scan_failures = model::scan_failure_lines(&report);
            state.last_error = if report.has_failures() {
                Some(format!(
                    "{} file(s) could not be imported.",
                    report.failed.len()
                ))
            } else {
                None
            };
            let path = state.library_path.clone();
            Task::perform(async move { load_tracks(&path) }, Message::TracksLoaded)
        }
        Message::ScanFinished(Err(error)) => {
            state.busy = false;
            state.last_error = Some(error);
            Task::none()
        }
        Message::MusicRootChanged(text) => {
            state.music_root_input = text;
            Task::none()
        }
        Message::AudioSampleRate(rate) => {
            state.settings.audio.sample_rate = rate;
            Task::none()
        }
        Message::AudioBufferSize(size) => {
            state.settings.audio.buffer_size = size;
            Task::none()
        }
        Message::AudioPresetSelected(preset) => {
            audio_devices::apply_latency_preset(state, preset);
            Task::none()
        }
        Message::RefreshOutputDevices => {
            audio_devices::refresh_output_devices(state);
            Task::none()
        }
        Message::OutputDeviceSelected(device) => {
            audio_devices::select_output_device(state, device);
            Task::none()
        }
        Message::CueDeviceSelected(device) => {
            audio_devices::select_cue_device(state, device);
            Task::none()
        }
        Message::SaveSettings => {
            let mut settings = state.settings.clone();
            settings.library.music_root = state.music_root_input.trim().to_string();
            let path = state.settings_path.clone();
            Task::perform(
                async move {
                    save_settings(&settings, &path)?;
                    Ok(Box::new(settings))
                },
                Message::SettingsSaved,
            )
        }
        Message::SettingsSaved(Ok(settings)) => {
            settings_apply::apply_saved_settings(state, *settings);
            Task::none()
        }
        Message::SettingsSaved(Err(error)) => {
            state.settings_notice = Some(format!("The settings were not saved: {error}"));
            state.last_error = Some(error);
            Task::none()
        }
        Message::ApplyAudioSettings => {
            settings_apply::apply_audio_settings(state);
            Task::none()
        }
        Message::MeterFloorSelected(value) => {
            settings_apply::apply_meter_change(state, settings_apply::MeterChange::Floor(value));
            Task::none()
        }
        Message::LimiterThresholdSelected(value) => {
            settings_apply::apply_meter_change(
                state,
                settings_apply::MeterChange::LimiterThreshold(value),
            );
            Task::none()
        }
        Message::PeakHoldSelected(value) => {
            settings_apply::apply_meter_change(state, settings_apply::MeterChange::PeakHold(value));
            Task::none()
        }
        Message::ClipLatchSelected(value) => {
            settings_apply::apply_meter_change(
                state,
                settings_apply::MeterChange::ClipLatch(value),
            );
            Task::none()
        }
        Message::VinylBrakeDurationSelected(milliseconds) => {
            settings_apply::apply_platter_change(
                state,
                settings_apply::PlatterChange::VinylBrakeDuration(milliseconds),
            );
            Task::none()
        }
        Message::JogBendPresetSelected(preset) => {
            settings_apply::apply_platter_change(
                state,
                settings_apply::PlatterChange::JogBendRange(preset),
            );
            Task::none()
        }
        Message::ExportDiagnosticDump => {
            let report = diagnostic_report(state);
            // The telemetry is read now and not later: the report has to
            // show the state of the engine at the moment the user asked
            // for it.
            let telemetry = state.dj.engine_telemetry_rows();
            let target = state.cache_root.join("diagnostics");
            Task::perform(
                async move { write_diagnostic_dump(&report, &telemetry, &target) },
                Message::DiagnosticDumpExported,
            )
        }
        Message::DiagnosticDumpExported(Ok(path)) => {
            state.dump_path = Some(path.clone());
            state.settings_notice = Some(format!(
                "The diagnostic report was written to {}.",
                path.display()
            ));
            state.last_error = None;
            Task::none()
        }
        Message::DiagnosticDumpExported(Err(error)) => {
            state.dump_path = None;
            state.settings_notice = Some(format!("The diagnostic report was not written: {error}"));
            state.last_error = Some(error);
            Task::none()
        }
        Message::HoverTrackEntered(track) => {
            state.hovered_track = Some(track);
            Task::none()
        }
        Message::AnalysePending => analysis::start_pending_analysis(state),
        Message::RefreshCacheStats => cache::refresh_stats(state),
        Message::RequestClearWaveformCache => cache::request_clear(state),
        Message::CancelClearWaveformCache => cache::cancel_clear(state),
        Message::ConfirmClearWaveformCache => cache::clear_waveform_cache(state),
        Message::RequestClearStemCache => cache::request_clear_stems(state),
        Message::CancelClearStemCache => cache::cancel_clear_stems(state),
        Message::ConfirmClearStemCache => cache::clear_stems_cache(state),
        Message::AnalysisFinished {
            track_id,
            path,
            result,
        } => analysis::finish_analysis(state, track_id, path, result),
        Message::Dj(message) => {
            // A change of the software arms the takeover of the control
            // it moved: the hardware has to reach the new value of the
            // software before it drives the parameter again.
            for target in crate::midi::takeover_targets_for(&message) {
                state.midi.arm(target);
            }

            // The studio owns its own logic; the window only carries the
            // message on.
            let outcome = match &message {
                DjMessage::Background(BackgroundMessage::AnalysisReady {
                    track_id,
                    result,
                    key,
                    ..
                }) => Some((*track_id, result.clone(), key.clone())),
                _ => None,
            };

            // The curve of the crossfader is a setting of the user: it is
            // written into the settings file, so the next start of
            // PhairDJ mixes with the same curve (MIXER-003).
            let curve = match &message {
                DjMessage::SetCrossfaderCurve(curve) => Some(*curve),
                _ => None,
            };
            let curve_before = state.dj.crossfader_curve();

            // The mode of the time readout of a deck is a setting of the
            // user as well: the deck the DJ switched is remembered, so
            // the next start of PhairDJ begins in the mode the DJ chose.
            let toggled_deck = match &message {
                DjMessage::ToggleTimeDisplay { deck } => Some(*deck),
                _ => None,
            };
            let mode_before = toggled_deck.and_then(|deck| {
                (deck < crate::dj::DECK_COUNT as u32)
                    .then(|| state.dj.deck(deck).time_remaining_mode)
            });

            // The zoom of the phase strip is a setting of the user as
            // well: the strip starts in the level the DJ chose last.
            let zoom_before = state.dj.phase_zoom_factor();

            // The controls of the mixer are settings of the user as
            // well: the studio starts with the mixer the DJ left.
            let mixer_before = state.dj.mixer_session();

            // A fader that moved waits before the file of the user is
            // written; a switch that was thrown is written right away.
            let mixer_edit = mixer_session::classify_edit(&message);

            // The tick of the studio is the heartbeat of the window: it
            // is the moment a fader that rested is written.
            let is_tick = matches!(message, DjMessage::Tick);

            let task = crate::dj::update(&mut state.dj, message).map(Message::Dj);

            // The agent bridge: the studio carries out the actions of
            // the agent itself, so the engine and the interface never
            // disagree.  The view of the studio is published for the
            // next call of an agent.
            let agent = state.mcp.apply_actions(&mut state.dj).map(Message::Dj);
            state.mcp.publish_view(&state.dj);

            // The agent may change the curve of the crossfader as well:
            // the curve is a setting of the user, so that change is
            // written into the settings file too (MIXER-003).
            let curve = curve.or_else(|| {
                let current = state.dj.crossfader_curve();
                (current != curve_before).then_some(current)
            });

            // The tempo and the key of an analysed track belong into the
            // list, not only onto the deck.
            if let Some((track_id, result, key)) = outcome {
                analysis::apply_deck_analysis(state, track_id, result, key);
            }

            let saved = match curve {
                Some(curve) => crossfader::persist_curve(state, curve),
                None => Task::none(),
            };

            // The mode the DJ chose for the time readout is remembered:
            // the settings of the user carry it, so the next start of
            // PhairDJ shows the time the DJ mixed by.
            let mode = toggled_deck
                .filter(|deck| *deck < crate::dj::DECK_COUNT as u32)
                .map(|deck| state.dj.deck(deck).time_remaining_mode)
                .filter(|mode| Some(*mode) != mode_before);

            // The fader that waited for the window of the studio is
            // written now.
            let flushed = match is_tick {
                true => mixer_session::flush_due(state, std::time::Instant::now())
                    .unwrap_or_else(Task::none),
                false => Task::none(),
            };

            let saved = Task::batch([
                saved,
                match mode {
                    Some(remaining) => time_display::persist_time_mode(state, remaining),
                    None => Task::none(),
                },
                phase_zoom::persist_changed_zoom(state, zoom_before),
                mixer_session::persist_mixer_edit(state, mixer_before, mixer_edit),
                flushed,
            ]);

            // The match of the studio follows the focus: a change of the
            // focus moves the key the filter measures against, so the
            // list has to be filtered again.
            if state.focused_key_filter {
                state.recompute_visible();
            }

            Task::batch([task, agent, saved])
        }
        Message::Hotkey(intent) => {
            // The reference of the shortcuts is a panel of the window:
            // the window answers this intent itself.
            if intent == Intent::ToggleShortcutsHelp {
                shortcuts::toggle(state);
                return Task::none();
            }

            // A shortcut is only a shortcut of the studio; the window
            // forwards it and forgets about it.  The intent of the key
            // map names the message of the studio.
            let Some(message) = crate::app::keymap::intent_message(intent) else {
                return Task::none();
            };
            // The zoom of the phase strip is a setting of the user: a
            // shortcut that zooms the strip is remembered as well.
            let zoom_before = state.dj.phase_zoom_factor();

            // The controls of the mixer are settings of the user as
            // well: a shortcut that splits the cue is remembered.
            let mixer_before = state.dj.mixer_session();
            let mixer_edit = mixer_session::classify_edit(&message);

            let task = crate::dj::update(&mut state.dj, message).map(Message::Dj);
            let saved = Task::batch([
                phase_zoom::persist_changed_zoom(state, zoom_before),
                mixer_session::persist_mixer_edit(state, mixer_before, mixer_edit),
            ]);

            Task::batch([task, saved])
        }
        Message::McpAccessSelected(access) => mcp::handle_access_selected(state, access),
        Message::AutoGainChanged(change) => {
            auto_gain::handle(state, *change);
            Task::none()
        }
        Message::ExportMcpAuditLog => mcp::handle_export_audit_log(state),
        Message::HoverTrackLeft(track) => {
            // The row is only cleared when it is still the hovered one:
            // moving up the list enters the next row before it leaves
            // the previous one.
            if state.hovered_track == Some(track) {
                state.hovered_track = None;
            }
            Task::none()
        }
        Message::Midi(command) => midi::handle_command(state, command),
        Message::MidiMapping(action) => midi::handle_mapping(state, *action),
        Message::MidiChannelReady(sender) => {
            state.midi.attach(sender);
            Task::none()
        }
        Message::MidiUpdate(update) => midi::handle_update(state, update),
        Message::DownloadStemsModel => {
            // The download starts only here, on an explicit action of
            // the user.  A separation never fetches the weights.
            state.stems_model_downloading = true;
            state.stems_model_progress = 0.0;
            state.stems_model_notice =
                Some("The separation model is being downloaded (about 290 MB).".to_string());
            stems_model::start_download(state)
        }
        Message::StemsModelChannelReady(sender) => {
            stems_model::attach_sender(state, sender);
            Task::none()
        }
        Message::StemsModelUpdate(update) => {
            match update {
                StemsModelUpdate::Progress(progress) => {
                    state.stems_model_progress = progress;
                }
            }
            Task::none()
        }
        Message::StemsModelDownloadFinished(outcome) => {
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
        Message::FileDropped(path) => drop::handle_drop(state, path),
        Message::FileHovered(path) => drop::handle_file_hovered(state, path),
        Message::FilesHoveredLeft => drop::handle_files_hovered_left(state),
        Message::PreviewTrack { track_id, path } => {
            // The studio owns the preview: the button starts it, and the
            // button of the track that runs stops it again.
            state.dj.toggle_preview(track_id, path);
            Task::none()
        }
        Message::DragTrackStarted(track) => {
            library_drag::start(state, track);
            Task::none()
        }
        Message::DragTrackReleased => match library_drag::release(state) {
            Some((track, crate_id)) => manual_crates::add_track_to_crate(state, crate_id, track),
            None => Task::none(),
        },
        Message::CrateDropTargetEntered(crate_id) => {
            library_drag::enter_crate(state, crate_id);
            Task::none()
        }
        Message::CrateDropTargetLeft(crate_id) => {
            library_drag::leave_crate(state, crate_id);
            Task::none()
        }
        Message::WindowClosed => {
            // The window is closed: the controls of the mixer that still
            // wait are written right away, so the mixer the DJ left is the
            // mixer the next start begins with (MIXER-011).
            //
            // The write of the state of the window (`impl Drop`) stays the
            // fallback for the paths that end the process without a
            // message; the write here is the one that is known.
            if mixer_session::flush_if_dirty(state) {
                tracing::debug!("the controls of the mixer were written when the window closed");
            }
            Task::none()
        }
        Message::ToggleDeckDrawer { deck, drawer } => {
            // The drawer opens and closes with the same click: a drawer
            // that stands open is closed again, and a drawer that stands
            // closed takes the place of the one that stood open.
            if let Some(open) = state.deck_drawer.get_mut(deck) {
                *open = if *open == Some(drawer) {
                    None
                } else {
                    Some(drawer)
                };
            }
            Task::none()
        }
        Message::ToggleStudioDrawer(drawer) => {
            state.studio_drawer = if state.studio_drawer == Some(drawer) {
                None
            } else {
                Some(drawer)
            };
            Task::none()
        }
    }
}
