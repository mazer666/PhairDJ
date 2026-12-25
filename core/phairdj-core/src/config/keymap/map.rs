// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/keymap/map.rs — the keyboard map of the studio.
//!
//! The map holds the bindings of the user and the keys the user
//! released.  The file of the map lives in `config/keymap/persist.rs`.

use super::binding::Binding;
use super::key_spec::{same_key, KeySpec};
use super::{Intent, RevertOutcome, SwapOutcome};

/// The keyboard map of the studio.
#[derive(Debug, Clone, Default)]
pub struct Keymap {
    /// The bindings, in the order of the file.
    pub(crate) bindings: Vec<Binding>,
    /// The keys the file releases.
    ///
    /// The shipped binding of a released key is taken away when the two
    /// maps are merged: an action the DJ has moved to another key does
    /// not fire on the old one any more.
    pub(crate) released: Vec<String>,
}

impl Keymap {
    /// The bindings of the map.
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// The keys the map releases.
    pub fn released(&self) -> &[String] {
        &self.released
    }

    /// The action a key stands for.
    pub fn intent_for(&self, key: &KeySpec) -> Option<Intent> {
        self.bindings
            .iter()
            .find(|binding| &binding.key == key)
            .map(|binding| binding.intent)
    }

    /// The intents of the map, without duplicates.
    pub fn intents(&self) -> Vec<Intent> {
        let mut intents: Vec<Intent> = Vec::new();
        for binding in &self.bindings {
            if !intents.contains(&binding.intent) {
                intents.push(binding.intent);
            }
        }
        intents
    }

    /// The keys the map binds an action to.
    ///
    /// The list holds every key the action answers to; an action without
    /// a binding of its own has an empty list.
    pub fn keys_of(&self, intent: Intent) -> Vec<KeySpec> {
        self.bindings
            .iter()
            .filter(|binding| binding.intent == intent)
            .map(|binding| binding.key.clone())
            .collect()
    }

    /// The action a key stands for in the map.
    ///
    /// The answer is `None` for a key the map does not bind.
    pub fn action_of_key(&self, key: &KeySpec) -> Option<Intent> {
        self.bindings
            .iter()
            .find(|binding| same_key(&binding.key, key))
            .map(|binding| binding.intent)
    }

    /// True when the map binds an action to a key the shipped map does
    /// not bind it to.
    ///
    /// The answer is the question the reference of the shortcuts asks:
    /// does this line carry a change of the user?  An action the shipped
    /// map binds and the map in force does not bind is a change as well:
    /// the action lost its key.
    pub fn is_customized(&self, shipped: &Keymap, intent: Intent) -> bool {
        let current = self.keys_of(intent);
        let original = shipped.keys_of(intent);

        if original.is_empty() {
            return !current.is_empty();
        }

        current.len() != original.len()
            || !current
                .iter()
                .all(|key| original.iter().any(|other| same_key(other, key)))
    }

    /// Take the bindings of another map over.
    ///
    /// A binding of the same key is replaced by the new one; a binding
    /// of a key the other map does not mention is added.  The user copy
    /// of the keymap therefore overrides the shipped map key by key and
    /// leaves the rest of it in place.
    ///
    /// A key the other map releases loses its binding: the action it
    /// stood for was moved to another key.
    pub fn merge(&mut self, other: Keymap) {
        for released in &other.released {
            let key = match KeySpec::parse(released) {
                Ok(key) => key,
                // A key the map cannot read is left alone: the file was
                // read already and the warning belongs to the reader.
                Err(_) => continue,
            };
            self.bindings
                .retain(|binding| !same_key(&binding.key, &key));
        }

        for binding in other.bindings {
            match self
                .bindings
                .iter_mut()
                .find(|existing| same_key(&existing.key, &binding.key))
            {
                Some(existing) => *existing = binding,
                None => self.bindings.push(binding),
            }
        }
    }

    /// Bind a key to an action.
    ///
    /// The key the action had before is released, and the key it gets
    /// is taken away from the action that held it: two actions never
    /// fight for one key.  The answer is the key the action had before.
    pub fn rebind(&mut self, intent: Intent, key: KeySpec) -> Option<KeySpec> {
        let previous = self
            .bindings
            .iter()
            .find(|binding| binding.intent == intent)
            .map(|binding| binding.key.clone());

        // The action loses the key it had, and the key it gets is
        // taken away from the action that held it.
        self.bindings
            .retain(|binding| binding.intent != intent && !same_key(&binding.key, &key));

        self.bindings.push(Binding {
            key,
            intent,
            intent_text: intent.as_string(),
        });

        previous
    }

