// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/keymap/binding.rs — one binding of the map and the outcomes
//! of the changes of the user.
//!
//! A binding is a key and the action it stands for.  The outcomes tell
//! the window what a rebinding, a swap and a revert did, so that the DJ
//! can learn which action lost its key.

use super::key_spec::KeySpec;
use super::Intent;

/// One binding of the keymap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// The key the binding listens to.
    pub key: KeySpec,
    /// The action the key stands for.
    pub intent: Intent,
    /// The intent string as it was written in the file.
    ///
    /// The string is kept so that a message about a broken binding can
    /// name the line the user has to repair.
    pub intent_text: String,
}

/// The outcome of the revert of one action.
///
/// The outcome tells the window what the revert did, so that the DJ
/// learns about the action that lost a key to the restored one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RevertOutcome {
    /// The keys the action carries again.
    pub restored_keys: Vec<KeySpec>,
    /// The actions that lost a key to the restored ones, with the key
    /// they held.
    pub displaced: Vec<(Intent, KeySpec)>,
    /// The keys the custom binding held and that are free again.
    pub freed_keys: Vec<KeySpec>,
}

/// The outcome of a swap of two bindings.
///
/// The outcome tells the window what the swap did, so that the DJ can
/// learn that both actions carry a key again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapOutcome {
    /// The action that took the new key.
    pub intent_a: Intent,
    /// The action that gave its key away.
    pub intent_b: Intent,
    /// The key the first action carries now.
    pub key_for_a: KeySpec,
    /// The key the second action carries now.
    pub key_for_b: KeySpec,
}
