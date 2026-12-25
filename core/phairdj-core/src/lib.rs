// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// phairdj-core — shared foundations for PhairDJ.
///
/// This crate is the only one that all other crates are allowed to depend on.
/// It provides:
///   - `Error` / `Result` — project-wide error types
///   - `config` — settings loader (reads TOML, merges user overrides)
///   - `types` — shared IDs and value types (TrackId, etc.)
///   - `macro_channels` — the curated channels a transition macro may drive
///
/// Nothing in this crate may depend on audio, UI, or network code.
pub mod config;
pub mod error;
pub mod macro_channels;
pub mod types;

// Re-export the most common items at the crate root for convenience.
pub use config::{
    diagnostics, library_cache_root, AudioSettings, Diagnostics, DirectoryPurpose, LibrarySettings,
    LyricsSettings, NetworkSettings, ResolvedDirectory, Settings, StemsSettings, UiSettings,
};
pub use error::{Error, Result};
pub use types::{TrackId, DECK_A, DECK_B, DECK_COUNT, HOT_CUE_SLOT_COUNT, SAMPLER_PAD_COUNT};
