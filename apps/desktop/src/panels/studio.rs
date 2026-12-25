// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio.rs — the DJ studio panel.
//!
//! The panel shows the performance surface: deck A, the mixer and deck
//! B, and under them the library, so that a track can be searched and
//! loaded straight onto a deck.
//!
//! Every control sends a message of the `dj` module; the panel itself
//! never talks to the engine and never holds state.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use std::path::Path;

use iced::widget::{
    button, canvas, column, container, horizontal_space, row, scrollable, slider, text, Space,
};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, DECK_A, DECK_B};
use crate::drawers::StudioDrawer;
use crate::phase_waveform::{zoom, PhaseDeck, PhaseWaveformProgram, PHASE_WINDOW_SECONDS};
use crate::theme::{self, TOKENS};

mod crossfader;
mod deck;
mod decks_row;
mod ending_alert;
mod harmonic_badge;
mod level_bars;
mod macros;
mod master_meter;
pub(crate) mod quick_library;
mod sampler;

#[cfg(test)]
mod layout_tests;

use ending_alert::ending_alerts;
use macros::macro_strip;
use master_meter::master_meter;
use quick_library::quick_library;
use sampler::sampler_strip;

/// The height of the zoomed waveform strip.
///
/// The strip is compact: it shows a few seconds of both decks at once,
/// so it does not take the room the decks need.
const PHASE_STRIP_HEIGHT: f32 = 96.0;

/// The width of the body of the mixer.
///
/// The mixer stands in the middle of the studio; its width is the room
/// of its faders, of its meters and of the words beside them.
const MIXER_BODY_WIDTH: f32 = 174.0;

/// The padding of the card of the mixer.
const MIXER_CARD_PADDING: f32 = 10.0;

/// The studio panel.
///
/// The body of the panel scrolls: at the smallest size of the window
/// (1024 x 700) the decks, the macro strip, the sampler and the quick
/// library do not fit on one screen.  The scrollbar of the panel keeps
/// every part of the studio reachable (S1).
pub fn view(state: &AppState) -> Element<'_, Message> {
    let body = column![
        recording_row(state),
        phase_strip_view(state),
        engine_notice_row(state),
        decks_row::view(state),
        studio_drawer_bar(state),
        studio_drawer_body(state),
        quick_library(state)
    ]
    .spacing(12)
    .width(Length::Fill);

    scrollable(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::scrollable_style())
        .into()
}

/// The notice of the engine, but only when there is something to say.
///
/// A banner that stands empty takes the room of the decks without
/// telling the DJ anything; the studio shows it when the engine has a
/// problem or when a recording runs.
fn engine_notice_row(state: &AppState) -> Element<'_, Message> {
    if state.dj.last_error().is_some() || state.dj.recording().active {
        return engine_notice(state);
    }

    Space::with_height(0.0).into()
}

