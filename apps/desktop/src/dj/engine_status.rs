// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/engine_status.rs — the state of the audio engine.
//!
//! The engine is the one part of the studio that may be missing: a
//! machine without an audio device still gets a window, and the reason
//! is shown in it.  The status carries that reason, so the interface
//! never has to guess why there is no sound.

/// The state of the audio engine.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineStatus {
    /// The engine runs and the interface is connected to it.
    Ready,
    /// The engine could not be created.
    ///
    /// The reason is the message of the engine; the interface stays
    /// usable, the audio does not.
    Unavailable(String),
}

impl EngineStatus {
    /// True when the engine is running.
    pub fn is_ready(&self) -> bool {
        matches!(self, EngineStatus::Ready)
    }
}
