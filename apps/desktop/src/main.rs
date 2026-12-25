// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! PhairDJ desktop shell — plain Rust user interface (iced).
//!
//! What the shell does:
//!   - the application window and its four panels
//!   - the DJ studio: two decks, the mixer and the quick library, all
//!     driven by the real `phairdj-audio` engine
//!   - reading the real local library database and listing its tracks
//!   - reading and writing the real user settings
//!   - loading the audio files the user drops onto the window
//!
//! The studio never fakes a player: every control is forwarded to the
//! engine, and a machine without an audio device says so.

mod analysis;
mod app;
mod camelot;
mod dj;
mod drawers;
mod drop;
mod mcp;
mod midi;
mod model;
mod panels;
mod phase_waveform;
mod platter;
mod platter_bend;
mod theme;
mod view;
mod waveform;

#[cfg(test)]
mod drop_tests;
#[cfg(test)]
mod platter_tests;

use iced::time::every;
use iced::Task;

/// The width of the window when it opens.
///
/// The window opens wide enough for the whole studio: the two decks, the
/// mixer and the quick library stand next to each other without being
/// cut, and the room that is left over is the room the DJ needs to see
/// the studio at a glance.
const WINDOW_WIDTH: f32 = 1360.0;

/// The height of the window when it opens.
const WINDOW_HEIGHT: f32 = 840.0;

/// The narrowest width the window may take.
///
/// The window may become narrower than the studio; the row of the decks
/// then scrolls sideways, so the outer edge of a deck stays reachable.
const MIN_WINDOW_WIDTH: f32 = 1024.0;

/// The smallest height the window may take.
const MIN_WINDOW_HEIGHT: f32 = 700.0;

/// The settings of the window.
///
/// The studio needs room for two decks, the mixer and the quick
/// library.  The window opens at that size and never becomes smaller
/// than the size where the panels still fit side by side.
pub fn window_settings() -> iced::window::Settings {
    iced::window::Settings {
        size: iced::Size::new(WINDOW_WIDTH, WINDOW_HEIGHT),
        min_size: Some(iced::Size::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)),
        ..iced::window::Settings::default()
    }
}

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // The start never panics: a broken configuration, a missing database
    // or a missing folder are reported in the panels.
    let state = match app::bootstrap() {
        Ok(state) => state,
        Err(error) => {
            tracing::error!(%error, "the application directories could not be determined");
            app::fallback_state(&error.to_string())
        }
    };

    iced::application("PhairDJ", app::update, view::view)
        // The window opens big enough for the whole studio and never
        // becomes smaller than the size where the panels fit.
        .window(window_settings())
        // The clock of the studio: the playhead and the level meters
        // are read from the engine.  The interval comes from the
        // settings of the user, so that a slow machine can give the
        // studio more room.
        .subscription(|state| {
            iced::Subscription::batch([
                every(state.settings.ui.studio_tick_interval())
                    .map(|_| app::Message::Dj(dj::DjMessage::Tick)),
                // The shortcuts of the studio.  The key press comes
                // into the window as a message: the window knows the
                // map that is in force and it knows whether the keys
                // belong to a search field or to a binding that waits
                // for a new key.  A character key is never bound
                // without a modifier, so the search field of the
                // library keeps every character the DJ types.
                iced::keyboard::on_key_press(app::key_press_message),
                // The events of the MIDI controller.  They travel over
                // the subscription channel of the window: the worker
                // thread pushes them into it and the window picks them
                // up as a message.
                midi::subscription(),
                // The progress of the download of the separation model.
                // The download only runs when the user asks for it in
                // the settings; the channel carries its progress.
                app::stems_model::subscription(),
                // The files the user drags over the window and the
                // files the user drops onto it.  A dropped audio file
                // goes onto a deck of the studio; a dragged file shows
                // the deck it would land on.
                iced::event::listen_with(drop::window_event_message),
                // The mouse button that is let go of ends the drag of a
                // track of the library into a crate (LIB-010).
                iced::event::listen_with(app::library_drag::window_event_message),
                // The mouse that is used means that the DJ does
                // something else than typing: the keyboard belongs to
                // the studio again (see `app/typing.rs`).
                iced::event::listen_with(app::typing_window_event_message),
                // The end of the session: the window is closed and the
                // controls of the mixer that still wait are written right
                // away (MIXER-011).  The write of the state of the window
                // stays the fallback.
                iced::window::close_events().map(|_| app::Message::WindowClosed),
            ])
        })
        // The dark studio look: the theme is built from the token set of
        // the `theme` module and never changes while the application
        // runs.
        .theme(|_state| theme::theme())
        .run_with(move || (state, Task::none()))
}
