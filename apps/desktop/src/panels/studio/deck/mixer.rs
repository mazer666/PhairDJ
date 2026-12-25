// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/mixer.rs — the mixer strip of a deck.
//!
//! The strip of a deck either shows the three bands of the equaliser
//! or the four separated stems.  The two buttons at the top switch
//! between them; the choice belongs to the deck, so deck A and deck B
//! can show different things at the same time.
//!
//! Every stem has its own fader and its own mute.  A muted stem is
//! played with the gain zero, whatever its fader says.
//!
//! The strip also carries the badge of the clip of the channel: it
//! burns while a peak of that channel reached the full scale, and a
//! click acknowledges the clip.

use iced::widget::{button, column, container, row, slider, text};
use iced::{Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{
    trim_label, DeckState, DjMessage, MixerMode, MAX_TRIM, MIN_TRIM, NO_STEMS_NOTICE, STEM_COUNT,
    STEM_NAMES,
};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// True when the stem faders of a deck may be used.
///
/// The stem faders are only live when the engine really holds the
/// stems of the track.  A deck without stems shows the faders greyed
/// out and a badge that says why, so the interface never promises a
/// control that cannot change the sound (QA-003).
pub(super) fn stems_are_live(deck: &DeckState) -> bool {
    deck.has_stems
}

/// The mixer strip of a deck.
pub(super) fn mixer_controls(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);

    let body = match deck.mixer_mode {
        MixerMode::Eq => column![equaliser_row(state, index)].spacing(4),
        MixerMode::Stems => column![stems_row(state, index)].spacing(4),
    };

    column![
        trim_row(state, index),
        loudness_line(state, index),
        mode_row(state, index),
        cue_row(state, index),
        clip_row(state, index),
        body
    ]
    .spacing(6)
    .width(Length::Fill)
    .into()
}

