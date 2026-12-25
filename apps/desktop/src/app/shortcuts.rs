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
//!
//! Two things wait for the DJ here:
//!
//!   * the filter of the summary bar — every action, only the actions
//!     that carry a change of the user, or only the actions that have
//!     no key,
//!   * the conflict of a key that another action holds: the DJ decides
//!     whether the two actions exchange their keys, whether the action
//!     that holds the key loses it, or whether the rebinding is called
//!     off.

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::{Intent, KeySpec, RevertOutcome};

use super::keymap;
use super::typing::{self, TextField};
use super::{AppState, Panel};

/// The filter of the reference of the shortcuts.
///
/// The filter narrows the reference down to the lines the DJ is
/// looking for: the whole map, the actions that carry a change of the
/// user, or the actions that have no key at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShortcutsFilter {
    /// Every action of the vocabulary.
    #[default]
    All,
    /// Only the actions that carry a change of the user.
    Custom,
    /// Only the actions that have no key.
    Unbound,
}

impl ShortcutsFilter {
    /// The name of the filter, as the pill of the summary bar reads it.
    pub fn label(self) -> &'static str {
        match self {
            ShortcutsFilter::All => "ALL",
            ShortcutsFilter::Custom => "CUSTOM",
            ShortcutsFilter::Unbound => "UNBOUND",
        }
    }
}

/// A key that waits for the decision of the DJ.
///
/// The conflict appears when the DJ binds a key to an action while
/// another action holds that key: the window asks what shall happen
/// before the map of the user is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutConflict {
    /// The action the DJ wants to bind the key to.
    pub target: Intent,
    /// The action that holds the key at the moment.
    pub holder: Intent,
    /// The key both actions want.
    pub key: KeySpec,
}

/// Open or close the reference of the keyboard shortcuts.
///
/// The window shows the reference when it is closed and the panel the
/// DJ was working in when it is open.
pub fn toggle(state: &mut AppState) {
    if state.panel.is_shortcuts() {
        state.panel = state.panel_before_shortcuts;
        state.shortcuts_rebind = None;
        state.pending_shortcut_conflict = None;
        // The reference is closed: the keyboard belongs to the studio
        // again.
        typing::end(state);
        return;
    }

    state.panel_before_shortcuts = state.panel;
    state.panel = Panel::Shortcuts;
    // The reference is open: the field that stood open is gone, and
    // the keyboard belongs to the studio until the DJ types in the
    // search field of the reference.
    typing::end(state);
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
    // The panel that stood open is gone: the keyboard belongs to the
    // studio again.
    typing::end(state);
}

/// The text of the search field changed.
///
/// The keyboard belongs to the field from the first character the DJ
/// types: the shortcuts of the studio wait until he leaves the field.
pub fn set_search(state: &mut AppState, text: String) {
    state.shortcuts_search = text;
    typing::begin(state, TextField::ShortcutsSearch);
}

/// The search field was cleared.
///
/// The field is empty and the keyboard belongs to the DJ again.
pub fn clear_search(state: &mut AppState) {
    state.shortcuts_search.clear();
    typing::end(state);
}

/// The filter of the summary bar changed.
///
/// The reference shows the lines that fit to the filter from now on.
pub fn set_filter(state: &mut AppState, filter: ShortcutsFilter) {
    state.shortcuts_filter = filter;
}

/// An action waits for a new key.
///
/// The keys of the keyboard belong to the binding from now on: the
/// next key press becomes its key.
pub fn arm_rebind(state: &mut AppState, intent: Intent) {
    state.shortcuts_rebind = Some(intent);
    typing::end(state);
    state.shortcuts_notice = None;
    state.pending_shortcut_conflict = None;
}

/// The rebinding was cancelled.
///
/// The binding of the action stays as it was.
pub fn cancel_rebind(state: &mut AppState) {
    state.shortcuts_rebind = None;
    state.pending_shortcut_conflict = None;
    state.shortcuts_notice = Some(String::from("The rebinding was cancelled."));
}

