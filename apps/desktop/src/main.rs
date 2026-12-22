// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! PhairDJ desktop shell — plain Rust user interface (iced).
//!
//! Scope of this milestone (see ROADMAP.md, milestone M1):
//!   - the application window and its three panels
//!   - reading the real local library database and listing its tracks
//!   - reading and writing the real user settings
//!
//! Deliberately *not* in this milestone: the mixer surface, the audio
//! engine and the waveform.  The panels state that scope honestly
//! instead of faking a player.

mod app;
mod model;
mod panels;
mod view;

use iced::Task;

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

    iced::application("PhairDJ", app::update, view::view).run_with(move || (state, Task::none()))
}
