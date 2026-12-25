// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/shortcuts.rs — the reference of the keyboard shortcuts.
//!
//! The reference is a panel of the window: the `KEYS` button of the
//! header and the shortcut `Ctrl+/` open it and close it again.
//!
//! The panel the DJ came from is remembered, so that closing the
//! reference brings him back to the panel he was working in.
//!
//! The reference is also the place where the keys are rebound: the
//! button of a line arms the action, the next key press becomes its
//! binding, and the copy of the user is written with it.

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::{Intent, RevertOutcome};

use super::keymap;
use super::{AppState, Panel};

/// Open or close the reference of the keyboard shortcuts.
///
/// The window shows the reference when it is closed and the panel the
/// DJ was working in when it is open.
pub fn toggle(state: &mut AppState) {
    if state.panel.is_shortcuts() {
        state.panel = state.panel_before_shortcuts;
        state.shortcuts_search_focused = false;
        state.shortcuts_rebind = None;
        return;
    }

    state.panel_before_shortcuts = state.panel;
    state.panel = Panel::Shortcuts;
}

/// Open the reference of the keyboard shortcuts.
///
/// The panel the DJ came from is remembered, so that the reference
/// closes back to it.
pub fn open(state: &mut AppState) {
    if state.panel.is_shortcuts() {
        return;
    }

    state.panel_before_shortcuts = state.panel;
    state.panel = Panel::Shortcuts;
}

/// The text of the search field changed.
///
/// The keyboard belongs to the field from the first character the DJ
/// types: the shortcuts of the studio wait until he leaves the field.
pub fn set_search(state: &mut AppState, text: String) {
    state.shortcuts_search = text;
    state.shortcuts_search_focused = true;
}

/// The search field was cleared.
///
/// The field is empty and the keyboard belongs to the DJ again.
pub fn clear_search(state: &mut AppState) {
    state.shortcuts_search.clear();
    state.shortcuts_search_focused = false;
}

/// An action waits for a new key.
///
/// The keys of the keyboard belong to the binding from now on: the
/// next key press becomes its key.
pub fn arm_rebind(state: &mut AppState, intent: Intent) {
    state.shortcuts_rebind = Some(intent);
    state.shortcuts_search_focused = false;
    state.shortcuts_notice = None;
}

/// The rebinding was cancelled.
///
/// The binding of the action stays as it was.
pub fn cancel_rebind(state: &mut AppState) {
    state.shortcuts_rebind = None;
    state.shortcuts_notice = Some(String::from("The rebinding was cancelled."));
}

/// Take the key the DJ pressed for the binding that waits for it.
///
/// The escape key cancels the rebinding.  A key that cannot be bound
/// is refused and the binding waits for the next key.  A key that can
/// be bound becomes the key of the action: the map of the window
/// changes at once and the copy of the user is written, so that the
/// binding survives the next start of the application.
pub fn capture_rebind(state: &mut AppState, key: Key, modifiers: Modifiers) {
    let Some(intent) = state.shortcuts_rebind else {
        return;
    };

    if matches!(key, Key::Named(Named::Escape)) {
        cancel_rebind(state);
        return;
    }

    let Some(spec) = keymap::key_spec_from(&key, modifiers) else {
        state.shortcuts_notice = Some(String::from(
            "That key is unknown to PhairDJ; it cannot be bound.",
        ));
        return;
    };

    if !spec.may_bind() {
        state.shortcuts_notice = Some(String::from(
            "A key that carries text needs a modifier: Ctrl, Alt or Cmd.",
        ));
        return;
    }

    let path = keymap::user_keymap_path(&state.settings_path);
    let label = spec.as_string();

    match state.keymap.rebind_and_save(intent, spec, &path) {
        Ok(previous) => {
            state.shortcuts_rebind = None;
            state.shortcuts_notice = Some(match previous {
                Some(old) => format!(
                    "{} is now bound to {}. The key {} was released.",
                    label,
                    intent.as_string(),
                    old.as_string()
                ),
                None => format!("{} is now bound to {}.", label, intent.as_string()),
            });
        }
        Err(error) => {
            state.shortcuts_notice = Some(format!("The key map was not written: {error}"));
            state.last_error = Some(error);
        }
    }
}

/// Release the changes of the user.
///
/// The bindings the application ships with come back, and the copy of
/// the user is written without a change.
pub fn reset(state: &mut AppState) {
    let path = keymap::user_keymap_path(&state.settings_path);

    match state.keymap.reset_and_save(&path) {
        Ok(()) => {
            state.shortcuts_rebind = None;
            state.shortcuts_notice = Some(String::from("The shipped bindings are in force again."));
        }
        Err(error) => {
            state.shortcuts_notice = Some(format!("The key map was not written: {error}"));
            state.last_error = Some(error);
        }
    }
}

/// Bring one action back to the binding the application ships with.
///
/// Only the one action changes: the other bindings of the user stay in
/// place.  The copy of the user is written with the revert, so that the
/// change survives the next start of the application.
pub fn revert(state: &mut AppState, intent: Intent) {
    let path = keymap::user_keymap_path(&state.settings_path);

    match state.keymap.revert_and_save(intent, &path) {
        Ok(outcome) => {
            state.shortcuts_rebind = None;
            state.shortcuts_notice = Some(describe_revert(&outcome));
        }
        Err(error) => {
            state.shortcuts_notice = Some(format!("The key map was not written: {error}"));
            state.last_error = Some(error);
        }
    }
}

/// The sentence that tells the DJ what the revert did.
///
/// The action that lost a key to the restored one is named: the DJ must
/// learn that it has no key any more.
fn describe_revert(outcome: &RevertOutcome) -> String {
    let mut sentence = if outcome.restored_keys.is_empty() {
        String::from("The action has no key: the application ships with no key for it.")
    } else {
        let keys: Vec<String> = outcome
            .restored_keys
            .iter()
            .map(|key| key.as_string())
            .collect();
        format!("The action is bound to {} again.", keys.join(", "))
    };

    for (intent, key) in &outcome.displaced {
        sentence.push_str(&format!(
            " {} lost {} and has no key any more.",
            intent.as_string(),
            key.as_string()
        ));
    }

    sentence
}