/// The tabs of the drawer of the studio.
///
/// The sampler and the macros of the studio wait in their tab: the DJ
/// opens the one he needs, and the tab closes it again.
fn studio_drawer_bar(state: &AppState) -> Element<'_, Message> {
    let mut tabs: Vec<Element<'_, Message>> = Vec::with_capacity(StudioDrawer::ALL.len());

    for drawer in StudioDrawer::ALL {
        let active = state.studio_drawer == Some(drawer);

        let tab = button(text(drawer.label()).size(9).color(if active {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::ToggleStudioDrawer(drawer))
        .style(theme::chip_button_style(active))
        .width(Length::Fixed(84.0));

        tabs.push(tab.into());
    }

    row![row(tabs).spacing(4)]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// The body of the drawer of the studio.
///
/// The body is empty when no drawer stands open: the studio shows only
/// the decks, the mixer and the quick library.
fn studio_drawer_body(state: &AppState) -> Element<'_, Message> {
    match state.studio_drawer {
        Some(StudioDrawer::Sampler) => sampler_strip(state),
        Some(StudioDrawer::Macros) => macro_strip(state),
        None => Space::with_height(0.0).into(),
    }
}

/// The row of the master mix recorder.
///
/// The row only stands while the recorder has something to say: while a
/// recording runs, or when the last message of the studio is about the
/// master mix.  The rest of the time the toolbar carries the button of
/// the recorder, and the studio keeps the room for the decks.
///
/// The button starts and stops the recording of the master mix; it
/// carries the running time while the recording runs.  The text beside
/// it names the file of the last recording, so that the user knows
/// where the mix of the session went.
fn recording_row(state: &AppState) -> Element<'_, Message> {
    let recording = state.dj.recording();
    let active = recording.active;

    // Nothing to say and nothing to record: the row would take the
    // room of the decks without telling the DJ anything.
    if !active && !recorder_reported(state) {
        return Space::with_height(0.0).into();
    }

    let button = button(
        text(crate::dj::recording_button_label(recording))
            .size(11)
            .color(if active {
                TOKENS.background
            } else {
                TOKENS.danger
            }),
    )
    .on_press(Message::Dj(DjMessage::ToggleRecording))
    .style(theme::danger_button_style(active))
    .width(Length::Fixed(104.0));

    // The state of the library stands beside the recorder: the DJ sees
    // how big his collection is and when it was read the last time.
    let status = text(crate::app::status_summary(state))
        .size(10)
        .color(TOKENS.text_subtle);

    let info = if active {
        let name = recording
            .path
            .as_deref()
            .map(file_name_of)
            .unwrap_or_else(|| String::from("the recording"));

        text(format!("The master mix is recorded into {name}."))
            .size(10)
            .color(TOKENS.text_muted)
    } else {
        match recording.last_saved.as_deref() {
            Some(path) => {
                let name = file_name_of(path);

                text(format!("The last mix was saved as {name}."))
                    .size(10)
                    .color(TOKENS.text_muted)
            }
            None => text("The master mix is not recorded.")
                .size(10)
                .color(TOKENS.text_muted),
        }
    };

    row![button, info, status]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}

/// True when the last message of the studio belongs to the recorder.
///
/// The recorder owns the wording of its own messages, so the studio
/// asks the recorder instead of repeating the words of the recorder.
fn recorder_reported(state: &AppState) -> bool {
    state
        .dj
        .last_notice()
        .is_some_and(crate::dj::is_recorder_notice)
        || state
            .dj
            .last_error()
            .is_some_and(crate::dj::is_recorder_notice)
}

/// The name of a file without its folder.
fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

/// The zoomed waveform strip of the two decks.
///
/// The upper half carries deck A, the lower half deck B.  Both halves
/// are drawn around their own playhead, so the playhead of a deck
/// always stands in the middle of the strip and the beats of the two
/// tracks can be compared across the centre line.
///
/// The buttons beside the strip zoom the window of the strip: the
/// factor decides how many seconds are shown on each side of the
/// playhead.
fn phase_strip_view(state: &AppState) -> Element<'_, Message> {
    let program = PhaseWaveformProgram {
        deck_a: phase_deck(state, DECK_A),
        deck_b: phase_deck(state, DECK_B),
        sample_rate: state.dj.sample_rate(),
        window_seconds: PHASE_WINDOW_SECONDS,
        zoom_factor: state.dj.phase_zoom_factor(),
    };

    let strip = container(
        canvas(program)
            .width(Length::Fill)
            .height(Length::Fixed(PHASE_STRIP_HEIGHT)),
    )
    .padding(2)
    .style(theme::meter_style())
    .width(Length::Fill);

    row![strip, phase_zoom_controls(state)]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

/// The zoom buttons of the phase strip.
///
/// The two buttons step through the zoom levels of the strip; the
/// label between them names the level that is shown.
fn phase_zoom_controls(state: &AppState) -> Element<'_, Message> {
    let factor = state.dj.phase_zoom_factor();

    let zoom_out = button(text("-").size(11).color(TOKENS.text_bright))
        .on_press(Message::Dj(DjMessage::ZoomPhaseWaveformOut))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(28.0));

    let zoom_in = button(text("+").size(11).color(TOKENS.text_bright))
        .on_press(Message::Dj(DjMessage::ZoomPhaseWaveformIn))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(28.0));

    let label = text(zoom::zoom_label(factor))
        .size(10)
        .color(TOKENS.text_muted)
        .width(Length::Fixed(30.0));

    column![zoom_out, label, zoom_in]
        .spacing(4)
        .align_x(Alignment::Center)
        .into()
}