/// Take the key the DJ pressed for the binding that waits for it.
///
/// The escape key cancels the rebinding.  A key that cannot be bound
/// is refused and the binding waits for the next key.  A key that can
/// be bound becomes the key of the action: the map of the window
/// changes at once and the copy of the user is written, so that the
/// binding survives the next start of the application.
///
/// A key that another action holds is not taken away silently: the
/// window asks the DJ first, and the map stays as it is until he has
/// answered.
pub fn capture_rebind(state: &mut AppState, key: Key, modifiers: Modifiers) {
    // A conflict waits for the decision of the DJ: no key changes the
    // map while the question is open.  Only the escape key calls the
    // question off.
    if state.pending_shortcut_conflict.is_some() {
        if matches!(key, Key::Named(Named::Escape)) {
            cancel_conflict(state);
        }
        return;
    }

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

    // The key belongs to another action: the DJ decides what shall
    // happen to it before the map changes.
    if let Some(holder) = state.keymap.core_map().action_of_key(&spec) {
        if holder != intent {
            state.pending_shortcut_conflict = Some(ShortcutConflict {
                target: intent,
                holder,
                key: spec.clone(),
            });
            state.shortcuts_rebind = None;
            state.shortcuts_notice = Some(format!(
                "{} is bound to {} as well.",
                spec.as_string(),
                holder.as_string()
            ));
            return;
        }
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

/// The two actions of the conflict exchange their keys.
///
/// The action that wanted the key takes it, and the action that held
/// it takes the key the first one had: neither of them is left without
/// a key.  The copy of the user is written with the exchange.
pub fn resolve_conflict_swap(state: &mut AppState) {
    let Some(conflict) = state.pending_shortcut_conflict.clone() else {
        return;
    };

    let path = keymap::user_keymap_path(&state.settings_path);

    match state.keymap.swap_and_save(
        conflict.target,
        conflict.key.clone(),
        conflict.holder,
        &path,
    ) {
        Ok(outcome) => {
            state.pending_shortcut_conflict = None;
            state.shortcuts_rebind = None;
            state.shortcuts_notice = Some(format!(
                "{} is now bound to {} and {} to {}.",
                outcome.key_for_a.as_string(),
                outcome.intent_a.as_string(),
                outcome.key_for_b.as_string(),
                outcome.intent_b.as_string()
            ));
        }
        Err(error) => {
            state.shortcuts_notice = Some(format!("The key map was not written: {error}"));
            state.last_error = Some(error);
        }
    }
}

/// The action that holds the key loses it.
///
/// The key the DJ pressed becomes the key of the action he rebinds, and
/// the action that held the key has no key any more.  The copy of the
/// user is written with it.
pub fn resolve_conflict_take(state: &mut AppState) {
    let Some(conflict) = state.pending_shortcut_conflict.clone() else {
        return;
    };

    let path = keymap::user_keymap_path(&state.settings_path);

    match state
        .keymap
        .rebind_and_save(conflict.target, conflict.key.clone(), &path)
    {
        Ok(_) => {
            state.pending_shortcut_conflict = None;
            state.shortcuts_rebind = None;
            state.shortcuts_notice = Some(format!(
                "{} is now bound to {}. {} has no key any more.",
                conflict.key.as_string(),
                conflict.target.as_string(),
                conflict.holder.as_string()
            ));
        }
        Err(error) => {
            state.shortcuts_notice = Some(format!("The key map was not written: {error}"));
            state.last_error = Some(error);
        }
    }
}

/// The conflict is called off.
///
/// The map stays as it was: neither of the two actions changed.
pub fn cancel_conflict(state: &mut AppState) {
    state.pending_shortcut_conflict = None;
    state.shortcuts_rebind = None;
    state.shortcuts_notice = Some(String::from(
        "The rebinding was cancelled: the key map stays as it was.",
    ));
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
            state.pending_shortcut_conflict = None;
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
            state.pending_shortcut_conflict = None;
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
