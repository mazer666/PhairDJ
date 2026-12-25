// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/update.rs — the answer to a message of the studio.
//!
//! Every message of the studio is answered here.  The function lives in
//! its own file, so that the state module of the studio stays readable
//! in one go.

use super::auto_gain;
use super::background_messages::BackgroundMessage;
use super::beatgrid_edit;
use super::platter_control;
use super::sampler;
use super::stems;
use super::*;

/// Answer a message of the studio.
pub fn update(state: &mut DjState, message: DjMessage) -> Task<DjMessage> {
    match message {
        DjMessage::LoadTrack { deck, track } => {
            // A track that is loaded onto a deck stops the preview: the
            // headphones belong to the deck now (LIB-010).
            state.stop_preview();
            state.load_track(deck, track)
        }
        DjMessage::Background(answer) => {
            apply_background_answer(state, answer);
            Task::none()
        }
        DjMessage::HalveBpm { deck } => {
            beatgrid::halve_bpm(state, deck);
            Task::none()
        }
        DjMessage::DoubleBpm { deck } => {
            beatgrid::double_bpm(state, deck);
            Task::none()
        }
        DjMessage::SetDownbeat(deck) => {
            beatgrid_edit::set_downbeat(state, deck);
            Task::none()
        }
        DjMessage::ShiftBeatgrid { deck, delta_ms } => {
            beatgrid_edit::shift_beatgrid(state, deck, delta_ms);
            Task::none()
        }
        DjMessage::TapBpm(deck) => {
            tap::tap_bpm(state, deck);
            Task::none()
        }
        DjMessage::TogglePlay { deck } => {
            state.toggle_play(deck);
            Task::none()
        }
        DjMessage::CloneDeckToOther(source) => state.clone_deck_to_other(source),
        DjMessage::ResetPlayedHistory => {
            state.reset_played_tracks();
            Task::none()
        }
        DjMessage::Seek { deck, frame } => {
            state.seek(deck, frame);
            Task::none()
        }
        DjMessage::SetTempo { deck, ratio } => {
            state.set_tempo(deck, ratio);
            Task::none()
        }
        DjMessage::SetJogBend { deck, bend_ratio } => {
            platter_control::apply_jog_bend(state, deck, bend_ratio);
            Task::none()
        }
        DjMessage::VinylBrake(deck) => {
            platter_control::apply_vinyl_brake(state, deck);
            Task::none()
        }
        DjMessage::NudgeTempo { deck, delta } => {
            state.nudge_tempo(deck, delta);
            Task::none()
        }
        DjMessage::CyclePitchRange { deck } => {
            state.cycle_pitch_range(deck);
            Task::none()
        }
        DjMessage::SetFader { deck, value } => {
            state.set_fader(deck, value);
            Task::none()
        }
        DjMessage::SetTrim { deck, value } => {
            state.set_trim(deck, value);
            Task::none()
        }
        DjMessage::ResetDeckTrim(index) => {
            state.reset_trim(index);
            Task::none()
        }
        DjMessage::AutoGainTrim(deck) => {
            auto_gain::handle_match(state, deck);
            Task::none()
        }
        DjMessage::SetEq { deck, band, gain } => {
            state.set_eq(deck, band, gain);
            Task::none()
        }
        DjMessage::ToggleEqKill { deck, band } => {
            state.toggle_eq_kill(deck, band);
            Task::none()
        }
        DjMessage::SetFilter { deck, value } => {
            state.set_filter(deck, value);
            Task::none()
        }
        DjMessage::SetFilterResonance { deck, resonance } => {
            state.set_filter_resonance(deck, resonance);
            Task::none()
        }
        DjMessage::SetCue { deck } => {
            state.set_cue(deck);
            Task::none()
        }
        DjMessage::JumpToCue { deck } => {
            state.jump_to_cue(deck);
            Task::none()
        }
        DjMessage::HotCuePad { deck, slot } => {
            state.press_hot_cue_pad(deck, slot);
            Task::none()
        }
        DjMessage::ClearHotCue { deck, slot } => {
            state.clear_hot_cue(deck, slot);
            Task::none()
        }
        DjMessage::SetHotCueLabel { deck, slot, label } => {
            state.set_hot_cue_label(deck, slot, label);
            Task::none()
        }
        DjMessage::EditHotCueLabel { deck, slot } => {
            state.edit_hot_cue_label(deck, slot);
            Task::none()
        }
        DjMessage::HotCueLabelChanged { deck, text } => {
            state.change_hot_cue_label(deck, text);
            Task::none()
        }
        DjMessage::CycleHotCueColor { deck, slot } => {
            state.cycle_hot_cue_color(deck, slot);
            Task::none()
        }
        DjMessage::ToggleLoop { deck } => {
            state.toggle_loop(deck);
            Task::none()
        }
        DjMessage::SetLoopBeats { deck, beats } => {
            state.set_loop_beats(deck, beats);
            Task::none()
        }
        DjMessage::ToggleSlip { deck } => {
            state.toggle_slip(deck);
            Task::none()
        }
        DjMessage::ToggleQuantize { deck } => {
            state.toggle_quantize(deck);
            Task::none()
        }
        DjMessage::ToggleBeatRoll { deck, beats } => {
            state.toggle_beat_roll(deck, beats);
            Task::none()
        }
        DjMessage::ToggleTimeDisplay { deck } => {
            state.toggle_time_display(deck);
            Task::none()
        }
        DjMessage::SetStemGain { deck, stem, gain } => {
            state.set_stem_gain(deck, stem, gain);
            Task::none()
        }
        DjMessage::ToggleStemMute { deck, stem } => {
            state.toggle_stem_mute(deck, stem);
            Task::none()
        }
        DjMessage::SetMixerMode { deck, mode } => {
            state.set_mixer_mode(deck, mode);
            Task::none()
        }
        DjMessage::SeparateStems(index) => state.separate_stems(index),
        DjMessage::SetCrossfader { value } => {
            state.set_crossfader(value);
            Task::none()
        }
        DjMessage::SetCrossfaderCurve(curve) => {
            state.set_crossfader_curve(curve);
            Task::none()
        }
        DjMessage::SetMasterGain { value } => {
            state.set_master_gain(value);
            Task::none()
        }
        DjMessage::TogglePanicMute => {
            state.toggle_panic_mute();
            Task::none()
        }
        DjMessage::ResetClipLatch => {
            state.reset_clip_latch();
            Task::none()
        }
        DjMessage::ResetDeckClipLatch(deck) => {
            state.reset_deck_clip_latch(deck);
            Task::none()
        }
        DjMessage::ToggleDeckCue(index) => {
            state.toggle_deck_cue(index);
            Task::none()
        }
        DjMessage::ToggleKeyLock(index) => {
            state.toggle_key_lock(index);
            Task::none()
        }
        DjMessage::SetCueMix(value) => {
            state.set_cue_mix(value);
            Task::none()
        }
        DjMessage::SetCueGain(value) => {
            state.set_cue_gain(value);
            Task::none()
        }
        DjMessage::ToggleCueSplit => {
            state.toggle_cue_split();
            Task::none()
        }
        DjMessage::SetFxEchoWet { deck, value } => {
            state.set_fx_echo_wet(deck, value);
            Task::none()
        }
        DjMessage::SetFxEchoFeedback { deck, value } => {
            state.set_fx_echo_feedback(deck, value);
            Task::none()
        }
        DjMessage::SetFxEchoDivision { deck, division } => {
            state.set_fx_echo_division(deck, division);
            Task::none()
        }
        DjMessage::SetFxReverbWet { deck, value } => {
            state.set_fx_reverb_wet(deck, value);
            Task::none()
        }
        DjMessage::SetFxReverbDecay { deck, value } => {
            state.set_fx_reverb_decay(deck, value);
            Task::none()
        }
        DjMessage::SetFxParameter {
            deck,
            parameter,
            value,
        } => {
            state.set_fx_parameter(deck, parameter, value);
            Task::none()
        }
        DjMessage::SelectFxSlot { deck, slot } => {
            state.select_fx_slot(deck, slot);
            Task::none()
        }
        DjMessage::SetFxMix { deck, value } => {
            state.set_fx_mix(deck, value);
            Task::none()
        }
        DjMessage::ClearDeckFx { deck } => {
            state.clear_fx(deck);
            Task::none()
        }
        DjMessage::ToggleFxPanel { deck } => {
            state.toggle_fx_panel(deck);
            Task::none()
        }
        DjMessage::SyncDeck(index) => {
            state.sync_deck(index);
            Task::none()
        }
        DjMessage::JumpToPhrase { deck, phrase } => {
            phrases::jump_to_phrase(state, deck, phrase);
            Task::none()
        }
        DjMessage::JumpToNextDrop { deck } => {
            phrases::jump_to_next_drop(state, deck);
            Task::none()
        }
        DjMessage::PhraseJump { deck, bars } => {
            phrases::phrase_jump(state, deck, bars);
            Task::none()
        }
        DjMessage::BeatJump { deck, beats } => {
            beatgrid::beat_jump(state, deck, beats);
            Task::none()
        }
        DjMessage::ResetTempo(index) => {
            state.reset_tempo(index);
            Task::none()
        }
        DjMessage::ResetFilter(index) => {
            state.reset_filter(index);
            Task::none()
        }
        DjMessage::ResetFilterResonance(index) => {
            state.reset_filter_resonance(index);
            Task::none()
        }
        DjMessage::ResetDeckEq(index) => {
            state.reset_deck_eq(index);
            Task::none()
        }
        DjMessage::ResetCrossfader => {
            state.reset_crossfader();
            Task::none()
        }
        DjMessage::StartMacroRecord
        | DjMessage::StopMacroRecord
        | DjMessage::MacroNameChanged(_)
        | DjMessage::StartMacroReplay(_)
        | DjMessage::StopMacroReplay
        | DjMessage::DeleteMacro(_)
        | DjMessage::StartMacroReplayForAgent { .. }
        | DjMessage::RefreshMacroList => macros::handle(state, message),
        DjMessage::ArmMacroAtPhrase { id, deck } => {
            state.arm_macro_at_phrase(&id, deck);
            Task::none()
        }
        DjMessage::CancelArmedMacro => {
            state.cancel_armed_macro();
            Task::none()
        }
        DjMessage::StartTransitionMacro { mode, target_deck } => {
            state.start_transition_macro(mode, target_deck);
            Task::none()
        }
        DjMessage::RescueBlend { from_deck } => {
            macro_transition::rescue_blend(state, from_deck);
            Task::none()
        }
        DjMessage::SetFocusedDeck(deck) => {
            focus::set_focus(state, deck);
            Task::none()
        }
        DjMessage::ToggleFocusedDeck => {
            state.toggle_focused_deck();
            Task::none()
        }
        DjMessage::LoadSample { slot, path } => state.load_sample(slot, path),
        DjMessage::TriggerSample { slot } => {
            state.trigger_sample(slot);
            Task::none()
        }
        DjMessage::StopSample { slot } => {
            state.stop_sample(slot);
            Task::none()
        }
        DjMessage::SetSampleGain { slot, gain } => {
            state.set_sample_gain(slot, gain);
            Task::none()
        }
        DjMessage::ToggleSampleLoop { slot } => {
            state.toggle_sample_loop(slot);
            Task::none()
        }
        DjMessage::ToggleSampleChoke { slot } => {
            state.toggle_sample_choke(slot);
            Task::none()
        }
        DjMessage::Tick => {
            state.tick();
            // The samples of the kit of the user are decoded in the
            // background: the tick of the studio carries the loads.
            state.sampler_restore_task()
        }
        DjMessage::ToggleRecording => {
            state.toggle_recording();
            Task::none()
        }
        DjMessage::ZoomPhaseWaveformIn => {
            state.zoom_phase_waveform_in();
            Task::none()
        }
        DjMessage::ZoomPhaseWaveformOut => {
            state.zoom_phase_waveform_out();
            Task::none()
        }
    }
}

/// Apply the answer of the work in the background to the studio.
///
/// Every answer names the deck or the pad it belongs to, so that a late
/// answer cannot change a deck that holds another track in the
/// meantime.
fn apply_background_answer(state: &mut DjState, answer: BackgroundMessage) {
    match answer {
        BackgroundMessage::WaveformReady { request, peaks } => {
            // The waveform is only filled when the deck still holds the
            // track it was measured for; a waveform of a track that was
            // replaced changes nothing.
            waveform::apply_waveform(state, request, peaks);
        }
        BackgroundMessage::AnalysisReady {
            deck,
            track_id,
            path,
            result,
            key,
        } => {
            beatgrid::apply_analysis(state, deck, track_id, path, result, key);
        }
        BackgroundMessage::LyricsReady {
            deck,
            track_id,
            path,
            result,
        } => {
            lyrics::apply_lyrics(state, deck, track_id, path, result);
        }
        BackgroundMessage::StemsReady {
            deck,
            track_id,
            path,
            result,
        } => {
            stems::apply_stems_ready(state, deck, track_id, path, result);
        }
        BackgroundMessage::SampleLoaded { request, result } => {
            sampler::apply_sample_loaded(state, request, result);
        }
    }
}
