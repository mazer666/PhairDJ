// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! manual_crates.rs — the manual crates of the library.
//!
//! A manual crate is a named, ordered collection of tracks that the user
//! fills by hand.  It is the counterpart of the smart crate: the smart
//! crate stores *rules* and is evaluated when it is opened, the manual
//! crate stores the *tracks themselves* and is read as they are.
//!
//! The tracks of a manual crate belong to the user: they are never
//! touched by an import, and a track that leaves the library leaves the
//! crate with it (LIB-006 AC4).

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// The crate
// ---------------------------------------------------------------------------

/// A manual crate of the library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManualCrate {
    /// The number of the crate in the database.
    pub id: i64,
    /// The name the user gave to the crate.
    pub name: String,
    /// When the crate was written, in unix milliseconds.
    pub created_at: i64,
}

impl ManualCrate {
    /// The name of the crate.
    ///
    /// The name is what the user reads in the row of the chips; it must
    /// say what the crate holds.
    pub fn label(&self) -> &str {
        self.name.as_str()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crate_carries_its_name() {
        let crate_ = ManualCrate {
            id: 7,
            name: "Bass Room".to_string(),
            created_at: 42,
        };
        assert_eq!(crate_.label(), "Bass Room");
        assert_eq!(crate_.id, 7);
    }

    #[test]
    fn a_crate_round_trips_through_its_serialised_form() {
        let crate_ = ManualCrate {
            id: 1,
            name: "Warm-Up".to_string(),
            created_at: 100,
        };
        let text = serde_json::to_string(&crate_).expect("serialise");
        let back: ManualCrate = serde_json::from_str(&text).expect("deserialise");
        assert_eq!(back, crate_);
    }
}
