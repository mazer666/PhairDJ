// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/hot_cues.rs — the hot cue pads of a deck.
//!
//! The eight pads of a deck stand in two banks of four: the first bank
//! holds the pads one to four, the second the pads five to eight.  Every
//! pad has its own colour: the colour of the pad is the colour of the
//! marker the pad draws on the waveform, so a DJ can tell the cue
//! points apart while the music plays.
//!
//! A pad that holds a cue point is filled with its colour; an empty pad
//! keeps the outline.  The small button next to a pad removes the cue
//! point of that pad.
//!
//! Under the pad stand two more small buttons: one carries the name the
//! user gave the pad ("Drop", "Vocal") and opens the edit of the name,
//! the other shows the colour of the pad and switches it to the next
//! colour of the palette.
//!
//! While a name is edited, a field below the banks takes the text of the
//! name; "Set" gives the pad that name, "x" leaves the name as it was.

use iced::widget::{button, column, row, text, text_input};
use iced::{Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, HOT_CUE_SLOTS};
use crate::theme::{self, TOKENS};

/// The number of pads in one bank of the hot cue pads.
///
/// The eight pads of a deck stand in two banks of four, so the pads of
/// the second bank keep the width of the first one.
const PAD_BANK_SIZE: usize = 4;

/// The width of the button that carries the name of a pad.
const LABEL_BUTTON_WIDTH: f32 = 38.0;

/// The width of the button that carries the colour of a pad.
const COLOR_BUTTON_WIDTH: f32 = 18.0;

/// The hot cue pads of a deck: two banks of four pads.
pub(super) fn hot_cue_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let mut banks: Vec<Element<'_, Message>> = Vec::with_capacity(HOT_CUE_SLOTS / PAD_BANK_SIZE);

    for bank in 0..HOT_CUE_SLOTS / PAD_BANK_SIZE {
        let mut pads: Vec<Element<'_, Message>> = Vec::with_capacity(PAD_BANK_SIZE);

        for offset in 0..PAD_BANK_SIZE {
            let slot = bank * PAD_BANK_SIZE + offset;
            pads.push(hot_cue_pad(state, index, slot));
        }

        banks.push(row(pads).spacing(6).into());
    }

    let mut sections: Vec<Element<'_, Message>> = vec![
        text("HOT CUE").size(10).color(TOKENS.text_muted).into(),
        column(banks).spacing(4).into(),
    ];

    // The field that takes the name of a pad appears while a name is
    // edited.
    if let Some(editor) = hot_cue_label_editor(state, index) {
        sections.push(editor);
    }

    column(sections)
        .spacing(6)
        .align_x(iced::Alignment::Start)
        .width(Length::Fill)
        .into()
}

