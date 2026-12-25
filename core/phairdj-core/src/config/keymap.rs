// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/keymap.rs — the keyboard map of the studio.
//!
//! `config/keymap.toml` binds keys to intent strings.  The intent
//! vocabulary lives in the code, in `config/keymap_intent.rs`: a file
//! with an intent this build does not know is refused, so a dead
//! binding can never reach the studio (ADR-0008, rule 8).
//!
//! Two layers:
//!
//!   1. `config/keymap.toml` — the shipped map.  It is embedded at
//!      compile time and may also be read from the disk.
//!   2. `<app-support>/PhairDJ/keymap.toml` — the copy of the user.  Its
//!      bindings win over the shipped ones; the rest of the shipped map
//!      stays in place.
//!
//! The copy of the user can also *release* a key: a key in the list
//! `released` loses its shipped binding, so that an action the DJ has
//! moved to another key does not fire twice (see [`Keymap::overrides_of`]).
//!
//! The format of an intent string:
//!
//!   <namespace>.<scope>.<action>[.<argument>]
//!
//! Examples: `deck.A.toggle_play`, `deck.A.hot_cue.3`,
//! `deck.B.beat_jump.-4`, `master.panic_toggle`.
//!
//! The format of a key:
//!
//!   <modifier>+<modifier>+<key>
//!
//! Examples: `F1`, `Ctrl+Shift+1`, `Escape`.  The modifiers are
//! `Ctrl`, `Shift`, `Alt` and `Cmd`; the key is a single character or
//! the name of a key (`F1` … `F12`, `Escape`, `Tab`, `Space`, `Enter`,
//! `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`,
//! `Left`, `Right`, `Up`, `Down`).
//!
//! The module is split into four parts, so that every file stays short
//! enough to be read in one go:
//!
//!   * `keymap/key_spec.rs` — the key of the keyboard: how it is read,
//!     how it is written and whether it may carry a binding.
//!   * `keymap/binding.rs` — one binding of the map and the outcomes of
//!     a rebinding, a swap and a revert.
//!   * `keymap/map.rs` — the map itself: the bindings it holds and what
//!     the window does with them.
//!   * `keymap/persist.rs` — the file of the map: how it is read, how it
//!     is written and where the copy of the user lives.

pub use super::keymap_intent::{Deck, Intent};

mod binding;
mod key_spec;
mod map;
mod persist;

pub use binding::{Binding, RevertOutcome, SwapOutcome};
pub use key_spec::{KeySpec, NAMED_KEYS};
pub use map::Keymap;
pub use persist::{EMBEDDED_KEYMAP, USER_KEYMAP_FILE_NAME};
