// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! theme.rs — the token set of the interface and the styles built from it.
//!
//! This module owns every colour of PhairDJ.  Nothing outside it names a
//! colour: a panel asks for a token, the token module turns that token
//! into a widget style.  The result is a single place where the dark
//! studio look is defined and where the contrast of the interface can be
//! checked (see the tests at the end of this file).
//!
//! The palette is deliberately low in saturation.  Colour only carries
//! state — the accent of a deck, the colour of a status badge — and never
//! decoration, which is what UI-002 asks for.
//!
//! The three deck roles have their own colour:
//!
//!   * deck A is cyan, the colour of the left-hand deck,
//!   * deck B is amber, the colour of the right-hand deck,
//!   * the interface accent is the cyan of deck A; it marks the main
//!     action and the panel that is currently open.

use iced::widget::{button, container, scrollable, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

mod studio;
mod tokens;

pub use studio::{
    beat_led_style, danger_button_style, deck_card_style, deck_drop_target_style,
    deck_load_button_style, drop_target_banner_style, hot_cue_clear_style, hot_cue_pad_style,
    meter_clip_button_style, meter_led_style, meter_style, panic_button_style, sampler_pad_style,
    slider_style, time_button_style, toggle_button_style,
};
pub use tokens::{hot_cue_color, section_color, stem_color, TOKENS};

// ---------------------------------------------------------------------------
// Badges
// ---------------------------------------------------------------------------

/// The state a status badge shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusBadge {
    /// Nothing to report.
    Neutral,
    /// The state is good.
    Success,
    /// The state needs attention.
    Warning,
    /// The state is bad.
    Danger,
    /// The state is informational.
    Info,
}

impl StatusBadge {
    /// The colour of the badge.
    pub fn color(self) -> Color {
        match self {
            StatusBadge::Neutral => TOKENS.text_muted,
            StatusBadge::Success => TOKENS.success,
            StatusBadge::Warning => TOKENS.warning,
            StatusBadge::Danger => TOKENS.danger,
            StatusBadge::Info => TOKENS.info,
        }
    }

    /// The name of the state, for the tests and for the documentation.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn label(self) -> &'static str {
        match self {
            StatusBadge::Neutral => "neutral",
            StatusBadge::Success => "success",
            StatusBadge::Warning => "warning",
            StatusBadge::Danger => "danger",
            StatusBadge::Info => "info",
        }
    }
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

/// The theme of the application.
///
/// The palette is derived from the token set, so the background of the
/// window and the accents of the interface are the colours of the
/// tokens.
pub fn theme() -> Theme {
    Theme::custom_with_fn(
        "PhairDJ".to_string(),
        iced::theme::Palette {
            background: TOKENS.background,
            text: TOKENS.text,
            primary: TOKENS.accent,
            success: TOKENS.success,
            danger: TOKENS.danger,
        },
        iced::theme::palette::Extended::generate,
    )
}

// ---------------------------------------------------------------------------
// Button styles
// ---------------------------------------------------------------------------

