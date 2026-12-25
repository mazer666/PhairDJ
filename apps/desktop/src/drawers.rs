// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! drawers.rs — the drawers of the studio.
//!
//! The studio keeps the secondary tools out of the way of the performance:
//! the hot cue pads, the effect rack, the loops, the grid editor and the
//! stems of a deck live in a drawer that the DJ opens when he needs it.
//! The sampler and the transition macros of the studio live in a drawer of
//! their own.
//!
//! A drawer is closed when the application starts: the decks show only
//! what a DJ plays with, and everything else is one click away.
//!
//! The module lives outside of the panels, because the state of the window
//! (in `app`) and the panels (in `panels`) both need to name the drawers.

/// The drawer of a deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckDrawer {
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

impl DeckDrawer {
    /// Every drawer of a deck, in the order the tabs stand in.
    pub const ALL: [DeckDrawer; 5] = [
        DeckDrawer::Cues,
        DeckDrawer::Fx,
        DeckDrawer::Loops,
        DeckDrawer::Grid,
        DeckDrawer::Stems,
    ];

    /// The label of the tab of the drawer.
    ///
    /// The labels are short on purpose: the tab stands in a narrow strip,
    /// and a label that breaks into two lines would make the strip taller
    /// than the rest of the deck.
    pub fn label(self) -> &'static str {
        match self {
            DeckDrawer::Cues => "CUES",
            DeckDrawer::Fx => "FX",
            DeckDrawer::Loops => "LOOPS",
            DeckDrawer::Grid => "GRID",
            DeckDrawer::Stems => "STEMS",
        }
    }
}

/// The drawer of the studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioDrawer {
    /// The performance sampler.
    Sampler,
    /// The transition macros.
    Macros,
}

impl StudioDrawer {
    /// Every drawer of the studio, in the order the tabs stand in.
    pub const ALL: [StudioDrawer; 2] = [StudioDrawer::Sampler, StudioDrawer::Macros];

    /// The label of the tab of the drawer.
    pub fn label(self) -> &'static str {
        match self {
            StudioDrawer::Sampler => "SAMPLER",
            StudioDrawer::Macros => "MACROS",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawers_of_a_deck_have_a_label() {
        for drawer in DeckDrawer::ALL {
            assert!(!drawer.label().is_empty(), "the drawer has a label");
            assert!(
                drawer.label().chars().count() <= 6,
                "the label of a tab stays short, so the strip of the tabs keeps its height"
            );
        }
    }

    #[test]
    fn the_drawers_of_the_studio_have_a_label() {
        for drawer in StudioDrawer::ALL {
            assert!(!drawer.label().is_empty(), "the drawer has a label");
        }
    }

    #[test]
    fn the_labels_of_the_drawers_are_different() {
        let mut labels: Vec<&str> = DeckDrawer::ALL.iter().map(|d| d.label()).collect();
        labels.extend(StudioDrawer::ALL.iter().map(|d| d.label()));

        for (index, label) in labels.iter().enumerate() {
            assert!(
                !labels[index + 1..].contains(label),
                "the label {label} stands for one drawer only"
            );
        }
    }
}