/// The channel trim of the deck: the gain in front of the fader.
///
/// The row shows the trim as a decibel value and offers the way back
/// to 0 dB with one click, so the DJ can hear the room again after a
/// loud track.
fn trim_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);
    let trim = deck.trim;

    let trim_slider = slider(MIN_TRIM..=MAX_TRIM, trim, move |value| {
        Message::Dj(DjMessage::SetTrim { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fill);

    let readout = text(trim_label(trim))
        .size(10)
        .color(TOKENS.text)
        .width(Length::Fixed(58.0));

    let reset = button(text("0dB").size(9).color(TOKENS.text))
        .on_press(Message::Dj(DjMessage::ResetDeckTrim(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(44.0));

    // The button is quiet when the track was never measured: there is
    // no level to match to the target.
    let measured = deck.loudness.is_measured();
    let auto_gain = button(text("AUTO").size(9).color(if measured {
        TOKENS.text
    } else {
        TOKENS.text_subtle
    }))
    .on_press(Message::Dj(DjMessage::AutoGainTrim(index)))
    .style(theme::secondary_button_style())
    .width(Length::Fixed(46.0));

    row![
        text("TRIM").size(9).color(TOKENS.text_muted),
        trim_slider,
        readout,
        reset,
        auto_gain,
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The measured loudness of the track on the deck.
///
/// The line is empty when the track was never measured: the interface
/// never shows a level that was not measured.
fn loudness_line(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let label = deck.loudness.label();

    if label == "—" {
        return row![].width(Length::Fill).into();
    }

    row![text(label).size(10).color(TOKENS.text_muted)]
        .width(Length::Fill)
        .into()
}

/// The button that puts the deck into the headphones (AUDIO-009).
///
/// The button is a toggle: a cued deck is heard in the headphones
/// before its channel fader, so the DJ can search for the next track
/// without the room hearing it.
fn cue_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let cue = button(
        text(if deck.cue_enabled {
            "PFL / CUE ON"
        } else {
            "PFL / CUE"
        })
        .size(10)
        .color(if deck.cue_enabled {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }),
    )
    .on_press(Message::Dj(DjMessage::ToggleDeckCue(index as usize)))
    .style(theme::toggle_button_style(deck.cue_enabled, accent))
    .width(Length::Fill);

    row![text("PFL").size(9).color(TOKENS.text_muted), cue,]
        .spacing(6)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// The row that shows the clip of the channel of the deck.
///
/// The badge of the row is the LED of the channel: it burns while a
/// clip of that channel is latched and a click acknowledges the clip.
fn clip_row(state: &AppState, index: u32) -> Element<'_, Message> {
    row![clip_badge(state, index)]
        .spacing(6)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// The badge of the clip of the channel of the deck.
///
/// The badge is a button: a click acknowledges the clip of the channel,
/// the badge goes dark and the counter starts at zero again.  While a
/// clip is latched the badge names the number of the clips since the
/// last reset.
fn clip_badge(state: &AppState, index: u32) -> Element<'_, Message> {
    let channel = index as usize;
    let latched = state.dj.deck_clip_latch_remaining(channel) > 0.0;
    let events = state.dj.deck_clip_events(channel);

    let label = if events > 0 {
        format!("CLIP ×{events}")
    } else {
        "CLIP".to_string()
    };

    let color = if latched {
        TOKENS.background
    } else {
        TOKENS.text_subtle
    };

    button(text(label).size(8).color(color))
        .on_press(Message::Dj(DjMessage::ResetDeckClipLatch(channel)))
        .style(theme::meter_clip_button_style(latched))
        .into()
}

/// The row that switches the mixer strip between equaliser and stems.
fn mode_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let equaliser = button(
        text("EQ")
            .size(10)
            .color(if deck.mixer_mode == MixerMode::Eq {
                TOKENS.background
            } else {
                TOKENS.text_muted
            }),
    )
    .on_press(Message::Dj(DjMessage::SetMixerMode {
        deck: index,
        mode: MixerMode::Eq,
    }))
    .style(theme::toggle_button_style(
        deck.mixer_mode == MixerMode::Eq,
        accent,
    ))
    .width(Length::Fixed(52.0));

    let stems = button(
        text("STEMS")
            .size(10)
            .color(if deck.mixer_mode == MixerMode::Stems {
                TOKENS.background
            } else {
                TOKENS.text_muted
            }),
    );
    // The button only works when the deck really plays separated
    // stems; otherwise it stays greyed out.
    let stems = if stems_are_live(deck) {
        stems.on_press(Message::Dj(DjMessage::SetMixerMode {
            deck: index,
            mode: MixerMode::Stems,
        }))
    } else {
        stems
    };
    let stems = stems
        .style(theme::toggle_button_style(
            deck.mixer_mode == MixerMode::Stems,
            accent,
        ))
        .width(Length::Fixed(72.0));

    let mut parts: Vec<Element<'_, Message>> = vec![
        text("MIXER").size(10).color(TOKENS.text_muted).into(),
        equaliser.into(),
        stems.into(),
    ];

    if !stems_are_live(deck) {
        // The deck has no separated stems: the button starts the
        // separation and the badge names the state.
        parts.push(separation_button(state, index));
        parts.push(stems_notice_badge(deck));
    }

    row(parts)
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// The button that separates the track of a deck into its stems.
///
/// While the separation runs the button says so and stays quiet: a
/// second separation of the same track would only cost time.  A deck
/// without a track has nothing to separate, so its button stays quiet
/// as well.
fn separation_button(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);

    if deck.stems_separating {
        return button(text("SEPARATING…").size(9).color(TOKENS.text_subtle))
            .style(theme::secondary_button_style())
            .width(Length::Fixed(112.0))
            .into();
    }

    if !deck.is_loaded() {
        return button(text("SEPARATE STEMS").size(9).color(TOKENS.text_subtle))
            .style(theme::secondary_button_style())
            .width(Length::Fixed(112.0))
            .into();
    }

    button(text("SEPARATE STEMS").size(9).color(TOKENS.background))
        .on_press(Message::Dj(DjMessage::SeparateStems(index as usize)))
        .style(theme::primary_button_style())
        .width(Length::Fixed(112.0))
        .into()
}

/// The badge that names the state of the stems of a deck.
///
/// The badge shows the reason of a failed separation when there is one;
/// otherwise it says that the deck has no stems yet.
fn stems_notice_badge(deck: &DeckState) -> Element<'_, Message> {
    let (label, color) = match deck.stems_notice.as_deref() {
        Some(notice) => (notice, TOKENS.warning),
        None => (NO_STEMS_NOTICE, TOKENS.text_muted),
    };

    container(text(label).size(9).color(color))
        .padding(3)
        .style(theme::badge_style(theme::StatusBadge::Warning))
        .into()
}

/// The three bands of the equaliser and their kill buttons.
fn equaliser_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let names = ["LOW", "MID", "HIGH"];
    let mut columns: Vec<Element<'_, Message>> = Vec::new();

    for band in 0..3u32 {
        let gain = deck.eq_gain(band);
        let killed = deck.eq_kill[band as usize];

        let band_slider = slider(0.0..=2.0, gain, move |value| {
            Message::Dj(DjMessage::SetEq {
                deck: index,
                band,
                gain: value,
            })
        })
        .step(0.01_f32)
        .style(theme::slider_style(accent))
        .width(Length::Fill);

        let kill = button(text(names[band as usize]).size(9).color(if killed {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::Dj(DjMessage::ToggleEqKill { deck: index, band }))
        .style(theme::toggle_button_style(killed, accent))
        .width(Length::Fill);

        columns.push(
            column![
                kill,
                band_slider,
                text(format!("{:.2}", gain))
                    .size(9)
                    .color(TOKENS.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill)
            .into(),
        );
    }

    row(columns).spacing(6).width(Length::Fill).into()
}

/// The four separated stems with their faders and their mutes.
///
/// A stem that the engine does not hold gets no fader at all: a fader
/// that cannot change the sound would be a promise the interface cannot
/// keep.
fn stems_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let live = stems_are_live(deck);

    let mut columns: Vec<Element<'_, Message>> = Vec::with_capacity(STEM_COUNT);

    for (stem, name) in STEM_NAMES.iter().enumerate() {
        let color = theme::stem_color(stem);
        let gain = deck.stem_gain(stem);
        let muted = deck.is_stem_muted(stem);

        let mute = button(text("MUTE").size(9).color(if muted {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }));
        let mute = if live {
            mute.on_press(Message::Dj(DjMessage::ToggleStemMute {
                deck: index,
                stem: stem as u32,
            }))
        } else {
            mute
        };
        let mute = mute
            .style(theme::toggle_button_style(muted, color))
            .width(Length::Fill);

        let fader: Element<'_, Message> = if live {
            slider(0.0..=1.5, gain, move |value| {
                Message::Dj(DjMessage::SetStemGain {
                    deck: index,
                    stem: stem as u32,
                    gain: value,
                })
            })
            .step(0.01_f32)
            .style(theme::slider_style(color))
            .width(Length::Fill)
            .into()
        } else {
            container(text("—").size(11).color(TOKENS.text_subtle))
                .width(Length::Fill)
                .into()
        };

        columns.push(
            column![
                text(*name).size(9).color(color),
                mute,
                fader,
                text(if live {
                    format!("{:.2}", gain)
                } else {
                    "—".to_string()
                })
                .size(9)
                .color(TOKENS.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill)
            .into(),
        );
    }

    row(columns).spacing(6).width(Length::Fill).into()
}
