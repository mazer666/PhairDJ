// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-library — Local music library backed by SQLite.
//!
//! Milestone M1 scope:
//!   - Open / create the database file with WAL mode and apply the
//!     numbered schema migrations.
//!   - Import a folder into the library; the import is idempotent and
//!     identifies files by the hash of their content.
//!   - Search the library by title, artist and album.
//!   - Back up the library and check its integrity.
//!
//! Files live where the user keeps them — the library only stores paths,
//! metadata, and analysis state.  Stems, lyrics, etc. are tracked here
//! but stored in the cache directory by other crates.
//!
//! Milestone M4 scope:
//!   - The beatgrid of a track is persisted together with the schema and
//!     read back unchanged after a restart (AC-M4-02).
//!   - A manual beatgrid override is stored separately from the detected
//!     values and survives a restart (AC-M4-03).
//!   - A cached beatgrid is invalidated when the content of the source file
//!     changes (AC-M4-08).
//!
//! Smart crates (LIB-006):
//!   - A smart crate stores the rules that describe a set of tracks —
//!     tempo range, key, free text, loudness range — and the library
//!     evaluates those rules when the crate is opened.
//!   - The Camelot wheel lives here and not in the interface, so that
//!     the crates and the badges of the keys read the same wheel.
//!
//! Manual crates (LIB-006):
//!   - A manual crate is a named, ordered collection of tracks that the
//!     user fills by hand; the membership is stored with the tracks and
//!     is removed with them, so no dangling reference is left behind.
//!
//! Phrases (BPM-004):
//!   - The phrases and sections of a track are stored with the track:
//!     every section keeps its start, its end, its kind and the
//!     certainty of its naming.
//!   - The phrases of a track are replaced as a whole, so a track never
//!     carries the phrases of two measurements at the same time.
//!
//! Waveforms (schema version 8):
//!   - The waveform of a track is cached with the track: a track that is
//!     loaded again shows its waveform without decoding the file once
//!     more.
//!   - The cache carries the hash of the content it was computed from.
//!     A file that changed invalidates the cache on its own.
//!
//! Hot cue points (schema version 9, DECK-003):
//!   - The eight cue points of a track are stored with the track: a
//!     track that is loaded again shows its cue points, and the engine
//!     gets them back so the deck jumps to them.
//!   - The cue points of a track leave the library with the track: no
//!     dangling cue point is left behind.
//!
//! Hot cue points (schema version 10, DECK-003):
//!   - A cue point remembers the sample rate its frame was counted in,
//!     so a cue point that was set on a 44 100 Hz deck lands on the same
//!     place of a 48 000 Hz deck.
//!   - A cue point keeps the name and the colour the user gave the pad.
//!
//! The cache of the library:
//!   - The numbers of the cache are readable: the waveforms with their
//!     exact size, the phrases and the beatgrids.
//!   - The waveform cache can be cleared explicitly.  A clear touches
//!     the waveforms and nothing else: the tracks, the crates, the
//!     phrases, the beatgrids and the measurements of the user stay.
//!
//! The cleanup of the library (Wave 52):
//!   - A folder that the DJ takes out of the library leaves its tracks
//!     behind in the database.  The cleanup removes those orphans.
//!   - A track that another folder of the library still covers stays,
//!     and a track that is loaded on a deck stays as well: the set of
//!     the DJ is never broken while it plays.
//!   - The audio files of the user are never touched: only the rows of
//!     the library go, and with them the rows that belong to them.

pub mod beatgrid;
pub mod cache;
pub mod camelot;
pub mod cleanup;
pub mod connect;
pub mod glob;
pub mod hash;
pub mod hot_cues;
pub mod import;
pub mod maintenance;
pub mod manual_crates;
pub mod manual_crates_store;
pub mod migrations;
pub mod phrases;
pub mod schema;
pub mod search;
pub mod smart_crates;
pub mod smart_crates_store;
pub(crate) mod timestamp;
pub mod waveforms;

pub use beatgrid::BeatgridRecord;
pub use cache::LibraryCacheStats;
pub use camelot::{CamelotKey, CamelotLetter};
pub use cleanup::RemovalReport;
pub use connect::{Library, LibraryError};
pub use hot_cues::{
    apply_v10, apply_v9, StoredHotCue, DEFAULT_CUE_SAMPLE_RATE, HOT_CUE_SLOTS, SCHEMA_V10,
    SCHEMA_V9,
};
pub use import::{
    import_file, scan_folder, scan_folder_with_defaults, ImportOutcome, ScanOptions, ScanReport,
};
pub use maintenance::{FileIntegrityReport, IntegrityReport};
pub use manual_crates::ManualCrate;
pub use manual_crates_store::{apply_v6, SCHEMA_V6};
pub use migrations::{Migration, MIGRATIONS};
pub use phrases::{apply_v7, SectionKind, StoredPhrase, SCHEMA_V7};
pub use schema::{
    apply_v1, apply_v2, apply_v3, apply_v4, AnalysisState, StemsState, Track, CURRENT_VERSION,
    SCHEMA_V1, SCHEMA_V2, SCHEMA_V3, SCHEMA_V4,
};
pub use search::{search, Query};
pub use smart_crates::{SmartCrate, SmartCrateFilter};
pub use smart_crates_store::{apply_v5, shipped_smart_crates, SCHEMA_V5};
pub use waveforms::{apply_v8, SCHEMA_V8};

#[cfg(test)]
mod smart_crates_tests;
