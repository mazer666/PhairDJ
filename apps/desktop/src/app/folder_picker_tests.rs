// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the native dialog that picks a music folder.
//!
//! The dialog itself needs a screen, so the tests cover the part that
//! can be checked without one: the reading of the answer of the
//! dialog.  A dialog that was closed without a choice is not a failure,
//! and a failure has to name its reason.

use super::folder_picker::read_answer;
use super::*;

#[test]
fn the_answer_of_the_dialog_is_the_folder() {
    let answer = read_answer(true, b"/Users/dj/Music\n", b"");
    assert_eq!(
        answer.expect("the answer of the dialog"),
        Some(PathBuf::from("/Users/dj/Music"))
    );
}

#[test]
fn a_closed_dialog_is_no_folder() {
    let answer = read_answer(true, b"   \n", b"");
    assert_eq!(answer.expect("the answer of the dialog"), None);
}

#[test]
fn a_cancelled_dialog_is_no_folder() {
    let answer = read_answer(false, b"", b"execution error: User canceled. (-128)");
    assert_eq!(answer.expect("the answer of the dialog"), None);
}

#[test]
fn a_dialog_without_a_reason_is_no_folder() {
    let answer = read_answer(false, b"", b"");
    assert_eq!(answer.expect("the answer of the dialog"), None);
}

#[test]
fn a_failed_dialog_names_its_reason() {
    let error =
        read_answer(false, b"", b"osascript: something went wrong").expect_err("the dialog failed");
    assert!(
        error.contains("something went wrong"),
        "the error must name the reason: {error}"
    );
}
