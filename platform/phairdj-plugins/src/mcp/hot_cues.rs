// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! hot_cues.rs — the hot cues an agent may trigger on a deck.
//!
//! Requirements: PLUG-007 (curated tool set), DECK-003 (eight cue points
//! per deck).
//!
//! A deck holds eight hot cues, and the agent names them the way the
//! interface shows them: `hot_cue_1` to `hot_cue_8`.  The studio counts
//! its slots from zero, so the two numberings differ by one; the slot of
//! a pad carries both, so that no caller has to guess the offset.
//!
//! The names are the contract of the `trigger_cue` tool: every name in
//! the list is accepted, every name outside of it is refused before the
//! call reaches a backend.

/// The number of hot cue slots a deck has.
///
/// The engine holds eight cue points per deck, so the agent can address
/// eight pads.  The pads are numbered the way the interface shows them,
/// from one to eight; the studio counts its slots from zero.
pub const HOT_CUE_SLOTS: u8 = 8;

/// The names of the hot cue pads, in the order of the pads.
const HOT_CUE_NAMES: [&str; HOT_CUE_SLOTS as usize] = [
    "hot_cue_1",
    "hot_cue_2",
    "hot_cue_3",
    "hot_cue_4",
    "hot_cue_5",
    "hot_cue_6",
    "hot_cue_7",
    "hot_cue_8",
];

/// The names of the hot cue pads, in the order of the pads.
///
/// The list is the contract of the `trigger_cue` tool: every name in it
/// is accepted, every name outside of it is refused.
pub fn hot_cue_names() -> &'static [&'static str] {
    &HOT_CUE_NAMES
}

/// The names of every cue an agent may trigger.
///
/// The play command comes first, the hot cue pads follow in the order of
/// the pads.
pub fn cue_names() -> Vec<&'static str> {
    let mut names = Vec::with_capacity(HOT_CUE_NAMES.len() + 1);
    names.push("play");
    names.extend_from_slice(&HOT_CUE_NAMES);
    names
}

/// A hot cue pad of a deck.
///
/// The pad is counted from one, the way the interface shows it.  A number
/// outside of the eight pads of a deck is not a pad, so it is refused when
/// the pad is built and never reaches a backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotCueSlot {
    /// The number of the pad, from one to eight.
    number: u8,
}

impl HotCueSlot {
    /// The pad of this number, if the deck has such a pad.
    pub fn new(number: u8) -> Option<Self> {
        if (1..=HOT_CUE_SLOTS).contains(&number) {
            Some(Self { number })
        } else {
            None
        }
    }

    /// The number of the pad, from one to eight.
    pub fn number(self) -> u8 {
        self.number
    }

    /// The slot of the pad in the studio, counted from zero.
    pub fn index(self) -> u32 {
        u32::from(self.number - 1)
    }

    /// The name of the pad, as the agent sees it.
    pub fn name(self) -> &'static str {
        HOT_CUE_NAMES[usize::from(self.number - 1)]
    }
}

/// A cue the agent may trigger on a deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuePoint {
    /// One of the hot cue pads of the deck (1 to 8).
    HotCue { slot: HotCueSlot },
    /// The play command of the deck.
    Play,
}

impl CuePoint {
    /// The stable name of the cue, as the agent sees it.
    pub fn name(self) -> &'static str {
        match self {
            CuePoint::HotCue { slot } => slot.name(),
            CuePoint::Play => "play",
        }
    }

    /// The cue with this name, if it exists.
    pub fn from_name(name: &str) -> Option<Self> {
        if name == "play" {
            return Some(CuePoint::Play);
        }

        let index = HOT_CUE_NAMES
            .iter()
            .position(|candidate| *candidate == name)?;
        let slot = HotCueSlot::new(index as u8 + 1)?;

        Some(CuePoint::HotCue { slot })
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cue_names_round_trip() {
        for slot in 1..=HOT_CUE_SLOTS {
            let cue = CuePoint::HotCue {
                slot: HotCueSlot::new(slot).expect("the pad exists"),
            };
            assert_eq!(CuePoint::from_name(cue.name()), Some(cue));
        }
        assert_eq!(
            CuePoint::from_name(CuePoint::Play.name()),
            Some(CuePoint::Play)
        );
        assert_eq!(CuePoint::from_name("hot_cue_9"), None);
    }

    #[test]
    fn the_pads_of_the_second_bank_are_reachable() {
        for (name, number) in [("hot_cue_5", 5u8), ("hot_cue_8", 8u8)] {
            let cue = CuePoint::from_name(name).expect("the pad is known");

            assert_eq!(cue.name(), name);
            assert_eq!(
                cue,
                CuePoint::HotCue {
                    slot: HotCueSlot::new(number).expect("the pad exists"),
                }
            );
        }
    }

    #[test]
    fn the_slot_of_a_pad_counts_from_zero_for_the_studio() {
        let fifth = HotCueSlot::new(5).expect("the pad exists");
        let eighth = HotCueSlot::new(8).expect("the pad exists");

        assert_eq!(fifth.index(), 4);
        assert_eq!(eighth.index(), 7);
        assert_eq!(fifth.number(), 5);
    }

    #[test]
    fn a_pad_outside_of_the_deck_is_refused() {
        assert!(HotCueSlot::new(0).is_none());
        assert!(HotCueSlot::new(9).is_none());
        assert!(HotCueSlot::new(255).is_none());
    }

    #[test]
    fn the_list_of_the_cues_names_every_pad() {
        let names = cue_names();

        assert_eq!(names.len(), usize::from(HOT_CUE_SLOTS) + 1);
        assert_eq!(names[0], "play");
        assert_eq!(&names[1..], hot_cue_names());
    }

    #[test]
    fn a_name_that_is_not_a_pad_is_refused() {
        assert_eq!(CuePoint::from_name("hot_cue_"), None);
        assert_eq!(CuePoint::from_name("hot_cue_01"), None);
        assert_eq!(CuePoint::from_name("Hot_Cue_1"), None);
        assert_eq!(CuePoint::from_name("explode"), None);
    }
}
