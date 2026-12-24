// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Tests of the curve of the crossfader (MIXER-003).

use super::*;

/// The names the settings file uses for the three curves.
const NAMES: [(&str, CrossfaderCurve); 3] = [
    ("constant_power", CrossfaderCurve::ConstantPower),
    ("linear", CrossfaderCurve::Linear),
    ("scratch_cut", CrossfaderCurve::ScratchCut),
];

/// The settings of the shipped defaults file.
fn shipped_defaults() -> Settings {
    Settings::load_with_user_file(
        Some(&shipped_defaults_path()),
        Path::new("/nonexistent/user.toml"),
    )
    .expect("load the shipped defaults")
}

/// A user settings file in a temporary directory.
fn user_file(directory: &Path, contents: &str) -> PathBuf {
    let path = directory.join("settings.toml");
    std::fs::write(&path, contents).expect("write user settings");
    path
}

#[test]
fn the_default_curve_is_the_constant_power_curve() {
    assert_eq!(
        Settings::default().audio.crossfader_curve,
        CrossfaderCurve::ConstantPower
    );
    assert_eq!(CrossfaderCurve::default(), CrossfaderCurve::ConstantPower);
}

#[test]
fn the_shipped_defaults_file_names_the_constant_power_curve() {
    let settings = shipped_defaults();
    assert_eq!(
        settings.audio.crossfader_curve,
        CrossfaderCurve::ConstantPower
    );
}

#[test]
fn every_curve_survives_the_round_trip_through_the_settings_file() {
    for (name, curve) in NAMES {
        let mut settings = Settings::default();
        settings.audio.crossfader_curve = curve;

        let text = toml::to_string(&settings).expect("write the settings");
        assert!(
            text.contains(&format!("crossfader_curve = \"{name}\"")),
            "the settings must name the curve '{name}': {text}"
        );

        let read: Settings = toml::from_str(&text).expect("read the settings");
        assert_eq!(read.audio.crossfader_curve, curve);
    }
}

#[test]
fn every_curve_is_read_from_a_user_file() {
    let directory = tempfile::tempdir().expect("tmpdir");

    for (name, curve) in NAMES {
        let path = user_file(
            directory.path(),
            &format!("[audio]\ncrossfader_curve = \"{name}\"\n"),
        );

        let settings = Settings::load_with_user_file(None, &path).expect("load the user file");
        assert_eq!(settings.audio.crossfader_curve, curve);
    }
}

#[test]
fn a_user_file_without_the_curve_still_loads() {
    // A settings file of an older build does not name the curve; the
    // loader uses the constant-power curve instead of refusing the file.
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = user_file(directory.path(), "[audio]\nbuffer_size = 256\n");

    let settings = Settings::load_with_user_file(None, &path).expect("load the user file");
    assert_eq!(settings.audio.buffer_size, 256);
    assert_eq!(
        settings.audio.crossfader_curve,
        CrossfaderCurve::ConstantPower
    );
}

#[test]
fn an_unknown_curve_is_refused() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = user_file(
        directory.path(),
        "[audio]\ncrossfader_curve = \"fast_cut\"\n",
    );

    let error = Settings::load_with_user_file(None, &path).expect_err("the curve is unknown");
    assert!(
        error.to_string().contains("crossfader_curve"),
        "the error must name the key: {error}"
    );
}

#[test]
fn the_schema_accepts_the_three_curves() {
    let schema = Schema::embedded().expect("read the schema");

    for (name, _) in NAMES {
        let document: toml::Value =
            toml::from_str(&format!("[audio]\ncrossfader_curve = \"{name}\"\n"))
                .expect("read the document");

        let violations =
            schema::validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
        assert!(
            violations.is_empty(),
            "the curve '{name}' must be accepted: {violations:?}"
        );
    }
}

#[test]
fn the_schema_refuses_an_unknown_curve() {
    let schema = Schema::embedded().expect("read the schema");
    let document: toml::Value =
        toml::from_str("[audio]\ncrossfader_curve = \"fast_cut\"\n").expect("read the document");

    let violations =
        schema::validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
    assert!(
        !violations.is_empty(),
        "an unknown curve must be refused by the schema"
    );
}

#[test]
fn the_name_of_a_curve_is_read_back() {
    for (name, curve) in NAMES {
        assert_eq!(curve.as_str(), name);
        assert_eq!(CrossfaderCurve::from_name(name), Some(curve));
    }

    assert_eq!(CrossfaderCurve::from_name("fast_cut"), None);
    assert_eq!(CrossfaderCurve::from_name(""), None);
}
