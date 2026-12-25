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
//! keeps the outline.  The pad carries the number of the pad and the name
//! the user gave it; a pad without a name shows a dash, so the DJ sees
//! at once that the pad is free.
//!
//! Three small buttons stand under a pad:
//!
//!   * **Rename** opens the edit of the name of the pad,
//!   * **●** switches the colour of the pad to the next one,
//!   * **x** removes the cue point of the pad.
//!
//! The buttons are wide enough for their label: the word of the button
//! that renames the pad stays on one line, and the two signs beside it
//! stay readable.
//!
//! Only one name is edited at a time: the field that takes the name
//! stands under the banks and belongs to the pad the DJ asked for.  The
//! field of the pad is the only field of the panel, so the DJ never
//! types into two fields at once.  "Set" gives the pad that name, "x"
//! leaves the name as it was.

use iced::widget::{button, column, horizontal_space, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message, TextField};
use crate::dj::{DjMessage, HOT_CUE_SLOTS};
use crate::panels::field;
use crate::panels::labels::{label_padding, one_line, tool_padding};
use crate::theme::{self, TOKENS};

/// The number of pads in one bank of the hot cue pads.
///
/// The eight pads of a deck stand in two banks of four, so the pads of
/// the second bank keep the width of the first one.
const PAD_BANK_SIZE: usize = 4;

/// The width of the button that clears a hot cue point.
const CLEAR_BUTTON_WIDTH: f32 = 22.0;

/// The width of the button that switches the colour of a pad.
const COLOR_BUTTON_WIDTH: f32 = 22.0;

/// The width of the button that opens the edit of the name of a pad.
///
/// The button carries a word, so it needs more room than the two
/// buttons beside it, which carry a sign.
const RENAME_BUTTON_WIDTH: f32 = 42.0;

/// The height of the small buttons under a pad.
const TOOL_BUTTON_HEIGHT: f32 = 20.0;

/// The height of a pad.
const PAD_HEIGHT: f32 = 30.0;

/// The number of characters of the name of a pad that the pad shows.
const NAME_LENGTH: usize = 8;

/// The label of a pad that carries no name.
const EMPTY_NAME: &str = "—";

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
        column(banks).spacing(6).into(),
    ];

    // The field that takes the name of a pad appears while a name is
    // edited.  It is the only field of the panel.
    if let Some(editor) = hot_cue_label_editor(state, index) {
        sections.push(editor);
    }

    column(sections)
        .spacing(6)
        .align_x(iced::Alignment::Start)
        .width(Length::Fill)
        .into()
}

/// One hot cue pad with the three buttons under it.
fn hot_cue_pad(state: &AppState, index: u32, slot: usize) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let armed = deck.has_hot_cue(slot);
    let name = deck.hot_cue_meta.label(slot);

    // The pad wears the colour the user chose; without a choice the
    // colour of the slot is worn.
    let color = match deck.hot_cue_meta.color_slot(slot) {
        Some(color_slot) => theme::hot_cue_color(color_slot as usize),
        None => theme::hot_cue_color(slot),
    };

    // The pad shows the number of the pad and the name the user gave it.
    // A pad without a name shows a dash: the DJ sees that the pad is
    // free without opening it.
    let number = one_line(format!("{}", slot + 1)).size(12).color(if armed {
        TOKENS.background
    } else {
        color
    });

    let label = match name {
        Some(name) => name.to_string(),
        None => EMPTY_NAME.to_string(),
    };

    let name_text = one_line(truncate(&label, NAME_LENGTH))
        .size(10)
        .color(if armed {
            TOKENS.background
        } else {
            TOKENS.text_muted
        });

    let pad = button(row![number, name_text].spacing(4))
        .on_press(Message::Dj(DjMessage::HotCuePad {
            deck: index,
            slot: slot as u32,
        }))
        .style(theme::hot_cue_pad_style(color, armed))
        .padding(label_padding())
        .width(Length::Fill)
        .height(Length::Fixed(PAD_HEIGHT));

    // The button that opens the edit of the name of the pad.  The pad
    // whose name is edited wears the accent, so the DJ sees which pad
    // the field belongs to.
    let editing = deck.hot_cue_meta.edited_slot() == Some(slot);

    let rename_button = button(one_line("Rename").size(9).color(if editing {
        TOKENS.accent
    } else {
        TOKENS.text_subtle
    }))
    .on_press(Message::Dj(DjMessage::EditHotCueLabel {
        deck: index,
        slot: slot as u32,
    }));

    let rename = if editing {
        rename_button.style(theme::chip_button_style(true))
    } else {
        rename_button.style(theme::secondary_button_style())
    }
    .padding(tool_padding())
    .width(Length::Fixed(RENAME_BUTTON_WIDTH))
    .height(Length::Fixed(TOOL_BUTTON_HEIGHT));

    // The button that switches the colour of the pad to the next one.
    // The colour of a pad belongs to the track, so only a pad that holds
    // a cue point can wear another colour.
    let color_button: Element<'_, Message> = if armed {
        button(one_line("●").size(10).color(color))
            .on_press(Message::Dj(DjMessage::CycleHotCueColor {
                deck: index,
                slot: slot as u32,
            }))
            .style(theme::hot_cue_clear_style(color))
            .padding(tool_padding())
            .width(Length::Fixed(COLOR_BUTTON_WIDTH))
            .height(Length::Fixed(TOOL_BUTTON_HEIGHT))
            .into()
    } else {
        button(one_line("○").size(10).color(TOKENS.text_subtle))
            .style(theme::hot_cue_clear_style(color))
            .padding(tool_padding())
            .width(Length::Fixed(COLOR_BUTTON_WIDTH))
            .height(Length::Fixed(TOOL_BUTTON_HEIGHT))
            .into()
    };

    // The button that removes the cue point of the pad.
    let clear =
        button(
            one_line("x")
                .size(10)
                .color(if armed { color } else { TOKENS.text_subtle }),
        )
        .on_press(Message::Dj(DjMessage::ClearHotCue {
            deck: index,
            slot: slot as u32,
        }))
        .style(theme::hot_cue_clear_style(color))
        .padding(tool_padding())
        .width(Length::Fixed(CLEAR_BUTTON_WIDTH))
        .height(Length::Fixed(TOOL_BUTTON_HEIGHT));

    // The tools of the pad stand under it, on the right: the pad itself
    // keeps the whole width of its place in the bank.
    let tools = row![horizontal_space(), rename, color_button, clear]
        .spacing(2)
        .align_y(Alignment::Center);

    column![pad, tools].spacing(2).into()
}

