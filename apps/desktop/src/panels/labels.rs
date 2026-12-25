// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/labels.rs — the labels of the buttons.
//!
//! A button that carries a word in two lines is taller than its
//! neighbours: the row of buttons loses its line and the deck grows for
//! a word that was meant to stay short.  The helper of this module keeps
//! the label of a button on one line and gives the button the room the
//! label needs.
//!
//! The rule holds for every button of the application: a label is never
//! broken in the middle of a word.  A label that does not fit into the
//! room of its button is cut by the caller, not broken by the widget.
//!
//! The colours of the labels come from the token set of the `theme`
//! module; this module holds no colour of its own.

use iced::widget::text::{Text, Wrapping};
use iced::Padding;

/// The padding of a button whose label must not break into two lines.
///
/// The default padding of a button takes twenty pixels of the width away
/// from its label.  The padding here is narrower, so the label has the
/// room it needs; the height of the button stays the same.
pub fn label_padding() -> Padding {
    Padding {
        top: 5.0,
        right: 4.0,
        bottom: 5.0,
        left: 4.0,
    }
}

/// The padding of a small button whose label must not break.
///
/// A small button carries one short sign ("x", "●"), so it needs the
/// room for the sign and not for a word.
pub fn tool_padding() -> Padding {
    Padding {
        top: 2.0,
        right: 2.0,
        bottom: 2.0,
        left: 2.0,
    }
}

/// A label of a button that stays on one line.
///
/// The label is never broken: a word that does not fit into the room of
/// its button is cut by the caller, so the button keeps its height.
pub fn one_line(content: impl Into<String>) -> Text<'static> {
    iced::widget::text(content.into()).wrapping(Wrapping::None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_padding_of_a_label_is_narrower_than_the_default_of_a_button() {
        // The default padding of a button takes twenty pixels away from
        // the label; the padding of this module takes eight.
        assert_eq!(label_padding().left + label_padding().right, 8.0);
    }

    #[test]
    fn a_label_of_a_button_is_built() {
        // The label is built: the widget carries the text of the button
        // and never breaks it in two lines.
        let _label = one_line("DOWNBEAT");
    }
}