/// One deck of the phase strip.
fn phase_deck(state: &AppState, index: u32) -> PhaseDeck {
    let deck = state.dj.deck(index);

    // The beatgrid of the file may use another sample rate than the
    // engine; the ticks are placed in seconds, so both fit together.
    let beatgrid_sample_rate = if deck.sample_rate > 0 {
        deck.sample_rate
    } else {
        state.dj.sample_rate()
    };

    PhaseDeck {
        peaks: deck.peaks.clone(),
        position_frames: deck.position_frames,
        total_frames: deck.total_frames,
        bpm: deck.bpm,
        first_beat_frame: deck.first_beat_frame,
        beatgrid_sample_rate,
        color: if index == DECK_A {
            TOKENS.deck_a
        } else {
            TOKENS.deck_b
        },
    }
}

/// The notice that tells whether the engine runs.
fn engine_notice(state: &AppState) -> Element<'_, Message> {
    let studio = &state.dj;

    let underruns = studio.underruns();
    let (text_value, badge) = match studio.status() {
        crate::dj::EngineStatus::Ready if underruns > 0 => (
            format!("The audio engine is running ({underruns} underrun(s))."),
            theme::StatusBadge::Warning,
        ),
        crate::dj::EngineStatus::Ready => (
            "The audio engine is running.".to_string(),
            theme::StatusBadge::Success,
        ),
        crate::dj::EngineStatus::Unavailable(reason) => {
            (reason.clone(), theme::StatusBadge::Danger)
        }
    };

    let notice = container(text(text_value).size(11).color(badge.color()))
        .padding(6)
        .style(theme::badge_style(badge))
        .width(Length::Fill);

    let _ = studio.is_ready();

    // The status message of the last action.  It is not an error: it
    // tells the user what the studio did or why it could not do it.
    let status = match studio.last_notice() {
        Some(message) => container(text(message).size(11).color(TOKENS.info))
            .padding(6)
            .width(Length::Fill),
        None => container(text("").size(11)).width(Length::Fill),
    };

    let error = match studio.last_error() {
        Some(error) => container(text(error).size(11).color(TOKENS.danger))
            .padding(6)
            .width(Length::Fill),
        None => container(text("").size(11)).width(Length::Fill),
    };

    // The badge of the soft takeover: it names the controls of the
    // controller that wait for the value of the software (MIDI-007).
    let takeover = crate::panels::takeover::badge(state);

    row![notice, status, error, takeover].spacing(8).into()
}

// ---------------------------------------------------------------------------
// Mixer
// ---------------------------------------------------------------------------

/// The mixer in the middle of the studio.
fn mixer_view(state: &AppState) -> Element<'_, Message> {
    let body = column![
        container(text("MIXER").size(12).color(TOKENS.accent))
            .padding(4)
            .style(theme::deck_chip_style(TOKENS.accent)),
        harmonic_badge::harmonic_badge(state),
        harmonic_badge::match_button(state),
        ending_alerts(state),
        master_meter(state),
        crossfader_row(state),
        master_gain_row(state),
        cue_mix_row(state),
        cue_gain_row(state),
        panic_button(state),
    ]
    .spacing(10)
    .width(Length::Fixed(MIXER_BODY_WIDTH));

    container(body)
        .padding(MIXER_CARD_PADDING)
        .style(theme::deck_card_style(TOKENS.accent))
        .into()
}

