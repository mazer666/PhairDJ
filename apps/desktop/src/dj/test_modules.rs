// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
// dj/test_modules.rs — The test modules of the studio.
//
// The list lives in its own file, so that the module that owns the state
// of the studio stays inside the limit of 600 lines (`CODE-001`).  The
// list is pulled into `dj` with an `include!`, so every test module keeps
// its place in the `dj` namespace: the path of a module is resolved
// against the file that holds the `include!`.
//
// The file is included, not compiled as a module of its own, so it
// carries plain comments and not inner documentation comments.

#[cfg(test)]
mod audio_config_tests;
#[cfg(test)]
mod auto_gain_tests;
#[cfg(test)]
mod beat_counter_tests;
#[cfg(test)]
mod beatgrid_edit_tests;
#[cfg(test)]
mod beatgrid_tests;
#[cfg(test)]
mod channel_meter_tests;
#[cfg(test)]
mod clone_deck_tests;
#[cfg(test)]
mod content_id_tests;
#[cfg(test)]
mod controls_tests;
#[cfg(test)]
mod crossfader_tests;
#[cfg(test)]
mod cue_tests;
#[cfg(test)]
mod cue_split_tests;
#[cfg(test)]
mod eq_readout_tests;
#[cfg(test)]
mod filter_readout_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod harmonic_tests;
#[cfg(test)]
mod fx_mix_tests;
#[cfg(test)]
mod fx_modulation_tests;
#[cfg(test)]
mod fx_tests;
#[cfg(test)]
mod hot_cue_store_tests;
#[cfg(test)]
mod hot_cue_tests;
#[cfg(test)]
mod key_lock_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod loop_tests;
#[cfg(test)]
mod lyrics_tests;
#[cfg(test)]
mod macro_arm_tests;
#[cfg(test)]
mod macro_transition_tests;
#[cfg(test)]
mod macros_tests;
#[cfg(test)]
mod meters_tests;
#[cfg(test)]
mod peak_hold_tests;
#[cfg(test)]
mod performance_tests;
#[cfg(test)]
mod phase_tests;
#[cfg(test)]
mod phase_zoom_tests;
#[cfg(test)]
mod phrase_store_tests;
#[cfg(test)]
mod platter_control_tests;
#[cfg(test)]
mod phrases_tests;
#[cfg(test)]
mod quantize_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod readback_studio_tests;
#[cfg(test)]
mod readback_support;
#[cfg(test)]
mod readback_tests;
#[cfg(test)]
mod recorder_tests;
#[cfg(test)]
mod reopen_tests;
#[cfg(test)]
mod sampler_kit_tests;
#[cfg(test)]
mod sampler_tests;
#[cfg(test)]
mod slip_tests;
#[cfg(test)]
mod stems_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod tap_tests;
#[cfg(test)]
mod telemetry_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod time_display_tests;
#[cfg(test)]
mod trim_tests;
#[cfg(test)]
mod waveform_store_tests;
#[cfg(test)]
mod waveform_tests;