/// The style of the main action of a panel.
pub fn primary_button_style() -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color) = match status {
            button::Status::Active => (TOKENS.accent, TOKENS.background),
            button::Status::Hovered => (TOKENS.accent_hover, TOKENS.background),
            button::Status::Pressed => (TOKENS.accent_pressed, TOKENS.background),
            button::Status::Disabled => (TOKENS.surface_raised, TOKENS.text_subtle),
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color: TOKENS.border,
                width: 1.0,
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of a secondary action.
pub fn secondary_button_style() -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color) = match status {
            button::Status::Active => (TOKENS.surface_raised, TOKENS.text_bright),
            button::Status::Hovered => (TOKENS.surface_hover, TOKENS.text_bright),
            button::Status::Pressed => (TOKENS.surface_pressed, TOKENS.text_bright),
            button::Status::Disabled => (TOKENS.surface, TOKENS.text_subtle),
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color: TOKENS.border,
                width: 1.0,
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of a button, as the widget takes it.
///
/// The style is boxed, so that the choice between two styles can be made
/// at runtime.
pub type ButtonStyle = Box<dyn Fn(&Theme, button::Status) -> button::Style + 'static>;

/// The style of the button that splits the cue bus.
///
/// The button is lit while the split of the cue bus runs and quiet while
/// the headphones carry the normal blend of the cue signal and the master
/// signal.
///
/// The two styles are different types, so the choice is made here and
/// handed to the panel as one.
pub fn cue_split_button_style(enabled: bool) -> ButtonStyle {
    if enabled {
        Box::new(primary_button_style())
    } else {
        Box::new(secondary_button_style())
    }
}

/// The style of a panel button in the sidebar.
///
/// The panel that is open keeps the accent colour and a filled
/// background; the other panels stay quiet.  The colour of the text
/// follows the state of the button, so the open panel is the one that
/// reads first.
pub fn sidebar_button_style(
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color, border_color) = if active {
            let background = match status {
                button::Status::Active => TOKENS.surface_raised,
                button::Status::Hovered => TOKENS.surface_hover,
                button::Status::Pressed => TOKENS.surface_pressed,
                button::Status::Disabled => TOKENS.surface,
            };
            (background, TOKENS.text_bright, TOKENS.accent)
        } else {
            let background = match status {
                button::Status::Active => TOKENS.surface,
                button::Status::Hovered => TOKENS.surface_raised,
                button::Status::Pressed => TOKENS.surface_pressed,
                button::Status::Disabled => TOKENS.surface,
            };
            (background, TOKENS.text_muted, TOKENS.border)
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color: border_color,
                width: if active { 1.0 } else { 0.0 },
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of a small button that chooses a sort column.
pub fn chip_button_style(
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color, border_color) = if selected {
            (TOKENS.surface_raised, TOKENS.text_bright, TOKENS.accent)
        } else {
            let background = match status {
                button::Status::Active => TOKENS.surface,
                button::Status::Hovered => TOKENS.surface_raised,
                button::Status::Pressed => TOKENS.surface_pressed,
                button::Status::Disabled => TOKENS.surface,
            };
            (background, TOKENS.text_muted, TOKENS.border)
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: iced::border::radius(12.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of a chip that is the target of a drop (LIB-010).
///
/// A chip that takes a track wears the accent of the interface: the DJ
/// sees where the track lands before he lets the mouse go of.
pub fn drop_target_chip_style() -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let background = match status {
            button::Status::Active => TOKENS.accent,
            button::Status::Hovered => TOKENS.accent_hover,
            button::Status::Pressed => TOKENS.accent_pressed,
            button::Status::Disabled => TOKENS.surface_raised,
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color: TOKENS.background,
            border: Border {
                color: TOKENS.accent,
                width: 1.0,
                radius: iced::border::radius(12.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of the head of a column that sorts the table.
///
/// The head of the column the list is sorted by wears the accent, so
/// the DJ sees the order of the list at a glance.  The other heads stay
/// quiet until the mouse is over them.
pub fn sort_header_button_style(
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color, border_color) = if selected {
            (TOKENS.surface_raised, TOKENS.text_bright, TOKENS.accent)
        } else {
            let background = match status {
                button::Status::Active => TOKENS.surface_raised,
                button::Status::Hovered => TOKENS.surface_hover,
                button::Status::Pressed => TOKENS.surface_pressed,
                button::Status::Disabled => TOKENS.surface_raised,
            };
            (background, TOKENS.text_muted, TOKENS.border)
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Container styles
// ---------------------------------------------------------------------------

/// The style of a card: the panel surface and the table.
pub fn card_style() -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.text),
        background: Some(Background::Color(TOKENS.surface)),
        border: Border {
            color: TOKENS.border,
            width: 1.0,
            radius: iced::border::radius(10.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the header of the window.
pub fn header_style() -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.text_bright),
        background: Some(Background::Color(TOKENS.surface)),
        border: Border {
            color: TOKENS.border,
            width: 0.0,
            radius: iced::border::radius(0.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the bar that holds the search field and the actions.
pub fn toolbar_style() -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.text),
        background: Some(Background::Color(TOKENS.surface_raised)),
        border: Border {
            color: TOKENS.border,
            width: 1.0,
            radius: iced::border::radius(8.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of one row of the track table.
///
/// The rows alternate between the plain surface and a slightly darker
/// stripe, so the eye can follow a row across the table.  A hovered row
/// is lifted onto the raised surface; the text keeps its own colour in
/// every state, so a hovered row stays as readable as a resting one.
pub fn table_row_style(
    striped: bool,
    hovered: bool,
) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| {
        let background = if hovered {
            TOKENS.surface_raised
        } else if striped {
            TOKENS.surface_striped
        } else {
            TOKENS.surface
        };

        container::Style {
            text_color: Some(TOKENS.text),
            background: Some(Background::Color(background)),
            border: Border {
                color: TOKENS.border,
                width: 0.0,
                radius: iced::border::radius(0.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of the head of the track table.
pub fn table_header_style() -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.text_muted),
        background: Some(Background::Color(TOKENS.surface_raised)),
        border: Border {
            color: TOKENS.border,
            width: 0.0,
            radius: iced::border::radius(0.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of a status badge.
///
/// The badge carries the state in its border and in its text; the fill
/// is a faint wash of the same colour, so the badge reads as a quiet
/// label and not as a block of colour.
pub fn badge_style(badge: StatusBadge) -> impl Fn(&Theme) -> container::Style + 'static {
    let color = badge.color();

    move |_theme| container::Style {
        text_color: Some(color),
        background: Some(Background::Color(Color::from_rgba(
            color.r, color.g, color.b, 0.14,
        ))),
        border: Border {
            color,
            width: 1.0,
            radius: iced::border::radius(10.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the badge that marks a change of the user.
///
/// The badge carries the accent of the interface: it marks a line that
/// differs from the shipped state, without shouting about it.  Its
/// colour comes from the token set.
pub fn accent_badge_style() -> impl Fn(&Theme) -> container::Style + 'static {
    let color = TOKENS.accent;

    move |_theme| container::Style {
        text_color: Some(color),
        background: Some(Background::Color(Color::from_rgba(
            color.r, color.g, color.b, 0.14,
        ))),
        border: Border {
            color,
            width: 1.0,
            radius: iced::border::radius(10.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the badge that marks a track that played in this
/// session.
///
/// The badge is quiet on purpose: the history of the session is a
/// reminder for the DJ, not an alarm.  Its colours come from the token
/// set, like the colours of every other badge.
pub fn played_badge_style() -> impl Fn(&Theme) -> container::Style + 'static {
    let color = TOKENS.text_subtle;

    move |_theme| container::Style {
        text_color: Some(color),
        background: Some(Background::Color(Color::from_rgba(
            color.r, color.g, color.b, 0.10,
        ))),
        border: Border {
            color,
            width: 1.0,
            radius: iced::border::radius(10.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of a deck chip in the header.
///
/// The chip names the deck and carries the colour of that deck; it is a
/// label, not a control.
pub fn deck_chip_style(color: Color) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(color),
        background: Some(Background::Color(Color::from_rgba(
            color.r, color.g, color.b, 0.12,
        ))),
        border: Border {
            color,
            width: 1.0,
            radius: iced::border::radius(4.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the accent bar that marks the open panel.
pub fn accent_bar_style(color: Color) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(color),
        background: Some(Background::Color(color)),
        border: Border {
            color,
            width: 0.0,
            radius: iced::border::radius(2.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the card that shows the line that is sung at the moment.
///
/// The card is the most prominent element of the lyrics panel: it stands
/// on the raised surface and wears the accent of its deck as a wide
/// border, so the current line is found at a glance.
pub fn lyrics_now_style(accent: Color) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.text_bright),
        background: Some(Background::Color(TOKENS.surface_raised)),
        border: Border {
            color: accent,
            width: 2.0,
            radius: iced::border::radius(10.0),
        },
        shadow: Shadow::default(),
    }
}

// ---------------------------------------------------------------------------
// Input and scroll styles
// ---------------------------------------------------------------------------

/// The style of the search field and of the path editor.
pub fn text_input_style() -> impl Fn(&Theme, text_input::Status) -> text_input::Style + 'static {
    move |_theme, status| {
        let border_color = match status {
            text_input::Status::Active => TOKENS.border_focus,
            text_input::Status::Hovered => TOKENS.border_focus,
            text_input::Status::Focused => TOKENS.accent,
            text_input::Status::Disabled => TOKENS.border,
        };

        text_input::Style {
            background: Background::Color(TOKENS.background),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: iced::border::radius(6.0),
            },
            icon: TOKENS.text_muted,
            placeholder: TOKENS.text_subtle,
            value: TOKENS.text_bright,
            selection: TOKENS.accent,
        }
    }
}

/// The style of the scrollable areas.
///
/// The scrollbar is a thin line in the border colour; it does not
/// compete with the content of the table.
pub fn scrollable_style() -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style + 'static {
    move |_theme, _status| {
        let rail = scrollable::Rail {
            background: None,
            border: Border {
                color: TOKENS.border,
                width: 0.0,
                radius: iced::border::radius(4.0),
            },
            scroller: scrollable::Scroller {
                color: TOKENS.border_focus,
                border: Border {
                    color: TOKENS.border_focus,
                    width: 0.0,
                    radius: iced::border::radius(4.0),
                },
            },
        };

        scrollable::Style {
            container: container::Style {
                text_color: None,
                background: None,
                border: Border {
                    color: TOKENS.border,
                    width: 0.0,
                    radius: iced::border::radius(0.0),
                },
                shadow: Shadow::default(),
            },
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Contrast
// ---------------------------------------------------------------------------

/// The relative luminance of a colour, between 0.0 and 1.0.
///
/// The formula is the one of the W3C (WCAG 2.1): the sRGB components
/// are linearised before they are weighted.
#[cfg_attr(not(test), allow(dead_code))]
pub fn relative_luminance(color: Color) -> f32 {
    fn linearise(channel: f32) -> f32 {
        if channel <= 0.039_28 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }

    0.2126 * linearise(color.r) + 0.7152 * linearise(color.g) + 0.0722 * linearise(color.b)
}

/// The contrast ratio of two colours, between 1.0 and 21.0.
///
/// A ratio of 4.5 is the threshold of the WCAG for a running text, 3.0
/// the one for a large text and for a graphic element.
#[cfg_attr(not(test), allow(dead_code))]
pub fn contrast_ratio(foreground: Color, background: Color) -> f32 {
    let lighter = relative_luminance(foreground).max(relative_luminance(background));
    let darker = relative_luminance(foreground).min(relative_luminance(background));

    (lighter + 0.05) / (darker + 0.05)
}

#[cfg(test)]
mod tests;