/// The blend of the cue bus of the mixer.
///
/// The fader mixes what the headphones carry between the cued decks and
/// the master output: at the left the headphones carry the cue signal
/// only, at the right the master output only.
///
/// The button next to the fader splits the cue bus: the left channel of
/// the headphones carries the cue signal and the right channel carries
/// the master output, so that the DJ hears the cued deck and the room at
/// the same time.
fn cue_mix_row(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    let blend = slider(0.0..=1.0, mixer.cue_mix, move |value| {
        Message::Dj(DjMessage::SetCueMix(value))
    })
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.info))
    .width(Length::Fill);

    column![
        row![
            text("CUE MIX").size(9).color(TOKENS.text_muted),
            horizontal_space(),
            cue_split_button(state),
            text(format!("{:.0} %", mixer.cue_mix * 100.0))
                .size(9)
                .color(TOKENS.text_muted),
        ]
        .spacing(6),
        blend,
        // The direction of the fader: at the left the headphones carry
        // the cue signal only, at the right the master output only.
        text("CUE ↔ MST").size(8).color(TOKENS.text_subtle),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

/// The button that splits the cue bus.
///
/// The button sits next to the fader of the cue blend: it is lit while
/// the split runs and quiet while the headphones carry the normal blend
/// of the cue signal and the master signal.
fn cue_split_button(state: &AppState) -> Element<'_, Message> {
    let enabled = state.dj.mixer().cue_split_enabled;

    button(text("SPLIT").size(9).color(if enabled {
        TOKENS.background
    } else {
        TOKENS.text_muted
    }))
    .on_press(Message::Dj(DjMessage::ToggleCueSplit))
    .style(theme::cue_split_button_style(enabled))
    .width(Length::Fixed(56.0))
    .into()
}

/// The gain of the cue bus of the mixer.
///
/// The gain scales the cue bus, so the headphones can be turned down
/// without touching the master output of the room.
fn cue_gain_row(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    let gain = slider(
        0.0..=crate::dj::MAX_CUE_GAIN,
        mixer.cue_gain,
        move |value| Message::Dj(DjMessage::SetCueGain(value)),
    )
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.info))
    .width(Length::Fill);

    column![
        row![
            text("CUE GAIN").size(9).color(TOKENS.text_muted),
            horizontal_space(),
            text(format!("{:.0} %", mixer.cue_gain * 100.0))
                .size(9)
                .color(TOKENS.text_muted),
        ]
        .spacing(6),
        gain,
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

/// The crossfader of the mixer and the button that centres it.
fn crossfader_row(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    let crossfader = slider(0.0..=1.0, mixer.crossfader, move |value| {
        Message::Dj(DjMessage::SetCrossfader { value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.accent))
    .width(Length::Fill);

    let centre = button(text("CENTRE").size(9).color(TOKENS.text_muted))
        .on_press(Message::Dj(DjMessage::ResetCrossfader))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(62.0));

    column![
        row![
            text("A").size(10).color(TOKENS.deck_a),
            horizontal_space(),
            text("CROSSFADER").size(10).color(TOKENS.text_muted),
            horizontal_space(),
            text("B").size(10).color(TOKENS.deck_b),
        ]
        .spacing(6),
        crossfader,
        crossfader::curve_selector(state),
        centre,
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

/// The master gain of the mixer.
fn master_gain_row(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    let gain = slider(0.0..=1.0, mixer.master_gain, move |value| {
        Message::Dj(DjMessage::SetMasterGain { value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.accent))
    .width(Length::Fill);

    column![
        row![
            text("MASTER").size(10).color(TOKENS.text_muted),
            horizontal_space(),
            text(format!("{:.0} %", mixer.master_gain * 100.0))
                .size(10)
                .color(TOKENS.text_muted),
        ]
        .spacing(6),
        gain,
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

/// The panic mute button.
fn panic_button(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    button(
        text(if mixer.panic_mute {
            "PANIC MUTE ON"
        } else {
            "PANIC MUTE"
        })
        .size(12)
        .color(if mixer.panic_mute {
            TOKENS.background
        } else {
            TOKENS.danger
        }),
    )
    .on_press(Message::Dj(DjMessage::TogglePanicMute))
    .style(theme::panic_button_style(mixer.panic_mute))
    .width(Length::Fill)
    .into()
}
