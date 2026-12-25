// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck.rs — one deck of the studio.
//!
//! A deck is the mirror image of the other one: the tempo strip stands at
//! the outer edge, the platter in the middle and the channel strip next
//! to the mixer.  Below the transport the tabs of the drawer wait, and
//! the drawer opens the secondary tools of the deck (the hot cue pads,
//! the effect rack, the loops, the beatgrid editor and the stems) when
//! the DJ asks for them.
//!
//! The deck does not scroll: everything that belongs to the performance
//! stands on one screen, and the tools that do not are one click away.
//!
//! Every control sends a message of the `dj` module; the view never
//! holds state and never talks to the engine.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, canvas, column, container, horizontal_space, row, text, Space};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::camelot;
use crate::dj::{DjMessage, BEAT_JUMP_BEATS, DECK_A};
use crate::platter::platter_view;
use crate::theme::{self, TOKENS};
use crate::waveform::WaveformProgram;

mod beat_roll;
pub(crate) mod channel;
mod drawer;
mod fx;
mod grid_edit;
mod header;
mod hot_cues;
mod level_meters;
mod loops;
mod mixer;
mod phrases;
pub(crate) mod tempo;

#[cfg(test)]
mod mixer_tests;

use header::{beat_and_time_row, deck_header};

/// The height of the waveform of a deck.
///
/// The waveform of a deck is an overview: a slim bar that shows the
/// whole track with its playhead, its cue points and its loops.  The
/// DJ reads the place of the track in the bar, and the bar leaves the
/// room of the deck to the controls that the DJ plays with.
pub(crate) const WAVEFORM_HEIGHT: f32 = 34.0;

/// The padding of the frame of the waveform of a deck.
const WAVEFORM_PADDING: f32 = 2.0;

/// The height of the header of a deck.
///
/// The header carries the name of the deck, the pill of the focus, the
/// button of the clone and the button of the transport.
const DECK_HEADER_HEIGHT: f32 = 24.0;

/// The height of the row with the beat counter and the time of a deck.
const DECK_READOUT_HEIGHT: f32 = 27.0;

/// The height of the row with the buttons of the transport.
const TRANSPORT_HEIGHT: f32 = 24.0;

/// The height of the tabs of the drawer of a deck.
const DRAWER_TABS_HEIGHT: f32 = 21.0;

/// The gap between the parts of a deck.
const DECK_SPACING: f32 = 6.0;

/// The number of gaps between the parts of a deck.
///
/// The column of a deck carries nine parts: the banner of a dropped
/// file, the header, the readouts of the deck, the performance row, the
/// transport, the overview of the waveform, the tabs of the drawer and
/// the body of the drawer.  Eight gaps stand between them.
const DECK_GAPS: f32 = 8.0;

/// The height of the column with the platter of a deck.
///
/// The column carries the title of the track and the wheel.  The times of
/// the track stand in the row of the readouts of the deck, so the column
/// keeps the height of the wheel alone.
pub(crate) const PLATTER_COLUMN_HEIGHT: f32 =
    TRACK_LINE_HEIGHT + DECK_SPACING + crate::platter::PLATTER_SIZE;

/// The height of the title of the track of a deck.
///
/// The title and the artist stand on one line each; the badge of the
/// key stands beside them.
const TRACK_LINE_HEIGHT: f32 = 36.0;

/// The height of the performance row of a deck.
///
/// The row is as high as the tallest of its parts: the tempo strip, the
/// column of the platter and the channel strip.  The row is the part of
/// the deck that the DJ plays with, so the parts beside it are built to
/// fit into it.
pub(crate) const PERFORMANCE_HEIGHT: f32 = taller(
    taller(PLATTER_COLUMN_HEIGHT, tempo::TEMPO_STRIP_HEIGHT),
    channel::CHANNEL_STRIP_HEIGHT,
);

/// The taller of two heights.
///
/// The helper keeps the budget of the studio readable and works in a
/// constant, which the method `max` of the standard library does not do
/// on every version of the compiler the project supports.
const fn taller(one: f32, other: f32) -> f32 {
    if one > other {
        one
    } else {
        other
    }
}

/// The height of the card of a deck.
///
/// The card is the sum of its parts: the header, the readouts of the
/// deck, the performance row, the transport, the overview of the
/// waveform and the tabs of the drawer.
pub(crate) const DECK_CARD_HEIGHT: f32 = DECK_CARD_PADDING * 2.0
    + DECK_HEADER_HEIGHT
    + DECK_READOUT_HEIGHT
    + PERFORMANCE_HEIGHT
    + TRANSPORT_HEIGHT
    + WAVEFORM_HEIGHT
    + WAVEFORM_PADDING * 2.0
    + DRAWER_TABS_HEIGHT
    + DECK_SPACING * DECK_GAPS;

/// The padding of the card of a deck.
pub(crate) const DECK_CARD_PADDING: f32 = 6.0;

