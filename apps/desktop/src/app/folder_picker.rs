// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! app/folder_picker.rs — the native dialog that picks a music folder.
//!
//! The DJ chooses his music folder with the dialog of the system, not
//! with a path he types (Wave 51).  The dialog is opened by the system
//! itself:
//!
//!   * on macOS by `/usr/bin/osascript`, which asks the window server
//!     for the standard folder dialog,
//!   * on Linux by `zenity` or by `kdialog`, the two dialogs the
//!     desktops of the distribution bring.
//!
//! No dialog library is used: the shell stays free of a dependency that
//! has to be built for every platform (ADR-0009 asked for exactly that
//! freedom), and the dialog of the system is the one the DJ knows from
//! every other application of his computer.
//!
//! The dialog blocks until the DJ answers it, so it runs in a thread of
//! its own: the window stays alive and paints while the dialog stands
//! open (see `pick_folder`).

use std::path::PathBuf;
use std::process::Output;

use iced::futures::channel::oneshot;
use iced::Task;

use super::Message;

/// The prompt of the dialog.
///
/// The prompt names the application, so that the DJ knows what he is
/// asked for.
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
const PROMPT: &str = "Select a music folder for PhairDJ";

/// Open the dialog of the system and wait for the folder of the DJ.
///
/// The answer of the dialog is the answer of the window: the folder
/// that was chosen, or nothing when the DJ closed the dialog.
pub fn choose_music_folder() -> Task<Message> {
    Task::perform(
        async move { pick_folder().await },
        Message::MusicFolderChosen,
    )
}

/// Ask the system for a music folder.
///
/// The dialog blocks, so it runs in a thread of its own and the answer
/// comes back through a channel.  The thread ends with the dialog.
async fn pick_folder() -> Result<Option<PathBuf>, String> {
    let (sender, receiver) = oneshot::channel();

    std::thread::spawn(move || {
        let answer = run_dialog();
        // The window may be gone by then; the answer is then nobody's
        // business any more.
        let _ = sender.send(answer);
    });

    receiver
        .await
        .unwrap_or_else(|_| Err("The folder dialog was closed.".to_string()))
}

// ---------------------------------------------------------------------------
// The dialog of macOS
// ---------------------------------------------------------------------------

/// Open the folder dialog of macOS.
#[cfg(target_os = "macos")]
fn run_dialog() -> Result<Option<PathBuf>, String> {
    // The script asks for the POSIX path of the folder, so that the
    // answer is a path and not the name of an alias.
    let script = format!("POSIX path of (choose folder with prompt \"{PROMPT}\")");

    let output = std::process::Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(&script)
        .output()
        .map_err(|error| format!("The folder dialog could not be opened: {error}"))?;

    read_dialog_output(&output)
}

// ---------------------------------------------------------------------------
// The dialog of Linux
// ---------------------------------------------------------------------------

/// Open the folder dialog of the desktop of Linux.
#[cfg(target_os = "linux")]
fn run_dialog() -> Result<Option<PathBuf>, String> {
    if let Some(program) = find_in_path("zenity") {
        return run_zenity(&program);
    }

    if let Some(program) = find_in_path("kdialog") {
        return run_kdialog(&program);
    }

    Err(
        "No folder dialog of the system was found. Install zenity or kdialog, or type \
         the path of the folder in the settings."
            .to_string(),
    )
}

/// Open the dialog of `zenity`.
#[cfg(target_os = "linux")]
fn run_zenity(program: &std::path::Path) -> Result<Option<PathBuf>, String> {
    let output = std::process::Command::new(program)
        .arg("--file-selection")
        .arg("--directory")
        .arg("--title")
        .arg(PROMPT)
        .output()
        .map_err(|error| format!("The folder dialog could not be opened: {error}"))?;

    read_dialog_output(&output)
}

/// Open the dialog of `kdialog`.
#[cfg(target_os = "linux")]
fn run_kdialog(program: &std::path::Path) -> Result<Option<PathBuf>, String> {
    let output = std::process::Command::new(program)
        .arg("--getexistingdirectory")
        .arg(".")
        .arg(PROMPT)
        .output()
        .map_err(|error| format!("The folder dialog could not be opened: {error}"))?;

    read_dialog_output(&output)
}

/// Look for a program in the directories of the path of the system.
///
/// The dialog of Linux is a program of the distribution, and not every
/// desktop brings one.  The answer is `None` when the program is not
/// installed.
#[cfg(target_os = "linux")]
fn find_in_path(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;

    for directory in std::env::split_paths(&path) {
        let candidate = directory.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

// ---------------------------------------------------------------------------
// The dialog of the other platforms
// ---------------------------------------------------------------------------

/// The folder dialog of a platform that has none yet.
///
/// The DJ types the path of the folder in the settings; the dialog comes
/// with the port of the shell to the platform.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn run_dialog() -> Result<Option<PathBuf>, String> {
    Err(
        "The folder dialog of the system is not available on this platform yet. Type the \
         path of the folder in the settings."
            .to_string(),
    )
}

// ---------------------------------------------------------------------------
// Reading the answer
// ---------------------------------------------------------------------------

/// Read the answer of the dialog of the system.
///
/// The answer is the path of the folder, or nothing when the DJ closed
/// the dialog.  A dialog that failed for another reason is an error
/// that names the reason.
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
fn read_dialog_output(output: &Output) -> Result<Option<PathBuf>, String> {
    read_answer(output.status.success(), &output.stdout, &output.stderr)
}

/// Read the answer of the dialog of the system.
///
/// The three parts are the parts of the answer of the dialog: whether
/// it succeeded, what it wrote into the output and what it wrote into
/// the error output.
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
pub(super) fn read_answer(
    success: bool,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<Option<PathBuf>, String> {
    if success {
        let path = String::from_utf8_lossy(stdout).trim().to_string();
        if path.is_empty() {
            // The dialog stands open and was closed without a choice.
            return Ok(None);
        }
        return Ok(Some(PathBuf::from(path)));
    }

    let reason = String::from_utf8_lossy(stderr).trim().to_string();
    if reason.is_empty() || reason.to_lowercase().contains("cancel") {
        // The DJ closed the dialog: that is a choice, not a failure.
        return Ok(None);
    }

    Err(format!("The folder dialog failed: {reason}"))
}
