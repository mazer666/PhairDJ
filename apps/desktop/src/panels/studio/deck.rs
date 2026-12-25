// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck.rs — one deck of the studio.
//!
//! The deck carries the track, the transport, the tempo, the waveform,
//! the hot cue pads, the auto loop, the effect rack, the mixer strip,
//! the filter and the fader.  Every control sends a message of the
//! `dj` module; the view never holds state and never talks to the
//! engine.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.
//!
//! The deck is split into parts: the hot cue pads, the auto loop, the
//! effect rack and the mixer strip live in their own files, so that
//! every file of the studio stays readable.

use iced::widget::{button, canvas, column, container, horizontal_space, row, slider, text, Space};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::camelot;
use crate::dj::{filter_is_flat, filter_readout, DjMessage, BEAT_JUMP_BEATS, DECK_A};
use crate::platter::platter_view;
use crate::theme::{self, TOKENS};
use crate::waveform::WaveformProgram;

mod beat_roll;
mod fx;
mod header;
mod hot_cues;
mod level_meters;
mod loops;
mod mixer;
mod phrases;

#[cfg(test)]
mod mixer_tests;

use beat_roll::beat_roll_row;
use fx::fx_rack;
use header::{beat_and_time_row, deck_header};
use hot_cues::hot_cue_row;
use level_meters::channel_meters;
use loops::loop_size_row;
use mixer::mixer_controls;
use phrases::phrase_row;

/// The height of the waveform of a deck.
const WAVEFORM_HEIGHT: f32 = 116.0;

/// One deck of the studio.
pub(super) fn deck_view(state: &AppState, index: u32) -> Element<'_, Message> {
    let accent = deck_accent(index);

    // A dragged file that would land on this deck marks the card: the
    // DJ sees the target before the file is let go of.
    let drop_target = state.drop_hover_deck == Some(index as usize);

    let body = column![
        drop_target_banner(state, index),
        deck_header(state, index),
        beat_and_time_row(state, index),
        row![
            platter_view(state, index),
            column![track_line(state, index), transport_row(state, index),]
                .spacing(8)
                .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Start)
        .width(Length::Fill),
        hot_cue_row(state, index),
        loop_size_row(state, index),
        beat_roll_row(state, index),
        beat_jump_row(index),
        tempo_row(state, index),
        reset_row(index),
        fx_rack(state, index),
        waveform_view(state, index),
        phrase_row(state, index),
        mixer_controls(state, index),
        filter_row(state, index),
        fader_row(state, index),
    ]
    .spacing(8)
    .width(Length::Fill);

    let card = container(body).padding(12).width(Length::Fill);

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

    row![cue_set, cue_jump, slip, quantize]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

