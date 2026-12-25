// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/field.rs — the text field of the DJ.
//!
//! Every text field of the shell is built here, so that all of them
//! carry the two things the guard of the typing needs:
//!
//!   * the stable identity of the field, so that the tree of `iced`
//!     knows one field from another;
//!   * the report of the click of the DJ, so that the keyboard belongs
//!     to the field from the moment the DJ clicks into it — not only
//!     from the first character on.
//!
//! The click is read from the *release* of the mouse button and not
//! from its press: `iced` gives the press of the mouse to the text
//! field itself (the field takes the focus there) and does not let it
//! pass to the area around it.  The release is the first moment the
//! window hears of the click, and it comes after the press that gave
//! the keyboard back to the studio.

use iced::widget::{mouse_area, text_input};
use iced::Element;

use crate::app::{id_of, Message, TextField};

/// A text field of the DJ.
///
/// The field keeps the identity of [`TextField`] and reports the click
/// of the DJ.
pub fn text_field<'a>(
    field: TextField,
    input: text_input::TextInput<'a, Message>,
) -> Element<'a, Message> {
    mouse_area(input.id(id_of(field)))
        .on_release(Message::TextFieldClicked(field))
        .into()
}
