// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/drawer.rs — the drawer of a deck.
//!
//! A deck shows only what a DJ plays with.  The hot cue pads, the effect
//! rack, the loops, the beatgrid editor and the stems wait in the tabs of
//! the drawer, and the DJ opens the one he needs.  A drawer that stands
//! open is closed with the same click.
//!
//! The drawer lives under the transport of the deck, so the drawer grows
//! the deck downwards and never pushes the controls of the other deck out
//! of the frame.

use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::drawers::DeckDrawer;
use crate::theme::{self, TOKENS};

use super::beat_roll::beat_roll_row;
use super::fx::fx_rack;
use super::grid_edit::grid_edit_row;
use super::hot_cues::hot_cue_row;
use super::loops::loop_size_row;
use super::mixer;
use super::phrases::phrase_row;

/// The tabs of the drawer of a deck.
pub(super) fn drawer_tabs(state: &AppState, index: u32) -> Element<'_, Message> {
    let open = state.deck_drawer.get(index as usize).copied().flatten();

    let mut tabs: Vec<Element<'_, Message>> = Vec::with_capacity(DeckDrawer::ALL.len());

    for drawer in DeckDrawer::ALL {
        let active = open == Some(drawer);

        let tab = button(text(drawer.label()).size(9).color(if active {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::ToggleDeckDrawer {
            deck: index as usize,
            drawer,
        })
        .style(theme::chip_button_style(active))
        .width(Length::Fixed(64.0));

        tabs.push(tab.into());
    }

    row![row(tabs).spacing(4)]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// The body of the drawer of a deck.
///
/// The body is empty when no drawer stands open: the deck keeps the
/// space it needs for the controls a DJ plays with.
pub(super) fn drawer_body(state: &AppState, index: u32) -> Element<'_, Message> {
    let Some(drawer) = state.deck_drawer.get(index as usize).copied().flatten() else {
        return column![].width(Length::Fill).into();
    };

    let body: Element<'_, Message> = match drawer {
        DeckDrawer::Cues => hot_cue_row(state, index),
        DeckDrawer::Fx => fx_rack(state, index),
        DeckDrawer::Loops => column![
            loop_size_row(state, index),
            beat_roll_row(state, index),
            super::beat_jump_row(index),
            phrase_row(state, index),
        ]
        .spacing(6)
        .width(Length::Fill)
        .into(),
        DeckDrawer::Grid => column![grid_edit_row(index), super::reset_row(index),]
            .spacing(6)
            .width(Length::Fill)
            .into(),
        DeckDrawer::Stems => column![
            mixer::mode_row(state, index),
            mixer::separation_button(state, index),
            mixer::stems_notice_badge(state.dj.deck(index)),
            mixer::stems_row(state, index),
            mixer::trim_row(state, index),
            mixer::loudness_line(state, index),
            mixer::cue_row(state, index),
        ]
        .spacing(6)
        .width(Length::Fill)
        .into(),
    };

    column![body].width(Length::Fill).into()
}