/// The row with the tempo of the deck, the sync button and the nudges.
fn tempo_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let bpm = if deck.bpm > 0.0 {
        format!("{:.1} BPM", deck.bpm)
    } else {
        "BPM unknown".to_string()
    };

    let percentage = format!("{:.1} %", deck.tempo_ratio * 100.0);

    // The tempo fader covers the pitch range of the deck: a narrow
    // range gives the fine beatmatching, a wide range reaches the
    // tracks that are far apart in tempo.
    let (fader_min, fader_max) = deck.fader_bounds();

    let halve = button(text("½×").size(10))
        .on_press(Message::Dj(DjMessage::HalveBpm { deck: index }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(30.0));

    let double = button(text("2×").size(10))
        .on_press(Message::Dj(DjMessage::DoubleBpm { deck: index }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(30.0));

    // The nudge of the beatgrid: the two buttons move the first beat of
    // the grid a little to the left or to the right.  They are the fine
    // correction of a grid that is a little off.
    let nudge_grid_back = button(text("<").size(10))
        .on_press(Message::Dj(DjMessage::NudgeBeatgrid {
            deck: index as usize,
            delta_ms: -crate::dj::BEATGRID_NUDGE_MS,
        }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(26.0));

    let nudge_grid_forward = button(text(">").size(10))
        .on_press(Message::Dj(DjMessage::NudgeBeatgrid {
            deck: index as usize,
            delta_ms: crate::dj::BEATGRID_NUDGE_MS,
        }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(26.0));

    // The tap tempo: the user taps the beat of the track and the studio
    // reads the tempo out of the gaps between the taps.
    let tap = button(text("TAP").size(10))
        .on_press(Message::Dj(DjMessage::TapBpm(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(40.0));

    // The sync of the deck: the button latches while the deck follows
    // the other deck, so the DJ sees at a glance that the two decks
    // are locked (DECK-005).
    let sync = button(text("SYNC").size(10).color(if deck.sync_locked {
        TOKENS.background
    } else {
        accent
    }))
    .on_press(Message::Dj(DjMessage::SyncDeck(index as usize)))
    .style(theme::toggle_button_style(deck.sync_locked, accent))
    .width(Length::Fixed(56.0));

    // The key lock (master tempo): with the lock engaged the tempo
    // fader changes the tempo of the track without changing its musical
    // key (DECK-006).  The button stays latched in the colour of the
    // deck while the lock is engaged.
    let key_lock = button(text("KEY LOCK").size(10).color(if deck.key_lock {
        TOKENS.background
    } else {
        accent
    }))
    .on_press(Message::Dj(DjMessage::ToggleKeyLock(index as usize)))
    .style(theme::toggle_button_style(deck.key_lock, accent))
    .width(Length::Fixed(70.0));

    // The button that switches the range of the tempo fader.
    let range = button(
        text(format!("±{:.0}%", deck.pitch_range_pct))
            .size(10)
            .color(accent),
    )
    .on_press(Message::Dj(DjMessage::CyclePitchRange { deck: index }))
    .style(theme::secondary_button_style())
    .width(Length::Fixed(52.0));

    let slider_widget = slider(fader_min..=fader_max, deck.fader_position(), move |ratio| {
        Message::Dj(DjMessage::SetTempo { deck: index, ratio })
    })
    .step(0.001_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fill);

    let nudge_down = button(text("-").size(12))
        .on_press(Message::Dj(DjMessage::NudgeTempo {
            deck: index,
            delta: -crate::dj::TEMPO_NUDGE,
        }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(28.0));

    let nudge_up = button(text("+").size(12))
        .on_press(Message::Dj(DjMessage::NudgeTempo {
            deck: index,
            delta: crate::dj::TEMPO_NUDGE,
        }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(28.0));

    // A speed outside of the pitch range is shown at the end of the
    // fader; the label says so, so the position is never a surprise.
    let beyond: Element<'_, Message> = if deck.is_outside_pitch_range() {
        text(format!("beyond ±{:.0}%", deck.pitch_range_pct))
            .size(9)
            .color(TOKENS.warning)
            .into()
    } else {
        text("").size(9).color(TOKENS.text_subtle).into()
    };

    column![
        row![
            text(bpm).size(11).color(TOKENS.text),
            tap,
            halve,
            double,
            nudge_grid_back,
            nudge_grid_forward,
            sync,
            range,
            key_lock,
            horizontal_space(),
            text(percentage).size(11).color(TOKENS.text_muted),
        ]
        .spacing(8),
        row![nudge_down, slider_widget, nudge_up].spacing(6),
        beyond,
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

/// The row with the beat jumps of a deck.
///
/// The four buttons move the deck by four, one, one and four beats of
/// the beatgrid of the track, so the deck always lands on a beat of the
/// grid (DECK-002, BPM-007).
fn beat_jump_row(index: u32) -> Element<'static, Message> {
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
fn reset_row(index: u32) -> Element<'static, Message> {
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

/// The bipolar filter of a deck.
///
/// The readout names what the filter really does: a flat filter, a
/// low-pass or a high-pass with its corner frequency.  The button next
/// to the knob puts the filter back into the bypass position with one
/// click, without the DJ having to hunt for the row of the resets.
fn filter_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let filter_slider = slider(-1.0..=1.0, deck.filter, move |value| {
        Message::Dj(DjMessage::SetFilter { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fill);

    let readout = text(filter_readout(deck.filter))
        .size(10)
        .color(if filter_is_flat(deck.filter) {
            TOKENS.text_muted
        } else {
            TOKENS.text
        })
        .width(Length::Fixed(80.0));

    let reset = button(text("RST").size(9).color(TOKENS.text_muted))
        .on_press(Message::Dj(DjMessage::ResetFilter(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(40.0));

    row![
        text("FILTER").size(10).color(TOKENS.text_muted),
        filter_slider,
        readout,
        reset,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The channel fader, the level bars of the channel and the LED of its clip.
///
/// The meter stands right next to the fader: the fader is what the DJ
/// moves, the meter is what tells him why.  The LED of the clip burns
/// while a peak of the channel reached the full scale, and a click
/// acknowledges the clip.
fn fader_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let fader = slider(0.0..=1.0, deck.fader, move |value| {
        Message::Dj(DjMessage::SetFader { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fill);

    column![
        row![
            text("FADER").size(10).color(TOKENS.text_muted),
            horizontal_space(),
            text(format!("{:.0} %", deck.fader * 100.0))
                .size(10)
                .color(TOKENS.text_muted),
        ]
        .spacing(6),
        row![fader, channel_meters(state, index)]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}
