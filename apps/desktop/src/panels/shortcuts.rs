// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/shortcuts.rs — the reference of the keyboard shortcuts.
//!
//! The panel shows every binding of the map the window read: the key
//! on the left, the action on the right, grouped the way a DJ thinks
//! — deck A, deck B, sampler, mixer and view.
//!
//! The map comes from the state of the window, so the reference always
//! shows the bindings that are really in force: the copy of the user
//! on top of the shipped map is part of it.
//!
//! The search field narrows the reference down to the bindings that fit
//! to the text: the key combination, the name of the action or the
//! intent string.  A group without a binding that fits is not shown.
//!
//! The button of a line rebinds the action: the next key the DJ presses
//! becomes its key, and the copy of the user is written with it.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use phairdj_core::config::keymap::{Binding, Intent, KeySpec};

use crate::app::{AppState, Message};
use crate::theme::{self, TOKENS};

/// The width of the column of the key combinations.
const KEY_COLUMN: f32 = 190.0;

/// The group a binding belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// The left-hand deck of the studio.
    DeckA,
    /// The right-hand deck of the studio.
    DeckB,
    /// The pads of the performance sampler.
    Sampler,
    /// The mixer of the studio and the view of the window.
    MixerAndView,
}

impl Category {
    /// The title of the group.
    pub fn title(self) -> &'static str {
        match self {
            Category::DeckA => "Deck A",
            Category::DeckB => "Deck B",
            Category::Sampler => "Sampler",
            Category::MixerAndView => "Mixer & View",
        }
    }

    /// The place of the group in the reference.
    ///
    /// The order is the one a DJ works in: the decks first, the sampler
    /// and the studio as a whole behind them.
    fn order(self) -> u8 {
        match self {
            Category::DeckA => 0,
            Category::DeckB => 1,
            Category::Sampler => 2,
            Category::MixerAndView => 3,
        }
    }
}

/// One line of the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    /// The key combination, as the DJ presses it.
    pub keys: String,
    /// The name of the action, as a DJ reads it.
    pub label: String,
    /// The intent string of the binding, in the vocabulary of the map.
    pub intent_text: String,
    /// The action the binding stands for.
    ///
    /// The action itself is needed for the rebinding: the button of the
    /// line names the action the DJ rebinds.
    pub intent: Intent,
}

/// A group of the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutGroup {
    /// The title of the group.
    pub title: &'static str,
    /// The lines of the group.
    pub shortcuts: Vec<Shortcut>,
}

/// The reference of the keyboard shortcuts.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let groups = groups(state.keymap.bindings(), &state.shortcuts_search);

    let mut content = column![
        text("Keyboard Shortcuts")
            .size(15)
            .color(TOKENS.text_bright),
        text("The bindings of the map this window read. Ctrl+/ opens and closes this reference.")
            .size(11)
            .color(TOKENS.text_muted),
        search_row(state),
    ]
    .spacing(4);

    if let Some(notice) = &state.shortcuts_notice {
        content = content.push(text(notice.clone()).size(11).color(TOKENS.text_muted));
    }

    if groups.is_empty() {
        content = content.push(
            text("No binding of the map fits to the search.")
                .size(12)
                .color(TOKENS.text_muted),
        );
    }

    for group in &groups {
        content = content.push(group_view(group, state));
    }

    scrollable(content.spacing(12).width(Length::Fill))
        .height(Length::Fill)
        .style(theme::scrollable_style())
        .into()
}

/// The row with the search field and the two buttons of the reference.
///
/// The search narrows the reference down; the reset releases the
/// changes of the user and brings the shipped bindings back.
fn search_row(state: &AppState) -> Element<'_, Message> {
    let search = text_input(
        "Search key, action or intent",
        state.shortcuts_search.as_str(),
    )
    .on_input(Message::ShortcutsSearchChanged)
    .style(theme::text_input_style())
    .width(Length::Fill);

    let clear = button("Clear")
        .on_press(Message::ClearShortcutsSearch)
        .style(theme::secondary_button_style());

    let reset = button("Reset all")
        .on_press(Message::ResetShortcuts)
        .style(theme::secondary_button_style());

    row![search, clear, reset].spacing(8).into()
}