    /// Exchange the keys of two actions.
    ///
    /// The first action takes the key the second one holds, and the
    /// second one takes the key the first one had: neither of the two
    /// actions is left without a key.  The answer tells which key the
    /// two actions carry now.
    ///
    /// The exchange is refused when the second action does not hold the
    /// key, or when the first action has no key to give away: an
    /// exchange that would leave an action without a key is not an
    /// exchange.
    ///
    /// Only the two bindings that stand in the way of each other change:
    /// the other keys of the two actions stay where they are.
    pub fn swap_bindings(
        &mut self,
        intent_a: Intent,
        key_for_a: KeySpec,
        intent_b: Intent,
    ) -> Option<SwapOutcome> {
        if intent_a == intent_b {
            return None;
        }

        // The second action must hold the key that is to be exchanged.
        let holds_key = self
            .bindings
            .iter()
            .any(|binding| binding.intent == intent_b && same_key(&binding.key, &key_for_a));

        if !holds_key {
            return None;
        }

        // The first action must have a key to give away.
        let key_for_b = self
            .bindings
            .iter()
            .find(|binding| binding.intent == intent_a)
            .map(|binding| binding.key.clone())?;

        if same_key(&key_for_b, &key_for_a) {
            return None;
        }

        // The two bindings change their key: the first action takes the
        // key of the second one, and the second one takes the key of
        // the first one.
        for binding in self.bindings.iter_mut() {
            if binding.intent == intent_a && same_key(&binding.key, &key_for_b) {
                binding.key = key_for_a.clone();
            } else if binding.intent == intent_b && same_key(&binding.key, &key_for_a) {
                binding.key = key_for_b.clone();
            }
        }

        Some(SwapOutcome {
            intent_a,
            intent_b,
            key_for_a,
            key_for_b,
        })
    }

    /// Bring one action back to the binding the application ships with.
    ///
    /// The custom binding of the action is released and the shipped
    /// binding comes back.  A shipped key that another action holds is
    /// taken away from it — the way a rebinding takes a key away — and
    /// the action that held it is reported in the answer: it has no key
    /// any more.
    ///
    /// The other actions keep their own bindings: the revert touches the
    /// one action and nothing else.  A key the custom binding held and
    /// that the shipped map binds to another action is released, so that
    /// the file of the user does not carry a binding that does nothing.
    pub fn revert_intent(&mut self, shipped: &Keymap, intent: Intent) -> RevertOutcome {
        let original = shipped.keys_of(intent);
        let mut outcome = RevertOutcome::default();

        // The custom binding of the action goes: only the shipped keys
        // may stay.
        let custom: Vec<KeySpec> = self
            .keys_of(intent)
            .into_iter()
            .filter(|key| !original.iter().any(|other| same_key(other, key)))
            .collect();

        for key in custom {
            self.bindings
                .retain(|binding| !(binding.intent == intent && same_key(&binding.key, &key)));
            outcome.freed_keys.push(key.clone());

            // The key carried a shipped binding of another action: it
            // stays released, so that the other action does not fire on
            // it any more.
            if shipped.action_of_key(&key).is_some() && !self.releases(&key) {
                self.released.push(key.as_string());
            }
        }

        // The shipped keys come back.
        for key in &original {
            let already_bound = self
                .bindings
                .iter()
                .any(|binding| binding.intent == intent && same_key(&binding.key, key));

            if already_bound {
                continue;
            }

            // The key belongs to another action: it is taken away from
            // it, and the action that held it is reported.
            let holder = self
                .bindings
                .iter()
                .find(|binding| same_key(&binding.key, key))
                .cloned();

            if let Some(holder) = holder {
                self.bindings.retain(|binding| !same_key(&binding.key, key));
                outcome.displaced.push((holder.intent, holder.key));
            }

            self.bindings.push(Binding {
                key: key.clone(),
                intent,
                intent_text: intent.as_string(),
            });
            outcome.restored_keys.push(key.clone());
        }

        // The action is bound again: its keys are not released any more.
        self.released.retain(|released| {
            KeySpec::parse(released)
                .map(|key| !original.iter().any(|other| same_key(other, &key)))
                .unwrap_or(true)
        });

        outcome
    }

    /// True when the map releases a key.
    fn releases(&self, key: &KeySpec) -> bool {
        self.released.iter().any(|released| {
            KeySpec::parse(released)
                .map(|other| same_key(&other, key))
                .unwrap_or(false)
        })
    }

    /// The overrides of the user to the shipped map.
    ///
    /// The answer holds the bindings that differ from the shipped map
    /// and the keys of the shipped map that the user released.  Writing
    /// the answer into the file of the user replaces the shipped map
    /// key by key and reproduces the map that is in force.
    pub fn overrides_of(shipped: &Keymap, effective: &Keymap) -> Keymap {
        let mut bindings = Vec::new();

        for binding in &effective.bindings {
            let differs = match shipped
                .bindings
                .iter()
                .find(|other| same_key(&other.key, &binding.key))
            {
                Some(other) => other.intent != binding.intent,
                None => true,
            };

            if differs {
                bindings.push(binding.clone());
            }
        }

        let mut released = Vec::new();
        for binding in &shipped.bindings {
            // A key that the map binds any more is released; a key that
            // carries another action is an override, not a release.
            let still_bound = effective
                .bindings
                .iter()
                .any(|other| same_key(&other.key, &binding.key));

            if !still_bound {
                released.push(binding.key.as_string());
            }
        }

        Keymap { bindings, released }
    }
}
