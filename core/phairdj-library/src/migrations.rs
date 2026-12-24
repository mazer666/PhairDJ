// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! migrations.rs — the numbered migration chain of the library.
//!
//! Every step of the chain is listed here, in ascending order, with the
//! version it produces and the function that applies it.  The list is
//! the only place that knows the order of the steps, so the order can
//! never differ from the code that applies the steps.
//!
//! The steps themselves live next to the schema they belong to: the
//! tables of the baseline are in `schema`, the crates of the library are
//! in `smart_crates`.

use rusqlite::Connection;

use crate::hot_cues::{apply_v10, apply_v9};
use crate::manual_crates_store::apply_v6;
use crate::phrases::apply_v7;
use crate::schema::{self, SchemaError};
use crate::smart_crates_store::apply_v5;
use crate::waveforms::apply_v8;

/// One numbered migration step.
pub struct Migration {
    /// Schema version this step produces.
    pub version: i64,
    /// Human readable description, used in the log.
    pub description: &'static str,
    /// The step itself.
    pub apply: fn(&Connection) -> Result<(), SchemaError>,
}

/// All migrations, in ascending order.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        description: "baseline tables",
        apply: schema::apply_v1,
    },
    Migration {
        version: 2,
        description: "content hash columns for duplicate detection",
        apply: schema::apply_v2,
    },
    Migration {
        version: 3,
        description: "beatgrid table with manual override and cache invalidation",
        apply: schema::apply_v3,
    },
    Migration {
        version: 4,
        description: "loudness and peak columns for the auto gain",
        apply: schema::apply_v4,
    },
    Migration {
        version: 5,
        description: "smart crates with their tempo, key and loudness rules",
        apply: apply_v5,
    },
    Migration {
        version: 6,
        description: "manual crates with their ordered track membership",
        apply: apply_v6,
    },
    Migration {
        version: 7,
        description: "phrase and section markers of the tracks",
        apply: apply_v7,
    },
    Migration {
        version: 8,
        description: "cached waveform of the tracks, invalidated by the content hash",
        apply: apply_v8,
    },
    Migration {
        version: 9,
        description: "hot cue points of the tracks, restored when a track is loaded",
        apply: apply_v9,
    },
    Migration {
        version: 10,
        description: "sample rate and colour of the hot cue points",
        apply: apply_v10,
    },
];

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_migrations_are_numbered_in_ascending_order() {
        let mut previous = 0;
        for migration in MIGRATIONS {
            assert!(migration.version > previous, "migrations must ascend");
            previous = migration.version;
        }
    }

    #[test]
    fn the_current_version_is_the_newest_migration() {
        let newest = MIGRATIONS
            .iter()
            .map(|migration| migration.version)
            .max()
            .expect("migrations");
        assert_eq!(schema::CURRENT_VERSION, newest);
    }

    #[test]
    fn every_migration_carries_a_description() {
        for migration in MIGRATIONS {
            assert!(
                !migration.description.is_empty(),
                "migration {} has no description",
                migration.version
            );
        }
    }
}
