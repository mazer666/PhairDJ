// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the bounds of the mixer controls.

use super::{
    clamp_cue_gain, clamp_cue_mix, clamp_master_gain, MIXER_CUE_GAIN_DEFAULT, MIXER_CUE_GAIN_MAX,
    MIXER_CUE_MIX_MAX, MIXER_MASTER_GAIN_DEFAULT,
};

#[test]
fn a_value_inside_the_range_is_kept() {
    assert_eq!(clamp_cue_mix(0.5), 0.5);
    assert_eq!(clamp_cue_gain(0.8), 0.8);
    assert_eq!(clamp_master_gain(0.25), 0.25);
}

#[test]
fn a_value_outside_the_range_is_pulled_back() {
    assert_eq!(clamp_cue_mix(-1.0), 0.0);
    assert_eq!(clamp_cue_mix(2.0), MIXER_CUE_MIX_MAX);
    assert_eq!(clamp_cue_gain(-0.5), 0.0);
    assert_eq!(clamp_cue_gain(9.0), MIXER_CUE_GAIN_MAX);
    assert_eq!(clamp_master_gain(-0.5), 0.0);
    assert_eq!(clamp_master_gain(9.0), 1.0);
}

#[test]
fn a_value_that_is_not_a_number_falls_back_to_the_default() {
    assert_eq!(clamp_cue_mix(f64::NAN), 0.0);
    assert_eq!(clamp_cue_gain(f64::NAN), MIXER_CUE_GAIN_DEFAULT);
    assert_eq!(clamp_master_gain(f64::INFINITY), MIXER_MASTER_GAIN_DEFAULT);
}
