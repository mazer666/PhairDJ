// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/hot_cue_state.rs — the names and the colours of the hot cue pads.
//!
//! A hot cue pad carries more than a frame: the user may give the pad a
//! name ("Drop", "Vocal") and may pick a colour of its own, so that two
//! cue points of a deck do not look the same on the waveform.
//!
//! The name and the colour belong to the *track*, not to the session:
//! they are stored with the cue point in the library and read again when
//! the track is loaded (DECK-003).
//!
//! The state of the pads lives here and not in `types.rs`, so that the
//! state of the deck keeps its own file within its size limit.

use super::HOT_CUE_SLOTS;

/// The number of colours a hot cue pad can wear.
///
/// The pads of a deck carry the eight colours of the palette, and the
/// colour the user chooses for a pad is one of them.
pub const HOT_CUE_COLOR_COUNT: usize = 8;

/// The name of a pad that is being edited, with the text of the edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotCueLabelEdit {
    /// The pad whose name is being edited.
    pub slot: usize,
    /// The text the user has typed so far.
    pub text: String,
}

/// The names and the colours the user gave to the hot cue pads of a deck.
///
/// A pad without a name and without a chosen colour keeps the name of
/// its slot and the colour of its slot.
#[derive(Debug, Clone, Default)]
pub struct HotCueMeta {
    /// The name of every pad.
    pub labels: [Option<String>; HOT_CUE_SLOTS],
    /// The colour the user chose for every pad.
    pub colors: [Option<u8>; HOT_CUE_SLOTS],
    /// The pad whose name is being edited.
    pub edit: Option<HotCueLabelEdit>,
}

impl HotCueMeta {
    /// The name of a pad, when the pad has one.
    pub fn label(&self, slot: usize) -> Option<&str> {
        self.labels.get(slot).and_then(|label| label.as_deref())
    }

    /// The colour the user chose for a pad, when the user chose one.
    pub fn color_slot(&self, slot: usize) -> Option<u8> {
        self.colors.get(slot).copied().flatten()
    }

    /// Give a pad a name, or take the name of a pad away.
    pub fn set_label(&mut self, slot: usize, label: Option<String>) {
        if let Some(entry) = self.labels.get_mut(slot) {
            *entry = label;
        }
    }

    /// Give a pad the colour of another pad.
    pub fn set_color_slot(&mut self, slot: usize, color_slot: Option<u8>) {
        if let Some(entry) = self.colors.get_mut(slot) {
            *entry = color_slot;
        }
    }

    /// Switch the colour of a pad to the next one.
    ///
    /// The colours of the palette come one after another; after the last
    /// one the pad takes the colour of its own slot again.
    pub fn cycle_color(&mut self, slot: usize) {
        let current = self.color_slot(slot);
        let next = match current {
            None => Some(0),
            Some(color) => {
                let next = color as usize + 1;
                if next < HOT_CUE_COLOR_COUNT {
                    Some(next as u8)
                } else {
                    None
                }
            }
        };

        self.set_color_slot(slot, next);
    }

    /// Start the edit of the name of a pad, or stop it.
    ///
    /// The edit of another pad is stopped: only one name is edited at a
    /// time.
    pub fn toggle_edit(&mut self, slot: usize, current: Option<&str>) {
        if self.edit.as_ref().map(|edit| edit.slot) == Some(slot) {
            self.edit = None;
            return;
        }

        self.edit = Some(HotCueLabelEdit {
            slot,
            text: current.unwrap_or_default().to_string(),
        });
    }

    /// Change the text of the name that is being edited.
    pub fn set_edit_text(&mut self, text: String) {
        if let Some(edit) = self.edit.as_mut() {
            edit.text = text;
        }
    }

    /// The pad whose name is being edited.
    pub fn edited_slot(&self) -> Option<usize> {
        self.edit.as_ref().map(|edit| edit.slot)
    }

    /// Stop the edit of a name.
    pub fn end_edit(&mut self) {
        self.edit = None;
    }

    /// The text of the name that is being edited.
    pub fn edit_text(&self) -> Option<&str> {
        self.edit.as_ref().map(|edit| edit.text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_without_a_name_has_none() {
        let meta = HotCueMeta::default();
        assert_eq!(meta.label(0), None);
        assert_eq!(meta.color_slot(0), None);
    }

    #[test]
    fn a_name_that_is_set_comes_back() {
        let mut meta = HotCueMeta::default();
        meta.set_label(2, Some("Drop".to_string()));
        assert_eq!(meta.label(2), Some("Drop"));
        assert_eq!(meta.label(3), None);
    }

    #[test]
    fn the_colour_of_a_pad_walks_through_the_palette() {
        let mut meta = HotCueMeta::default();

        meta.cycle_color(0);
        assert_eq!(meta.color_slot(0), Some(0));

        meta.cycle_color(0);
        assert_eq!(meta.color_slot(0), Some(1));

        // After the last colour of the palette the pad takes the colour
        // of its own slot again (1 -> 2 .. 7 -> None is 7 steps).
        for _ in 0..(HOT_CUE_COLOR_COUNT - 1) {
            meta.cycle_color(0);
        }
        assert_eq!(meta.color_slot(0), None);
    }

    #[test]
    fn the_edit_of_a_name_starts_with_the_name_of_the_pad() {
        let mut meta = HotCueMeta::default();
        meta.set_label(1, Some("Vocal".to_string()));
        let current = meta.label(1).map(str::to_string);

        meta.toggle_edit(1, current.as_deref());
        assert_eq!(meta.edited_slot(), Some(1));
        assert_eq!(meta.edit_text(), Some("Vocal"));

        // The edit of another pad stops the edit of this one.
        meta.toggle_edit(4, None);
        assert_eq!(meta.edited_slot(), Some(4));
        assert_eq!(meta.edit_text(), Some(""));
    }

    #[test]
    fn the_edit_of_a_name_stops_when_the_same_pad_is_pressed_again() {
        let mut meta = HotCueMeta::default();
        meta.toggle_edit(3, None);
        assert_eq!(meta.edited_slot(), Some(3));

        meta.toggle_edit(3, None);
        assert_eq!(meta.edited_slot(), None);
    }

    #[test]
    fn the_text_of_the_edit_is_kept() {
        let mut meta = HotCueMeta::default();
        meta.toggle_edit(0, None);
        meta.set_edit_text("Intro".to_string());
        assert_eq!(meta.edit_text(), Some("Intro"));
    }
}
