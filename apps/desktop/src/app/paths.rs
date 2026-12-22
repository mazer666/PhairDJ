// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! paths.rs — where the shipped configuration files are looked up.
//!
//! The search order is the environment variable `PHAIRDJ_CONFIG_DIR`, the
//! directory of the executable and the working directory.

use std::path::PathBuf;

/// Find a file of the shipped configuration.
///
/// The search order is the environment variable `PHAIRDJ_CONFIG_DIR`, the
/// directory of the executable and the working directory.
pub fn locate_config_file(name: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(directory) = std::env::var("PHAIRDJ_CONFIG_DIR") {
        candidates.push(PathBuf::from(directory).join(name));
    }

    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            candidates.push(directory.join("config").join(name));
            candidates.push(directory.join(name));
            if let Some(parent) = directory.parent() {
                candidates.push(parent.join("config").join(name));
            }
        }
    }

    candidates.push(PathBuf::from("config").join(name));

    candidates.into_iter().find(|candidate| candidate.exists())
}