/// One hot cue pad with the button that clears it.
fn hot_cue_pad(state: &AppState, index: u32, slot: usize) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let color = theme::hot_cue_color(slot);
    let armed = deck.has_hot_cue(slot);
    let name = deck.hot_cue_meta.label(slot);

    // The pad shows the name of the user, and the number of the pad when
    // the pad has no name.
    let pad_text = match name {
        Some(name) => name.to_string(),
        None => format!("{}", slot + 1),
    };
    let pad_text = truncate(&pad_text, 4);

    let pad = button(
        text(pad_text)
            .size(12)
            .color(if armed { TOKENS.background } else { color }),
    )
    .on_press(Message::Dj(DjMessage::HotCuePad {
        deck: index,
        slot: slot as u32,
    }))
    .style(theme::hot_cue_pad_style(color, armed))
    .width(Length::Fixed(38.0));

    let clear = button(
        text("x")
            .size(10)
            .color(if armed { color } else { TOKENS.text_subtle }),
    )
    .on_press(Message::Dj(DjMessage::ClearHotCue {
        deck: index,
        slot: slot as u32,
    }))
    .style(theme::hot_cue_clear_style(color))
    .width(Length::Fixed(20.0));

    // The button that opens the edit of the name of the pad.
    let label_button: Element<'_, Message> = if armed {
        button(text(truncate(name.unwrap_or(""), 4)).size(9).color(color))
            .on_press(Message::Dj(DjMessage::EditHotCueLabel {
                deck: index,
                slot: slot as u32,
            }))
            .style(theme::hot_cue_clear_style(color))
            .width(Length::Fixed(LABEL_BUTTON_WIDTH))
            .into()
    } else {
        button(text("name").size(9).color(TOKENS.text_subtle))
            .style(theme::hot_cue_clear_style(color))
            .width(Length::Fixed(LABEL_BUTTON_WIDTH))
            .into()
    };

    // The button that switches the colour of the pad to the next one.
    // The pad wears the colour the user chose; without a choice the
    // colour of the slot is worn.
    let pad_color = match deck.hot_cue_meta.color_slot(slot) {
        Some(color_slot) => theme::hot_cue_color(color_slot as usize),
        None => color,
    };
    let color_button: Element<'_, Message> = if armed {
        button(text("●").size(9).color(pad_color))
            .on_press(Message::Dj(DjMessage::CycleHotCueColor {
                deck: index,
                slot: slot as u32,
            }))
            .style(theme::hot_cue_clear_style(pad_color))
            .width(Length::Fixed(COLOR_BUTTON_WIDTH))
            .into()
    } else {
        button(text("○").size(9).color(TOKENS.text_subtle))
            .style(theme::hot_cue_clear_style(color))
            .width(Length::Fixed(COLOR_BUTTON_WIDTH))
            .into()
    };

    column![
        row![pad, clear].spacing(2),
        row![label_button, color_button].spacing(2),
    ]
    .spacing(2)
    .into()
}

/// The field that takes the name of a pad, while a name is edited.
///
/// The field is empty when the pad has no name yet.
fn hot_cue_label_editor(state: &AppState, index: u32) -> Option<Element<'_, Message>> {
    let deck = state.dj.deck(index);
    let slot = deck.hot_cue_meta.edited_slot()?;
    let text_in_edit = deck
        .hot_cue_meta
        .edit_text()
        .unwrap_or_default()
        .to_string();

    let field = text_input("Name of the pad", &text_in_edit)
        .on_input(move |text| Message::Dj(DjMessage::HotCueLabelChanged { deck: index, text }))
        .on_submit(Message::Dj(DjMessage::SetHotCueLabel {
            deck: index,
            slot: slot as u32,
            label: Some(text_in_edit.clone()),
        }))
        .size(11)
        .width(Length::Fixed(120.0));

    let label = if text_in_edit.trim().is_empty() {
        None
    } else {
        Some(text_in_edit)
    };

    let set = button(text("Set").size(10).color(TOKENS.text))
        .on_press(Message::Dj(DjMessage::SetHotCueLabel {
            deck: index,
            slot: slot as u32,
            label,
        }))
        .style(theme::hot_cue_clear_style(theme::hot_cue_color(slot)));

    let cancel = button(text("x").size(10).color(TOKENS.text_muted))
        .on_press(Message::Dj(DjMessage::EditHotCueLabel {
            deck: index,
            slot: slot as u32,
        }))
        .style(theme::hot_cue_clear_style(theme::hot_cue_color(slot)));

    Some(
        row![field, set, cancel]
            .spacing(4)
            .align_y(iced::Alignment::Center)
            .into(),
    )
}

/// The name of a pad, cut to the length that fits on the button.
///
/// A name that is too long is cut with an ellipsis, so the button keeps
/// its size and the name stays readable.
fn truncate(name: &str, length: usize) -> String {
    if name.chars().count() <= length {
        return name.to_string();
    }

    let mut cut: String = name.chars().take(length.saturating_sub(1)).collect();
    cut.push('…');
    cut
}
