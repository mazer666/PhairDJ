// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! drawer_state.rs — the state of the drawers of the studio.
//!
//! The drawers hold the secondary tools of the studio: the hot cue
//! pads, the effect rack, the loops, the grid editor and the stems of a
//! deck, and the sampler and the transition macros of the studio.  A
//! drawer that stands open is a choice of the DJ, so the state is a
//! setting of the user: the next start of the application shows the
//! drawers the way they were left.
//!
//! The names of the states are the names in the file of the user:
//! "none", "cues", "fx", "loops", "grid" and "stems" for a deck, and
//! "none", "sampler" and "macros" for the studio.  A file that carries
//! another name is refused by the schema before it reaches this module.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// The drawer of a deck that the studio shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeckDrawerState {
    /// No drawer stands open.
    #[default]
    None,
    /// The hot cue pads of the deck.
    Cues,
    /// The effect rack of the deck.
    Fx,
    /// The auto loop, the beat roll and the beat jumps of the deck.
    Loops,
    /// The beatgrid editor of the deck.
    Grid,
    /// The separated stems of the deck.
    Stems,
}

impl DeckDrawerState {
    /// The drawer of a deck that the studio starts with.
    ///
    /// The decks show what a DJ plays with; the secondary tools wait in
    /// their tab until he opens them.
    pub const DEFAULT: DeckDrawerState = DeckDrawerState::None;

    /// The name of the state in the file of the user.
    pub fn as_str(self) -> &'static str {
        match self {
            DeckDrawerState::None => "none",
            DeckDrawerState::Cues => "cues",
            DeckDrawerState::Fx => "fx",
            DeckDrawerState::Loops => "loops",
            DeckDrawerState::Grid => "grid",
            DeckDrawerState::Stems => "stems",
        }
    }

    /// Every state a deck can have, in the order the tabs stand in.
    pub const ALL: [DeckDrawerState; 6] = [
        DeckDrawerState::None,
        DeckDrawerState::Cues,
        DeckDrawerState::Fx,
        DeckDrawerState::Loops,
        DeckDrawerState::Grid,
        DeckDrawerState::Stems,
    ];
}

impl fmt::Display for DeckDrawerState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for DeckDrawerState {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        match text {
            "none" => Ok(DeckDrawerState::None),
            "cues" => Ok(DeckDrawerState::Cues),
            "fx" => Ok(DeckDrawerState::Fx),
            "loops" => Ok(DeckDrawerState::Loops),
            "grid" => Ok(DeckDrawerState::Grid),
            "stems" => Ok(DeckDrawerState::Stems),
            other => Err(Error::Settings(format!(
                "'{other}' is not a drawer of a deck (one of none, cues, fx, loops, grid, stems)"
            ))),
        }
    }
}

/// The drawer of the studio that the studio shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StudioDrawerState {
    /// No drawer stands open.
    #[default]
    None,
    /// The performance sampler.
    Sampler,
    /// The transition macros.
    Macros,
}

impl StudioDrawerState {
    /// The drawer of the studio that the application starts with.
    pub const DEFAULT: StudioDrawerState = StudioDrawerState::None;

    /// The name of the state in the file of the user.
    pub fn as_str(self) -> &'static str {
        match self {
            StudioDrawerState::None => "none",
            StudioDrawerState::Sampler => "sampler",
            StudioDrawerState::Macros => "macros",
        }
    }

    /// Every state the studio can have, in the order the tabs stand in.
    pub const ALL: [StudioDrawerState; 3] = [
        StudioDrawerState::None,
        StudioDrawerState::Sampler,
        StudioDrawerState::Macros,
    ];
}

impl fmt::Display for StudioDrawerState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for StudioDrawerState {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        match text {
            "none" => Ok(StudioDrawerState::None),
            "sampler" => Ok(StudioDrawerState::Sampler),
            "macros" => Ok(StudioDrawerState::Macros),
            other => Err(Error::Settings(format!(
                "'{other}' is not a drawer of the studio (one of none, sampler, macros)"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deck_starts_without_a_drawer() {
        assert_eq!(DeckDrawerState::default(), DeckDrawerState::None);
        assert_eq!(DeckDrawerState::DEFAULT, DeckDrawerState::None);
    }

    #[test]
    fn the_studio_starts_without_a_drawer() {
        assert_eq!(StudioDrawerState::default(), StudioDrawerState::None);
        assert_eq!(StudioDrawerState::DEFAULT, StudioDrawerState::None);
    }

    #[test]
    fn the_names_of_the_states_are_the_names_of_the_file() {
        assert_eq!(DeckDrawerState::Cues.as_str(), "cues");
        assert_eq!(DeckDrawerState::Fx.as_str(), "fx");
        assert_eq!(StudioDrawerState::Sampler.as_str(), "sampler");
        assert_eq!(StudioDrawerState::None.to_string(), "none");
    }

    #[test]
    fn a_state_reads_back_as_it_is_written() {
        for state in DeckDrawerState::ALL {
            assert_eq!(
                state.as_str().parse::<DeckDrawerState>().expect("read"),
                state
            );
        }
        for state in StudioDrawerState::ALL {
            assert_eq!(
                state.as_str().parse::<StudioDrawerState>().expect("read"),
                state
            );
        }
    }

    #[test]
    fn a_name_that_is_not_a_drawer_is_refused() {
        let error = "mixer"
            .parse::<DeckDrawerState>()
            .expect_err("the name must be refused");
        assert!(error.to_string().contains("mixer"), "unexpected: {error}");

        let error = "loops"
            .parse::<StudioDrawerState>()
            .expect_err("the name must be refused");
        assert!(error.to_string().contains("loops"), "unexpected: {error}");
    }
}