/// The space between the parts of a deck.
///
/// The tempo strip, the platter and the channel strip stand next to each
/// other; the gap between them is the room in which the three parts stay
/// apart.
pub(crate) const DECK_PARTS_SPACING: f32 = 6.0;

/// The width of a deck.
///
/// The deck never becomes narrower than this: the tempo strip, the
/// platter and the channel strip keep their width, and the deck is the
/// sum of their widths, of the gaps between them and of the padding of
/// its card.  The row of the decks scrolls sideways when the window is
/// too narrow, so a deck is never squeezed until a label of it breaks.
pub(crate) const DECK_WIDTH: f32 = DECK_CARD_PADDING * 2.0
    + DECK_PARTS_SPACING * 2.0
    + tempo::TEMPO_STRIP_WIDTH
    + crate::platter::PLATTER_SIZE
    + channel::CHANNEL_STRIP_WIDTH;

/// One deck of the studio.
pub(super) fn deck_view(state: &AppState, index: u32) -> Element<'_, Message> {
    let accent = deck_accent(index);

    // A dragged file that would land on this deck marks the card: the
    // DJ sees the target before the file is let go of.
    let drop_target = state.drop_hover_deck == Some(index as usize);

    // The three parts of a deck.  Deck B shows them in the other order,
    // so that the two decks are the mirror image of each other.
    let tempo = tempo::tempo_strip(state, index);
    let channel = channel::channel_strip(state, index);
    let platter = column![track_line(state, index), platter_view(state, index),]
        .spacing(6)
        .align_x(Alignment::Center)
        .width(Length::Fill);

    let performance = if index == DECK_A {
        row![tempo, platter, channel]
    } else {
        row![channel, platter, tempo]
    }
    .spacing(DECK_PARTS_SPACING)
    .align_y(Alignment::Start)
    .width(Length::Fill);

    let body = column![
        drop_target_banner(state, index),
        deck_header(state, index),
        beat_and_time_row(state, index),
        performance,
        transport_row(state, index),
        waveform_view(state, index),
        drawer::drawer_tabs(state, index),
        drawer::drawer_body(state, index),
    ]
    .spacing(6)
    .width(Length::Fill);

    let card = container(body)
        .padding(DECK_CARD_PADDING)
        .width(Length::Fill);

    if drop_target {
        card.style(theme::deck_drop_target_style(accent)).into()
    } else {
        card.style(theme::deck_card_style(accent)).into()
    }
}

/// The banner that marks a deck as the target of a dropped file.
///
/// The banner only shows while a file the studio can load hovers over
/// the window; every other deck stays quiet.
fn drop_target_banner(state: &AppState, index: u32) -> Element<'_, Message> {
    if state.drop_hover_deck != Some(index as usize) {
        // No banner and no gap: the deck keeps its place in the studio.
        return Space::with_height(0.0).into();
    }

    let accent = deck_accent(index);

    container(
        text(format!("DROP FILE ON DECK {}", index + 1))
            .size(11)
            .color(TOKENS.background),
    )
    .padding(6)
    .style(theme::drop_target_banner_style(accent))
    .width(Length::Fill)
    .into()
}

/// The colour of a deck.
pub(super) fn deck_accent(index: u32) -> iced::Color {
    if index == DECK_A {
        TOKENS.deck_a
    } else {
        TOKENS.deck_b
    }
}

/// The title and the artist of the track on a deck.
fn track_line(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);

    let title = if deck.is_loaded() {
        deck.title.clone()
    } else {
        "No track loaded".to_string()
    };

    // The badge of the key of the track: the code of the Camelot wheel
    // and the name of the library.  A track without a key shows nothing,
    // so the deck never claims a key it does not know.
    let key: Element<'_, Message> = match deck.key.as_deref().and_then(camelot::badge) {
        Some(label) => container(text(label).size(10).color(TOKENS.info))
            .padding(3)
            .style(theme::deck_chip_style(TOKENS.info))
            .into(),
        None => container(text("").size(10)).into(),
    };

    column![
        row![
            text(title).size(14).color(TOKENS.text_bright),
            horizontal_space(),
            key,
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        text(deck.artist.clone()).size(11).color(TOKENS.text_muted),
    ]
    .spacing(2)
    .width(Length::Fill)
    .into()
}

