// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! drop.rs — the audio files the user drops onto the window.
//!
//! The window listens for the files that are dropped onto it.  A file
//! is only loaded when its name carries an extension the engine can
//! decode; every other file is reported and left alone.
//!
//! The deck that takes the file is chosen by the state of the studio:
//! deck A takes it as long as it is not playing.  Only when deck A
//! plays and deck B is idle does the file go to deck B, so a dropped
//! file never interrupts the track that is running.

use std::path::Path;

use crate::app::Message;
use crate::dj::{DECK_A, DECK_B};

/// The extensions of the files the studio can load.
///
/// The list names the formats the engine decodes.
pub const AUDIO_EXTENSIONS: [&str; 6] = ["wav", "flac", "mp3", "ogg", "aiff", "m4a"];

/// True when the file carries an extension the studio can load.
///
/// The extension is compared in lower case, so a file called "Track.WAV"
/// is loaded as well.
pub fn is_audio_file(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };

    AUDIO_EXTENSIONS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(extension))
}

/// The deck a dropped file goes to.
///
/// Deck A takes the file as long as it is not playing.  When deck A
/// plays and deck B is idle, the file goes to deck B; when both decks
/// play, the file goes to deck A, because the engine keeps the running
/// track of a deck that is asked to load another one.
pub fn deck_for_drop(deck_a_playing: bool, deck_b_playing: bool) -> u32 {
    if deck_a_playing && !deck_b_playing {
        DECK_B
    } else {
        DECK_A
    }
}

/// The title of a dropped file.
///
/// The name of the file without its extension is the title of the
/// track; the file carries no artist.
pub fn title_of(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| "Dropped track".to_string())
}

/// The message of an event of the window.
///
/// The function is the listener of the window events: it picks the
/// files the user drags over the window and the files the user drops
/// onto it out of the events and leaves every other event alone.
///
/// The hovered files are reported as well: the studio shows on which
/// deck the file would land, so the DJ sees the target before the file
/// is let go of.
pub fn window_event_message(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Window(iced::window::Event::FileDropped(path)) => {
            Some(Message::FileDropped(path))
        }
        iced::Event::Window(iced::window::Event::FileHovered(path)) => {
            Some(Message::FileHovered(path))
        }
        iced::Event::Window(iced::window::Event::FilesHoveredLeft) => {
            Some(Message::FilesHoveredLeft)
        }
        _ => None,
    }
}

/// The message that tells the user that a file was dropped.
///
/// The function is used by the tests and by the window: it names the
/// file and the deck it went to.
pub fn dropped_notice(path: &Path, deck: u32) -> String {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("the file");

    format!(
        "{} was loaded onto deck {}.",
        name,
        if deck == DECK_B { "B" } else { "A" }
    )
}

/// The message that tells the user that a file cannot be loaded.
pub fn rejected_notice(path: &Path) -> String {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("the file");

    format!("{name} is not an audio file the studio can load.")
}
