// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings/platter.rs — the platter and the vinyl brake.
//!
//! The section shows the two settings of the hand of the DJ:
//!
//!   * the length of the ramp of the vinyl brake, the way a deck comes
//!     to a stop;
//!   * the range of the jog bend, the speeds the platter bends a deck
//!     to.
//!
//! A click on a chip changes the length of the ramp at once: the studio
//! takes the new value over, so that the next brake of a deck uses it
//! without a restart.  The same holds for the three ranges of the jog
//! bend: the chip of the range that is in front is marked, and a click
//! on another one takes the new range over.  The values are written into
//! the settings file with Save, like every other setting of the user.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{column, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use phairdj_core::config::VINYL_BRAKE_DURATION_OPTIONS;

use crate::app::{AppState, Message};
use crate::jog_bend_presets::JogBendPreset;
use crate::theme::TOKENS;

use super::chip_row;

/// The width of a chip of the section, in pixels.
const CHIP_WIDTH: f32 = 86.0;

/// The platter and the vinyl brake section of the settings panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    // The studio works with the clamped values: a hand-edited settings
    // file cannot ask for a ramp the engine refuses.  The chips
    // therefore show what the studio runs with.
    let duration = state.dj.vinyl_brake_duration_ms();

    let brake = row![
        text("Vinyl brake").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            VINYL_BRAKE_DURATION_OPTIONS
                .iter()
                .map(|milliseconds| {
                    (
                        format!("{milliseconds} ms"),
                        duration == *milliseconds,
                        Message::VinylBrakeDurationSelected(*milliseconds),
                    )
                })
                .collect(),
            CHIP_WIDTH,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // The range of the bend is a setting of the user: the panel shows
    // the three ranges a DJ chooses from and the one the studio works
    // with.  A click on a chip takes the new range over at once.
    let (minimum, maximum) = state.dj.jog_bend_range();
    let bend = row![
        text("Jog bend range").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(
            JogBendPreset::all()
                .iter()
                .map(|preset| {
                    (
                        preset.label().to_string(),
                        preset.matches(minimum, maximum),
                        Message::JogBendPresetSelected(*preset),
                    )
                })
                .collect(),
            CHIP_WIDTH,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // The range that is not one of the presets — a hand-edited settings
    // file, for example — is shown as it is, so that the DJ knows what
    // the studio really runs with.
    let current = text(format!(
        "The studio runs with {minimum:.2} … {maximum:.2} × speed"
    ))
    .size(11)
    .color(TOKENS.text);

    let hint = text(
        "The vinyl brake is applied at once: the next brake of a deck ramps over the chosen time. The range of the jog bend is applied at once as well; Save writes it into the settings file.",
    )
    .size(11)
    .color(TOKENS.text_muted);

    column![brake, bend, current, hint]
        .spacing(8)
        .width(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{bootstrap_with, AppState, BootstrapPaths};

    /// A state of the application in a temporary directory.
    fn state() -> AppState {
        let directory = tempfile::tempdir().expect("the temporary directory exists");
        let root = directory.path();

        let paths = BootstrapPaths {
            settings_file: root.join("config").join("settings.toml"),
            defaults_file: None,
            schema_file: None,
            library_db: root.join("data").join("library.db"),
            cache_root: root.join("cache"),
        };

        bootstrap_with(&paths)
    }

    #[test]
    fn the_section_builds_without_a_window() {
        let state = state();

        // The panel builds: the chips of the ramp and the range of the
        // bend are built from the settings of the user.
        let _section = view(&state);
    }
}
