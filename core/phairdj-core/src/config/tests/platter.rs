// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Tests of the settings of the platter and the vinyl brake.

use super::*;

#[test]
fn the_shipped_defaults_hold_the_middle_of_the_range() {
    let settings = Settings::load_with_user_file(None, Path::new("/nonexistent/user.toml"))
        .expect("load with no files");

    assert_eq!(
        settings.platter.vinyl_brake_duration_ms(),
        VINYL_BRAKE_DURATION_MS_DEFAULT
    );
    assert_eq!(settings.platter.jog_bend_min(), JOG_BEND_MIN_DEFAULT);
    assert_eq!(settings.platter.jog_bend_max(), JOG_BEND_MAX_DEFAULT);
}

#[test]
fn the_shipped_defaults_file_holds_the_platter_section() {
    let path = shipped_defaults_path();
    let document = read_settings_document(&path).expect("read the shipped defaults");

    assert_eq!(
        document["platter"]["vinyl_brake_duration_ms"].as_integer(),
        Some(i64::from(VINYL_BRAKE_DURATION_MS_DEFAULT))
    );
    assert_eq!(
        document["platter"]["jog_bend_min"].as_float(),
        Some(f64::from(JOG_BEND_MIN_DEFAULT))
    );
    assert_eq!(
        document["platter"]["jog_bend_max"].as_float(),
        Some(f64::from(JOG_BEND_MAX_DEFAULT))
    );
}

#[test]
fn the_shipped_defaults_file_passes_the_schema() {
    let path = shipped_defaults_path();
    let schema = Schema::embedded().expect("the embedded schema");
    let document = read_settings_document(&path).expect("read the shipped defaults");

    let violations = schema::validate_document(
        &document,
        &schema,
        &path.display().to_string(),
        ValidationMode::Complete,
    );

    assert!(
        violations.is_empty(),
        "the shipped defaults break the schema: {violations:?}"
    );
}

#[test]
fn the_user_file_may_choose_the_length_of_the_brake() {
    let mut settings = Settings::default();
    merge_user_overrides(&mut settings, "[platter]\nvinyl_brake_duration_ms = 1200\n")
        .expect("merge");

    assert_eq!(settings.platter.vinyl_brake_duration_ms, 1200);
    // The other fields of the section keep their defaults.
    assert_eq!(settings.platter.jog_bend_min(), JOG_BEND_MIN_DEFAULT);
}

#[test]
fn the_user_file_may_choose_the_range_of_the_bend() {
    let mut settings = Settings::default();
    merge_user_overrides(
        &mut settings,
        "[platter]\njog_bend_min = 0.75\njog_bend_max = 1.25\n",
    )
    .expect("merge");

    assert_eq!(settings.platter.jog_bend_min(), 0.75);
    assert_eq!(settings.platter.jog_bend_max(), 1.25);
}

#[test]
fn the_platter_settings_survive_a_roundtrip() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");
    let mut settings = Settings::default();
    settings.platter.vinyl_brake_duration_ms = 300;
    settings.platter.jog_bend_min = 0.25;
    settings.platter.jog_bend_max = 2.0;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");

    assert_eq!(reloaded.platter.vinyl_brake_duration_ms, 300);
    assert_eq!(reloaded.platter.jog_bend_min, 0.25);
    assert_eq!(reloaded.platter.jog_bend_max, 2.0);
}

#[test]
fn a_length_outside_of_the_limits_is_brought_into_them() {
    assert_eq!(
        clamp_vinyl_brake_duration_ms(0),
        VINYL_BRAKE_DURATION_MS_MIN
    );
    assert_eq!(
        clamp_vinyl_brake_duration_ms(100_000),
        VINYL_BRAKE_DURATION_MS_MAX
    );
    assert_eq!(clamp_vinyl_brake_duration_ms(900), 900);
}

#[test]
fn a_limit_that_would_stop_the_bend_is_brought_back() {
    // A limit on the normal speed would turn the bend into a switch.
    assert_eq!(clamp_jog_bend_min(1.0), JOG_BEND_MIN_CEILING);
    assert_eq!(clamp_jog_bend_max(1.0), JOG_BEND_MAX_FLOOR);
    assert_eq!(clamp_jog_bend_min(f32::NAN), JOG_BEND_MIN_DEFAULT);
    assert_eq!(clamp_jog_bend_max(f32::NAN), JOG_BEND_MAX_DEFAULT);
}

