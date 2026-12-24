// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! camelot.rs — the Camelot wheel as the interface sees it.
//!
//! The wheel itself lives in the library crate: the smart crates of the
//! library match a key against the same wheel, so a crate that asks for
//! "8A" and a badge that reads "8A · Am" can never disagree.  This
//! module only re-exports it, so that the panels keep their short
//! `camelot::badge(...)` calls.

pub use phairdj_library::camelot::*;
