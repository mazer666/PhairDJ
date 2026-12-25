// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/update/studio.rs — the answers to the messages of the studio.
//!
//! The module carries the studio itself: the messages of the two decks
//! and of the mixer, the events of the MIDI controller, the files that
//! are dropped onto the window and the drawers of the studio.
//!
//! Two of the fields of the studio are text fields of the DJ: the name
//! of a macro and the name of a hot cue.  While he types in them, the
//! keyboard belongs to him and the shortcuts of the studio wait (see
//! `app/typing.rs`).

use iced::Task;

use crate::app::{
    crossfader, drawer_state, drop, midi, mixer_session, phase_zoom, quick_library, time_display,
    typing, AppState, Message,
};
use crate::dj::{BackgroundMessage, DjMessage};

/// The studio changed something.
///
/// The studio owns its own logic; the window only carries the message
/// on.  The window keeps an eye on what the studio changed, because
/// some of it is a setting of the user: the curve of the crossfader,
/// the mode of the time readout, the zoom of the phase strip and the
/// controls of the mixer.
pub fn handle_dj(state: &mut AppState, message: DjMessage) -> Task<Message> {
    // The keyboard belongs to the DJ while he types in a field of the
    // studio: the name of a macro, the name of a hot cue.
    match &message {
        DjMessage::MacroNameChanged(_) => typing::begin(state, typing::TextField::MacroName),
        DjMessage::HotCueLabelChanged { deck, .. } => {
            typing::begin(state, typing::TextField::HotCueLabel { deck: *deck });
        }
        // The name of a hot cue is sent: the keyboard belongs to the
        // studio again.
        DjMessage::SetHotCueLabel { .. } => typing::end(state),
        _ => {}
    }

    // A change of the software arms the takeover of the control it
    // moved: the hardware has to reach the new value of the software
    // before it drives the parameter again.
    for target in crate::midi::takeover_targets_for(&message) {
        state.midi.arm(target);
    }

    // The tempo and the key of an analysed track belong into the list,
    // not only onto the deck.
    let outcome = match &message {
        DjMessage::Background(BackgroundMessage::AnalysisReady {
            track_id,
            result,
            key,
            ..
        }) => Some((*track_id, result.clone(), key.clone())),
        _ => None,
    };

    // The curve of the crossfader is a setting of the user: it is
    // written into the settings file, so the next start of PhairDJ
    // mixes with the same curve (MIXER-003).
    let curve = match &message {
        DjMessage::SetCrossfaderCurve(curve) => Some(*curve),
        _ => None,
    };
    let curve_before = state.dj.crossfader_curve();

    // The mode of the time readout of a deck is a setting of the user
    // as well: the deck the DJ switched is remembered, so the next
    // start of PhairDJ begins in the mode the DJ chose.
    let toggled_deck = match &message {
        DjMessage::ToggleTimeDisplay { deck } => Some(*deck),
        _ => None,
    };
    let mode_before = toggled_deck.and_then(|deck| {
        (deck < crate::dj::DECK_COUNT as u32).then(|| state.dj.deck(deck).time_remaining_mode)
    });

    // The zoom of the phase strip is a setting of the user as well: the
    // strip starts in the level the DJ chose last.
    let zoom_before = state.dj.phase_zoom_factor();

    // The controls of the mixer are settings of the user as well: the
    // studio starts with the mixer the DJ left.
    let mixer_before = state.dj.mixer_session();

    // A fader that moved waits before the file of the user is written;
    // a switch that was thrown is written right away.
    let mixer_edit = mixer_session::classify_edit(&message);

    // The tick of the studio is the heartbeat of the window: it is the
    // moment a fader that rested is written.
    let is_tick = matches!(message, DjMessage::Tick);

    let task = crate::dj::update(&mut state.dj, message).map(Message::Dj);

    // The agent bridge: the studio carries out the actions of the agent
    // itself, so the engine and the interface never disagree.  The view
    // of the studio is published for the next call of an agent.
    let agent = state.mcp.apply_actions(&mut state.dj).map(Message::Dj);
    state.mcp.publish_view(&state.dj);

    // The agent may change the curve of the crossfader as well: the
    // curve is a setting of the user, so that change is written into
    // the settings file too (MIXER-003).
    let curve = curve.or_else(|| {
        let current = state.dj.crossfader_curve();
        (current != curve_before).then_some(current)
    });

    if let Some((track_id, result, key)) = outcome {
        crate::app::analysis::apply_deck_analysis(state, track_id, result, key);
    }

    let saved = match curve {
        Some(curve) => crossfader::persist_curve(state, curve),
        None => Task::none(),
    };

    // The mode the DJ chose for the time readout is remembered: the
    // settings of the user carry it, so the next start of PhairDJ shows
    // the time the DJ mixed by.
    let mode = toggled_deck
        .filter(|deck| *deck < crate::dj::DECK_COUNT as u32)
        .map(|deck| state.dj.deck(deck).time_remaining_mode)
        .filter(|mode| Some(*mode) != mode_before);

    // The fader that waited for the window of the studio is written now.
    let flushed = match is_tick {
        true => {
            mixer_session::flush_due(state, std::time::Instant::now()).unwrap_or_else(Task::none)
        }
        false => Task::none(),
    };

    let saved = Task::batch([
        saved,
        match mode {
            Some(remaining) => time_display::persist_time_mode(state, remaining),
            None => Task::none(),
        },
        phase_zoom::persist_changed_zoom(state, zoom_before),
        mixer_session::persist_mixer_edit(state, mixer_before, mixer_edit),
        flushed,
    ]);

    // The match of the studio follows the focus: a change of the focus
    // moves the key the filter measures against, so the list has to be
    // filtered again.  The list follows the selection: a filter that
    // moved the selection of the DJ brings its row onto the screen.
    let scrolled = if state.focused_key_filter {
        state.recompute_visible().unwrap_or_else(Task::none)
    } else {
        Task::none()
    };

    Task::batch([task, agent, saved, scrolled])
}