#[test]
fn the_middle_of_the_control_is_the_normal_speed() {
    let settings = PlatterSettings::default();

    assert!((settings.jog_bend_from_normalized(0.5) - 1.0).abs() < 1e-6);
    assert!((settings.jog_bend_from_normalized(0.0) - 0.5).abs() < 1e-6);
    assert!((settings.jog_bend_from_normalized(1.0) - 1.5).abs() < 1e-6);
}

#[test]
fn the_middle_of_the_control_stays_the_normal_speed_with_other_limits() {
    let settings = PlatterSettings {
        vinyl_brake_duration_ms: VINYL_BRAKE_DURATION_MS_DEFAULT,
        jog_bend_min: 0.25,
        jog_bend_max: 2.0,
    };

    assert!((settings.jog_bend_from_normalized(0.5) - 1.0).abs() < 1e-6);
    assert!((settings.jog_bend_from_normalized(0.0) - 0.25).abs() < 1e-6);
    assert!((settings.jog_bend_from_normalized(1.0) - 2.0).abs() < 1e-6);
}

#[test]
fn the_control_and_the_bend_are_two_ways_of_one_answer() {
    let settings = PlatterSettings::default();

    for step in 0..=10 {
        let normalized = step as f32 / 10.0;
        let bend = settings.jog_bend_from_normalized(normalized);
        let back = settings.normalized_from_jog_bend(bend);
        assert!(
            (back - normalized).abs() < 1e-5,
            "the control {normalized} came back as {back}"
        );
    }
}

#[test]
fn a_control_outside_of_its_range_is_brought_into_it() {
    let settings = PlatterSettings::default();

    assert!((settings.jog_bend_from_normalized(-1.0) - 0.5).abs() < 1e-6);
    assert!((settings.jog_bend_from_normalized(2.0) - 1.5).abs() < 1e-6);
    assert!((settings.jog_bend_from_normalized(f32::NAN) - 1.0).abs() < 1e-6);
}

#[test]
fn the_presets_offer_three_ranges() {
    assert_eq!(JogBendPreset::all().len(), 3);
}

#[test]
fn the_ranges_are_symmetric_around_the_normal_speed() {
    for preset in JogBendPreset::all() {
        let (minimum, maximum) = preset.bounds();

        assert!(minimum < 1.0, "{preset:?} cannot slow the deck down");
        assert!(maximum > 1.0, "{preset:?} cannot speed the deck up");
        assert!((1.0 - minimum - (maximum - 1.0)).abs() < 1e-6);
    }
}

#[test]
fn the_wide_range_holds_the_narrow_one() {
    let (narrow_minimum, narrow_maximum) = JogBendPreset::Narrow.bounds();
    let (standard_minimum, standard_maximum) = JogBendPreset::Standard.bounds();
    let (wide_minimum, wide_maximum) = JogBendPreset::Wide.bounds();

    assert!(wide_minimum < standard_minimum);
    assert!(standard_minimum < narrow_minimum);
    assert!(wide_maximum > standard_maximum);
    assert!(standard_maximum > narrow_maximum);
}

#[test]
fn a_range_is_recognised() {
    assert!(JogBendPreset::Narrow.matches(0.75, 1.25));
    assert!(JogBendPreset::Standard.matches(0.50, 1.50));
    assert!(JogBendPreset::Wide.matches(0.25, 1.75));

    // A range that was written with more digits still belongs to the
    // preset it came from.
    assert!(JogBendPreset::Wide.matches(0.2500001, 1.75));

    assert!(!JogBendPreset::Narrow.matches(0.50, 1.50));
    assert!(!JogBendPreset::Wide.matches(0.75, 1.25));
}

#[test]
fn the_labels_name_the_share_of_the_speed() {
    assert_eq!(JogBendPreset::Narrow.label(), "±25 %");
    assert_eq!(JogBendPreset::Standard.label(), "±50 %");
    assert_eq!(JogBendPreset::Wide.label(), "±75 %");
}

#[test]
fn every_range_lies_inside_the_limits_of_the_engine() {
    for preset in JogBendPreset::all() {
        let (minimum, maximum) = preset.bounds();

        assert!(
            minimum >= JOG_BEND_MIN_LIMIT && maximum <= JOG_BEND_MAX_LIMIT,
            "{preset:?} leaves the range the engine accepts"
        );
        // The engine takes the limits over unchanged: a range is a
        // range the bend may really use.
        assert_eq!(clamp_jog_bend_min(minimum), minimum);
        assert_eq!(clamp_jog_bend_max(maximum), maximum);
    }
}
