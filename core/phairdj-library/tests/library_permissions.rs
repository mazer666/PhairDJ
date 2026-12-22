// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! SEC-004 — the library database belongs to the user alone.
//!
//! The library holds personal data: file paths, titles, artists, analysis
//! results. Neither the directory nor the database file may be readable by
//! other accounts of the machine.

use phairdj_library::Library;

#[cfg(unix)]
fn mode_of(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .expect("the path exists")
        .permissions()
        .mode()
        & 0o777
}

#[cfg(unix)]
#[test]
fn the_database_file_is_readable_by_the_owner_only() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let database = directory.path().join("library.db");

    let _library = Library::open(&database).expect("the library opens");

    assert_eq!(
        mode_of(&database),
        0o600,
        "the database file must not be readable by other accounts"
    );
}

#[cfg(unix)]
#[test]
fn the_database_directory_is_traversable_by_the_owner_only() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let nested = directory.path().join("PhairDJ");
    let database = nested.join("library.db");

    let _library = Library::open(&database).expect("the library opens");

    assert_eq!(
        mode_of(&nested),
        0o700,
        "the database directory must not be readable by other accounts"
    );
}

#[cfg(unix)]
#[test]
fn an_existing_database_is_restricted_when_it_is_opened() {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().expect("a temporary directory");
    let database = directory.path().join("library.db");

    {
        let _library = Library::open(&database).expect("the library opens");
    }

    // A file that was made world-readable after the first open must not stay
    // that way.
    std::fs::set_permissions(&database, std::fs::Permissions::from_mode(0o644)).expect("chmod");

    let _library = Library::open(&database).expect("the library opens again");

    assert_eq!(mode_of(&database), 0o600);
}