/// The MIDI hub reports a command of the controller.
pub fn handle_midi_command(
    state: &mut AppState,
    command: crate::midi::MidiCommand,
) -> Task<Message> {
    midi::handle_command(state, command)
}

/// The binding of a control of the controller changed.
pub fn handle_midi_mapping(
    state: &mut AppState,
    action: crate::app::MidiMappingAction,
) -> Task<Message> {
    midi::handle_mapping(state, action)
}

/// The subscription channel of the MIDI events is ready.
pub fn midi_channel_ready(
    state: &mut AppState,
    sender: iced::futures::channel::mpsc::UnboundedSender<crate::midi::MidiUpdate>,
) -> Task<Message> {
    state.midi.attach(sender);
    Task::none()
}

/// The MIDI worker reports something.
pub fn handle_midi_update(state: &mut AppState, update: crate::midi::MidiUpdate) -> Task<Message> {
    midi::handle_update(state, update)
}

/// A file was dropped onto the window.
pub fn file_dropped(state: &mut AppState, path: std::path::PathBuf) -> Task<Message> {
    drop::handle_drop(state, path)
}

/// A file hovers over the window.
pub fn file_hovered(state: &mut AppState, path: std::path::PathBuf) -> Task<Message> {
    drop::handle_file_hovered(state, path)
}

/// The dragged files left the window.
pub fn files_hovered_left(state: &mut AppState) -> Task<Message> {
    drop::handle_files_hovered_left(state)
}

/// The window of the studio was closed.
pub fn window_closed(state: &mut AppState) -> Task<Message> {
    // The window is closed: the controls of the mixer that still wait
    // are written right away, so the mixer the DJ left is the mixer the
    // next start begins with (MIXER-011).
    //
    // The write of the state of the window (`impl Drop`) stays the
    // fallback for the paths that end the process without a message;
    // the write here is the one that is known.
    if mixer_session::flush_if_dirty(state) {
        tracing::debug!("the controls of the mixer were written when the window closed");
    }
    Task::none()
}

/// A drawer of a deck was opened or closed.
///
/// The state of the drawer is a setting of the user: the choice is
/// written into the settings file, so that the next start of the
/// application shows the drawer the way the DJ left it.
pub fn toggle_deck_drawer(
    state: &mut AppState,
    deck: usize,
    drawer: crate::drawers::DeckDrawer,
) -> Task<Message> {
    // The drawer opens and closes with the same click: a drawer that
    // stands open is closed again, and a drawer that stands closed
    // takes the place of the one that stood open.
    if let Some(open) = state.deck_drawer.get_mut(deck) {
        *open = if *open == Some(drawer) {
            None
        } else {
            Some(drawer)
        };
    }
    drawer_state::persist_drawer_state(state)
}

/// A drawer of the studio was opened or closed.
///
/// The state of the drawer is a setting of the user, like the state of
/// the drawers of the decks.
pub fn toggle_studio_drawer(
    state: &mut AppState,
    drawer: crate::drawers::StudioDrawer,
) -> Task<Message> {
    state.studio_drawer = if state.studio_drawer == Some(drawer) {
        None
    } else {
        Some(drawer)
    };
    drawer_state::persist_drawer_state(state)
}

/// The quick library of the studio was expanded or compacted.
///
/// The quick library stands compact at the bottom of the studio, so that
/// the decks, the mixer and the library fit into the window of 840
/// pixels without a scroll.  An expanded quick library is taller than
/// the panel: the studio scrolls then, and the decks stay at the top of
/// it, within reach of the DJ.
///
/// The state is a setting of the user: the choice is written into the
/// settings file, so that the next start of the application shows the
/// quick library the way the DJ left it.
pub fn toggle_quick_library_expanded(state: &mut AppState) -> Task<Message> {
    state.quick_library_expanded = !state.quick_library_expanded;

    quick_library::persist_quick_library_expanded(state, state.quick_library_expanded)
}

/// The mouse button was pressed.
///
/// The DJ does something else than typing: the keyboard belongs to the
/// studio again.  A press that answers the click of a text field
/// belongs to that click and leaves the keyboard with the field (see
/// `app/typing.rs`).
pub fn mouse_pressed(state: &mut AppState) -> Task<Message> {
    typing::mouse_pressed(state);
    Task::none()
}