/// The row with the cue buttons of the transport.
fn transport_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let cue_set = button(text("CUE SET").size(10))
        .on_press(Message::Dj(DjMessage::SetCue { deck: index }))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    let cue_jump = button(text("CUE JUMP").size(10))
        .on_press(Message::Dj(DjMessage::JumpToCue { deck: index }))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    // The slip mode: while it is engaged the deck keeps a hidden
    // playhead that advances with the material, and the waveform shows
    // it as the ghost playhead.  The button latches while the mode is
    // engaged.
    let slip = button(text("SLIP").size(10).color(if deck.slip_enabled {
        TOKENS.background
    } else {
        accent
    }))
    .on_press(Message::Dj(DjMessage::ToggleSlip { deck: index }))
    .style(theme::toggle_button_style(deck.slip_enabled, accent))
    .width(Length::Fixed(52.0));

    // The quantize mode: while it is engaged the hot cue points, the
    // auto loop and the beat-rolls of the deck land on the beats of its
    // beatgrid (DECK-003, DECK-004).  The pill is a small one: the
    // transport row is already busy.
    let quantize = button(text("Q").size(10).color(if deck.quantize_enabled {
        TOKENS.background
    } else {
        accent
    }))
    .on_press(Message::Dj(DjMessage::ToggleQuantize { deck: index }))
    .style(theme::toggle_button_style(deck.quantize_enabled, accent))
    .width(Length::Fixed(30.0));

    // The vinyl brake: the hand on the platter of a real turntable
    // stops the record by touching it.  The button starts the ramp that
    // brings the deck to a stop and pauses it.  The pill latches while
    // the ramp runs.
    let brake = button(text("BRAKE").size(10).color(if deck.vinyl_braking {
        TOKENS.background
    } else {
        TOKENS.warning
    }))
    .on_press(Message::Dj(DjMessage::VinylBrake(index)))
    .style(theme::toggle_button_style(
        deck.vinyl_braking,
        TOKENS.warning,
    ))
    .width(Length::Fixed(56.0));

    row![cue_set, cue_jump, slip, quantize, brake]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

/// The row with the beat jumps of a deck.
///
/// The four buttons move the deck by four, one, one and four beats of
/// the beatgrid of the track, so the deck always lands on a beat of the
/// grid (DECK-002, BPM-007).
pub(super) fn beat_jump_row(index: u32) -> Element<'static, Message> {
    let mut buttons: Vec<Element<'static, Message>> = Vec::with_capacity(BEAT_JUMP_BEATS.len());

    for beats in BEAT_JUMP_BEATS {
        let label = format!("{beats:+}B");

        let button = button(text(label).size(10))
            .on_press(Message::Dj(DjMessage::BeatJump {
                deck: index as usize,
                beats,
            }))
            .style(theme::secondary_button_style())
            .width(Length::Fixed(46.0));

        buttons.push(button.into());
    }

    row![
        text("BEAT JUMP").size(10).color(TOKENS.text_muted),
        row(buttons).spacing(4),
        horizontal_space(),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The row that puts the deck back to its neutral state.
///
/// The three buttons are the way back from a mistake during a set:
/// the tempo, the filter and the equaliser of the deck are the
/// controls that are moved most often.
pub(super) fn reset_row(index: u32) -> Element<'static, Message> {
    let tempo = button(text("RESET TEMPO").size(9))
        .on_press(Message::Dj(DjMessage::ResetTempo(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    let filter = button(text("RESET FILTER").size(9))
        .on_press(Message::Dj(DjMessage::ResetFilter(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    let equaliser = button(text("RESET EQ").size(9))
        .on_press(Message::Dj(DjMessage::ResetDeckEq(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    row![tempo, filter, equaliser]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

/// The waveform of a deck.
fn waveform_view(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);

    // The beatgrid of the file may use another sample rate than the
    // engine; the ticks are placed in seconds, so both fit together.
    let beatgrid_sample_rate = if deck.sample_rate > 0 {
        deck.sample_rate
    } else {
        state.dj.sample_rate()
    };

    let program = WaveformProgram {
        deck: index,
        peaks: deck.peaks.clone(),
        position_frames: deck.position_frames,
        total_frames: deck.total_frames,
        cue_frame: deck.cue_frame,
        hot_cues: deck.hot_cues,
        // The names and the colours the user gave to the pads; the
        // waveform draws them on the markers of the pads.
        hot_cue_labels: deck.hot_cue_meta.labels.clone(),
        hot_cue_colors: deck.hot_cue_meta.colors,
        bpm: deck.bpm,
        first_beat_frame: deck.first_beat_frame,
        beatgrid_sample_rate,
        total_seconds: deck.total_seconds(state.dj.sample_rate()),
        // The ghost playhead is only shown while the slip mode runs.
        slip_frame: if deck.slip_enabled {
            Some(deck.slip_frame)
        } else {
            None
        },
        // The sections of the track, drawn as flags along the top
        // edge of the waveform (BPM-004).
        phrases: state.dj.phrases(index).to_vec(),
        // The loop that runs on the deck: its region is shaded on the
        // waveform, so the DJ sees the loop without reading the pads.
        loop_region: state.dj.active_loop_region(index),
        loop_enabled: deck.loop_enabled,
        // A beat-roll is a loop as well, but it wears another colour on
        // the waveform.
        is_beat_roll: deck.beat_roll_beats.is_some(),
    };

    container(
        canvas(program)
            .width(Length::Fill)
            .height(Length::Fixed(WAVEFORM_HEIGHT)),
    )
    .padding(2)
    .style(theme::meter_style())
    .width(Length::Fill)
    .into()
}