/// The groups of the reference, built from the bindings of the map.
///
/// A group without a binding is not part of the reference: a heading
/// without a line under it would only take space.  The same holds for a
/// group whose bindings do not fit to the search.
pub fn groups(bindings: &[Binding], search: &str) -> Vec<ShortcutGroup> {
    let mut groups: Vec<(Category, Vec<Shortcut>)> = Vec::new();

    for binding in bindings {
        let shortcut = Shortcut {
            keys: key_combo(&binding.key),
            label: action_label(&binding.intent),
            intent_text: binding.intent.as_string(),
            intent: binding.intent,
        };

        if !fits_to_search(&shortcut, search) {
            continue;
        }

        let category = category_of(&binding.intent);

        match groups.iter_mut().find(|(group, _)| *group == category) {
            Some((_, lines)) => lines.push(shortcut),
            None => groups.push((category, vec![shortcut])),
        }
    }

    groups.sort_by_key(|(category, _)| category.order());

    groups
        .into_iter()
        .map(|(category, shortcuts)| ShortcutGroup {
            title: category.title(),
            shortcuts,
        })
        .collect()
}

/// True when a line of the reference fits to the search.
///
/// The search looks at the key combination, at the name of the action
/// and at the intent string; the text is read without regard to its
/// case.  An empty search fits to every line.
pub fn fits_to_search(shortcut: &Shortcut, search: &str) -> bool {
    let needle = search.trim().to_lowercase();

    if needle.is_empty() {
        return true;
    }

    shortcut.keys.to_lowercase().contains(&needle)
        || shortcut.label.to_lowercase().contains(&needle)
        || shortcut.intent_text.to_lowercase().contains(&needle)
}

/// The group an action belongs to.
fn category_of(intent: &Intent) -> Category {
    match intent {
        Intent::TogglePlay { deck }
        | Intent::JumpToCue { deck }
        | Intent::SetCue { deck }
        | Intent::Sync { deck }
        | Intent::ToggleLoop { deck }
        | Intent::ToggleLoop4 { deck }
        | Intent::ToggleSlip { deck }
        | Intent::ToggleQuantize { deck }
        | Intent::HotCue { deck, .. }
        | Intent::BeatJump { deck, .. }
        | Intent::VinylBrake { deck }
        | Intent::CloneDeck { deck } => match deck.letter() {
            'A' => Category::DeckA,
            _ => Category::DeckB,
        },
        Intent::TriggerSamplerPad { .. } => Category::Sampler,
        Intent::TogglePanicMute
        | Intent::ToggleCueSplit
        | Intent::ResetCrossfader
        | Intent::ToggleFocusedDeck
        | Intent::ZoomPhaseIn
        | Intent::ZoomPhaseOut
        | Intent::ToggleShortcutsHelp => Category::MixerAndView,
    }
}

