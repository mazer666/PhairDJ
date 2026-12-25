// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The panels of the desktop shell.
//!
//! Every panel renders the state of the application; none of them reads
//! the disk or writes to it.  The actions they offer are messages of the
//! application module.

pub mod diagnostics;
pub mod field;
pub mod labels;
pub mod library;
pub mod library_manual_crates;
pub mod library_smart_crates;
pub mod lyrics;
pub mod music_folders;
pub mod sampler_pads;
pub mod settings;
pub mod shortcuts;
pub mod studio;
pub mod takeover;

#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod shortcuts_tests;
