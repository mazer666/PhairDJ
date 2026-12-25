// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/shortcuts/summary.rs — the summary bar and the conflict
//! prompt of the reference of the keyboard shortcuts.
//!
//! The summary bar tells the DJ how many actions the map holds and how
//! many of them carry a change of the user or have no key at all.  The
//! three pills of the bar are filters: a click shows the lines that
//! fit to the filter.
//!
//! The numbers are counted over the whole vocabulary of the map, not
//! only over the lines that the search shows: the DJ must learn the
//! size of the problem before he narrows the reference down.
//!
//! The conflict prompt asks the DJ what shall happen to a key that
//! another action holds: the two actions exchange their keys, the
//! action that holds the key loses it, or the rebinding is called off.
//! The map of the user is written only after the DJ has answered.

use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Element, Length};

use phairdj_core::config::keymap::{Intent, Keymap};

use crate::app::{AppState, Message, ShortcutsFilter};
use crate::theme::{self, TOKENS};

/// The numbers of the reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShortcutCounts {
    /// The number of the actions of the vocabulary.
    pub total: usize,
    /// The number of the actions that carry a change of the user.
    pub custom: usize,
    /// The number of the actions that have no key.
    pub unbound: usize,
}

/// The numbers of the reference, counted over the live map.
///
/// The map that is in force and the map the application ships with are
/// both needed: an action differs from the shipped state when it lost
/// a key or when it got one the shipped map does not know.
pub fn counts(effective: &Keymap, shipped: &Keymap) -> ShortcutCounts {
    let mut counts = ShortcutCounts::default();

    for intent in Intent::all() {
        counts.total += 1;

        if effective.keys_of(intent).is_empty() {
            counts.unbound += 1;
        }

        if effective.is_customized(shipped, intent) {
            counts.custom += 1;
        }
    }

    counts
}

/// The bar with the numbers of the reference and the three filters.
///
/// A pill shows the number of the lines behind it and carries the
/// accent when it is the filter that is in force.
pub fn bar(state: &AppState) -> Element<'_, Message> {
    let counts = counts(state.keymap.core_map(), state.keymap.shipped_map());

    row![
        pill(state, ShortcutsFilter::All, counts.total),
        pill(state, ShortcutsFilter::Custom, counts.custom),
        pill(state, ShortcutsFilter::Unbound, counts.unbound),
    ]
    .spacing(6)
    .into()
}

/// One pill of the summary bar.
///
/// The pill is a filter: a click narrows the reference down to the
/// lines behind it.
fn pill(state: &AppState, filter: ShortcutsFilter, count: usize) -> Element<'_, Message> {
    let label = format!("{} ({count})", filter.label());
    let selected = state.shortcuts_filter == filter;

    button(text(label).size(10))
        .on_press(Message::ShortcutsFilterChanged(filter))
        .style(theme::chip_button_style(selected))
        .into()
}

/// The prompt that asks the DJ what shall happen to a held key.
///
/// The prompt is only there while a key waits for the decision; the
/// three answers are the three ways out of the conflict.
pub fn conflict_prompt(state: &AppState) -> Option<Element<'_, Message>> {
    let conflict = state.pending_shortcut_conflict.as_ref()?;

    let key = conflict.key.as_string();
    let holder = super::action_label(&conflict.holder);
    let target = super::action_label(&conflict.target);

    let headline = format!("{key} is bound to {holder} as well. Bind it to {target}?");

    let swap = button("SWAP keys")
        .on_press(Message::ShortcutsConflictSwap)
        .style(theme::secondary_button_style());

    let take = button(text(format!("TAKE (unbind {holder})")))
        .on_press(Message::ShortcutsConflictTake)
        .style(theme::secondary_button_style());

    let cancel = button("CANCEL")
        .on_press(Message::ShortcutsConflictCancel)
        .style(theme::secondary_button_style());

    let content = column![
        text(headline).size(12).color(TOKENS.text_bright),
        row![swap, take, cancel].spacing(6),
    ]
    .spacing(6)
    .align_x(Alignment::Start);

    Some(
        container(content)
            .padding(10)
            .style(theme::badge_style(theme::StatusBadge::Warning))
            .width(Length::Fill)
            .into(),
    )
}