/// The name of an action, as a DJ reads it.
///
/// The match is exhaustive: an action of the vocabulary that has no
/// name cannot be compiled, so a line of the reference never carries
/// an empty name.
pub fn action_label(intent: &Intent) -> String {
    match intent {
        Intent::TogglePlay { .. } => "Toggle Play / Pause".to_string(),
        Intent::JumpToCue { .. } => "Jump to Cue Point".to_string(),
        Intent::SetCue { .. } => "Set Cue Point".to_string(),
        Intent::Sync { .. } => "Sync to Other Deck".to_string(),
        Intent::ToggleLoop { .. } => "Toggle Auto Loop".to_string(),
        Intent::ToggleLoop4 { .. } => "Toggle 4-Beat Loop".to_string(),
        Intent::ToggleSlip { .. } => "Toggle Slip Mode".to_string(),
        Intent::ToggleQuantize { .. } => "Toggle Quantize".to_string(),
        Intent::HotCue { slot, .. } => format!("Hot Cue Pad {}", slot + 1),
        Intent::BeatJump { beats, .. } => format!("Beat Jump {beats:+}"),
        Intent::VinylBrake { .. } => "Vinyl Brake".to_string(),
        Intent::CloneDeck { .. } => "Instant Double to Other Deck".to_string(),
        Intent::TogglePanicMute => "Toggle Panic Mute".to_string(),
        Intent::ToggleCueSplit => "Toggle Split Cue".to_string(),
        Intent::ResetCrossfader => "Reset Crossfader".to_string(),
        Intent::ToggleFocusedDeck => "Switch Focused Deck".to_string(),
        Intent::ZoomPhaseIn => "Zoom Phase Waveform In".to_string(),
        Intent::ZoomPhaseOut => "Zoom Phase Waveform Out".to_string(),
        Intent::TriggerSamplerPad { pad } => format!("Sampler Pad {}", pad + 1),
        Intent::ToggleShortcutsHelp => "Toggle Shortcuts Reference".to_string(),
    }
}

/// The key combination of a binding, as the DJ presses it.
///
/// The modifiers come first, in the order of the keymap file, and the
/// key itself behind them: `Ctrl+Shift+M`.
pub fn key_combo(spec: &KeySpec) -> String {
    let mut parts: Vec<String> = Vec::new();

    if spec.control {
        parts.push("Ctrl".to_string());
    }
    if spec.alt {
        parts.push("Alt".to_string());
    }
    if spec.shift {
        parts.push("Shift".to_string());
    }
    if spec.command {
        parts.push("Cmd".to_string());
    }
    parts.push(key_name(&spec.key));

    parts.join("+")
}

/// The name of a key, as it is written on the key of the keyboard.
///
/// A letter is written in upper case, so that the badge of the line
/// reads like the key the DJ presses.
fn key_name(key: &str) -> String {
    let trimmed = key.trim();
    let mut characters = trimmed.chars();

    match (characters.next(), characters.next()) {
        (Some(letter), None) => letter.to_ascii_uppercase().to_string(),
        _ => trimmed.to_string(),
    }
}

/// The group of the reference, with its lines.
fn group_view(group: &ShortcutGroup, state: &AppState) -> Element<'static, Message> {
    let mut lines = column![text(group.title).size(13).color(TOKENS.text_bright)].spacing(3);

    for shortcut in &group.shortcuts {
        lines = lines.push(shortcut_row(shortcut, state));
    }

    column![lines].spacing(6).width(Length::Fill).into()
}

/// One line of the reference: the key, the action and the intent.
///
/// The button of the line rebinds the action.  While the action waits
/// for a key, the line asks for one and offers to stop the waiting.
fn shortcut_row(shortcut: &Shortcut, state: &AppState) -> Element<'static, Message> {
    let keys = container(
        text(shortcut.keys.clone())
            .size(11)
            .color(TOKENS.text_bright),
    )
    .padding(4)
    .style(theme::badge_style(theme::StatusBadge::Neutral))
    .width(Length::Fixed(KEY_COLUMN));

    let action = column![
        text(shortcut.label.clone()).size(12).color(TOKENS.text),
        text(shortcut.intent_text.clone())
            .size(10)
            .color(TOKENS.text_subtle),
    ]
    .spacing(1);

    let rebind = if state.shortcuts_rebind == Some(shortcut.intent) {
        column![
            text("press a key…").size(11).color(TOKENS.accent),
            button("Cancel")
                .on_press(Message::ShortcutsRebindCancelled)
                .style(theme::secondary_button_style()),
        ]
        .spacing(4)
        .align_x(Alignment::Center)
    } else {
        column![button("Rebind")
            .on_press(Message::ShortcutsRebindRequested(shortcut.intent))
            .style(theme::secondary_button_style()),]
        .spacing(4)
        .align_x(Alignment::Center)
    };

    row![keys, action, rebind]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}