/// The field that takes the name of a pad, while a name is edited.
///
/// The field is empty when the pad has no name yet.  Only one name is
/// edited at a time: the field belongs to the pad the DJ asked for.
fn hot_cue_label_editor(state: &AppState, index: u32) -> Option<Element<'_, Message>> {
    let deck = state.dj.deck(index);
    let slot = deck.hot_cue_meta.edited_slot()?;
    let text_in_edit = deck
        .hot_cue_meta
        .edit_text()
        .unwrap_or_default()
        .to_string();

    let placeholder = format!("Name of pad {}", slot + 1);

    let field = field::text_field(
        TextField::HotCueLabel { deck: index },
        text_input(&placeholder, &text_in_edit)
            .on_input(move |text| Message::Dj(DjMessage::HotCueLabelChanged { deck: index, text }))
            .on_submit(Message::Dj(DjMessage::SetHotCueLabel {
                deck: index,
                slot: slot as u32,
                label: Some(text_in_edit.clone()),
            }))
            .size(11)
            .width(Length::Fixed(160.0)),
    );

    let label = if text_in_edit.trim().is_empty() {
        None
    } else {
        Some(text_in_edit)
    };

    let set = button(one_line("Set").size(10).color(TOKENS.text))
        .on_press(Message::Dj(DjMessage::SetHotCueLabel {
            deck: index,
            slot: slot as u32,
            label,
        }))
        .style(theme::hot_cue_clear_style(theme::hot_cue_color(slot)))
        .padding(label_padding());

    let cancel = button(one_line("x").size(10).color(TOKENS.text_muted))
        .on_press(Message::Dj(DjMessage::EditHotCueLabel {
            deck: index,
            slot: slot as u32,
        }))
        .style(theme::hot_cue_clear_style(theme::hot_cue_color(slot)))
        .padding(label_padding());

    Some(
        row![field, set, cancel]
            .spacing(4)
            .align_y(iced::Alignment::Center)
            .into(),
    )
}

/// The name of a pad, cut to the length that fits on the pad.
///
/// A name that is too long is cut with an ellipsis, so the pad keeps its
/// size and the name stays readable.
fn truncate(name: &str, length: usize) -> String {
    if name.chars().count() <= length {
        return name.to_string();
    }

    let mut cut: String = name.chars().take(length.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_fits_stays_whole() {
        assert_eq!(truncate("Drop", 8), "Drop");
    }

    #[test]
    fn a_long_name_is_cut_with_an_ellipsis() {
        // The name of the pad must not push the number of the pad out of
        // the pad.
        assert_eq!(truncate("Vocal Intro", 8), "Vocal I…");
    }

    #[test]
    fn the_eight_pads_stand_in_two_banks_of_four() {
        assert_eq!(HOT_CUE_SLOTS, PAD_BANK_SIZE * 2);
    }

    #[test]
    fn the_rename_button_is_wide_enough_for_its_word() {
        // The width a character of the interface font takes at the size
        // of the label of the button.  The estimate is deliberately
        // generous: the test guards the button against a width that is
        // too small for its word, it does not measure the font.
        const CHARACTER_WIDTH: f32 = 6.0;
        const LABEL_PADDING: f32 = 4.0;

        let needed = "Rename".chars().count() as f32 * CHARACTER_WIDTH + LABEL_PADDING;

        assert!(
            RENAME_BUTTON_WIDTH >= needed,
            "the rename button is {RENAME_BUTTON_WIDTH} px wide, but the word needs {needed} px"
        );
    }
}
