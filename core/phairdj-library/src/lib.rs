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

pub mod beatgrid;
pub mod connect;
pub mod glob;
pub mod hash;
pub mod import;
pub mod maintenance;
pub mod schema;
pub mod search;

pub use beatgrid::BeatgridRecord;
pub use connect::{Library, LibraryError};
pub use import::{
    import_file, scan_folder, scan_folder_with_defaults, ImportOutcome, ScanOptions, ScanReport,
};
pub use maintenance::{FileIntegrityReport, IntegrityReport};
pub use schema::{
    apply_v1, apply_v2, AnalysisState, StemsState, Track, CURRENT_VERSION, MIGRATIONS, SCHEMA_V1,
    SCHEMA_V2, SCHEMA_V3, SCHEMA_V4,
};
pub use search::{search, Query};
