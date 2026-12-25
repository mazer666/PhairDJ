// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! app/drawer_state.rs — the persistence of the state of the drawers.
//!
//! The drawers hold the secondary tools of the studio: the hot cue
//! pads, the effect rack, the loops, the grid editor and the stems of a
//! deck, and the sampler and the transition macros of the studio.  A
//! drawer that stands open is a choice of the DJ, so the state is a
//! setting of the user: the next start of the application shows the
//! drawers the way they were left.
//!
//! The file is written as a whole, like every other save of the
//! settings: the file of the user is never edited in place, and the
//! write is atomic (see `phairdj_core::config::Settings::save_to`).

use iced::Task;

use phairdj_core::config::{DeckDrawerState, Settings, StudioDrawerState};

use crate::drawers::{DeckDrawer, StudioDrawer};

use super::{mixer_session, save_settings, AppState, Message};

/// The state of the drawer of a deck that the settings of the window carry.
fn deck_drawer_state(drawer: Option<DeckDrawer>) -> DeckDrawerState {
    drawer.map(DeckDrawer::state).unwrap_or_default()
}

/// The state of the drawer of the studio that the settings of the window carry.
fn studio_drawer_state(drawer: Option<StudioDrawer>) -> StudioDrawerState {
    drawer.map(StudioDrawer::state).unwrap_or_default()
}

/// The settings of the window with the state of the drawers.
///
/// The controls of the mixer are taken over as well: the studio owns
/// them, and a fader that waits for its write must not be written back
/// with an old value.  The music root of the window is taken over as
/// well, so the file that is written is the file the user expects: the
/// one the "Save" button writes.
pub fn settings_with_drawer_state(state: &AppState) -> Settings {
    let mut settings = mixer_session::settings_with_mixer(state);
    settings.ui.deck_a_drawer = deck_drawer_state(state.deck_drawer[0]);
    settings.ui.deck_b_drawer = deck_drawer_state(state.deck_drawer[1]);
    settings.ui.studio_drawer = studio_drawer_state(state.studio_drawer);
    settings.library.music_root = state.music_root_input.trim().to_string();
    settings
}

/// Write the state of the drawers into the settings of the user.
///
/// The settings of the window are updated right away, so the panels show
/// the state that is active; the file itself is written in the
/// background, so the interface stays responsive.
pub fn persist_drawer_state(state: &mut AppState) -> Task<Message> {
    let settings = settings_with_drawer_state(state);

    state.settings.ui.deck_a_drawer = settings.ui.deck_a_drawer;
    state.settings.ui.deck_b_drawer = settings.ui.deck_b_drawer;
    state.settings.ui.studio_drawer = settings.ui.studio_drawer;

    let path = state.settings_path.clone();

    Task::perform(
        async move {
            save_settings(&settings, &path)?;
            Ok(Box::new(settings))
        },
        Message::SettingsSaved,
    )
}

/// The drawers that the settings of the user name, in the order of the
/// decks.
///
/// The start-up reads the state of the drawers from the file of the
/// user, so that the studio shows the drawers the way the DJ left them.
pub fn drawers_from_settings(
    settings: &Settings,
) -> ([Option<DeckDrawer>; 2], Option<StudioDrawer>) {
    let deck_drawer = [
        DeckDrawer::from_state(settings.ui.deck_a_drawer),
        DeckDrawer::from_state(settings.ui.deck_b_drawer),
    ];
    let studio_drawer = StudioDrawer::from_state(settings.ui.studio_drawer);

    (deck_drawer, studio_drawer)
}
