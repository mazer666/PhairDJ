// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Tests of the paths of the files of the user.

use super::*;

#[test]
fn the_recordings_folder_of_the_user_is_an_absolute_path() {
    let directory = user_recordings_dir().expect("recordings folder");

    assert!(
        directory.is_absolute(),
        "the recordings folder must be absolute: {directory:?}"
    );
    assert_eq!(
        directory.file_name().expect("folder name"),
        "Recordings",
        "the recordings folder must be named after its purpose"
    );
}

#[test]
fn the_settings_path_lies_inside_the_user_config_directory() {
    let report = diagnostics().expect("diagnostics");
    assert!(report.settings_path.starts_with(&report.user_config_dir));
    assert_eq!(
        report.settings_path.file_name().expect("file name"),
        "settings.toml"
    );
}
