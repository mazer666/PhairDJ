// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! theme/studio.rs — the styles of the DJ studio.
//!
//! The studio needs three styles that the rest of the interface does
//! not have: a slider that carries the colour of a deck, a card that
//! frames a deck and a button that can be latched (the loop, the kill,
//! the panic mute).
//!
//! The colours still come from the token set of the parent module; this
//! file only turns them into widget styles.

use iced::widget::{button, container, slider};
use iced::{Background, Border, Color, Shadow, Theme};

use super::TOKENS;

/// The style of a slider that belongs to a deck.
///
/// The rail carries the accent of the deck, so the position of the
/// fader of deck A and of deck B can be told apart at a glance.
pub fn slider_style(accent: Color) -> impl Fn(&Theme, slider::Status) -> slider::Style + 'static {
    move |_theme, status| {
        let color = match status {
            slider::Status::Active => accent,
            slider::Status::Hovered => accent,
            slider::Status::Dragged => accent,
        };

        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(color),
                    Background::Color(TOKENS.surface_raised),
                ),
                width: 4.0,
                border: Border {
                    color: TOKENS.border,
                    width: 0.0,
                    radius: iced::border::radius(2.0),
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 7.0 },
                background: Background::Color(color),
                border_width: 1.0,
                border_color: TOKENS.background,
            },
        }
    }
}

/// The style of the card that frames a deck.
///
/// The border of the card carries the accent of the deck, so the two
/// decks stay apart even when both show a track.
pub fn deck_card_style(accent: Color) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.text),
        background: Some(Background::Color(TOKENS.surface)),
        border: Border {
            color: accent,
            width: 1.0,
            radius: iced::border::radius(10.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the card of a deck that is the target of a drop.
///
/// The card of a deck that would take the dragged file carries a wide
/// border in the accent of the deck and a faint wash of the same
/// colour, so the DJ sees where the file lands before letting it go.
pub fn deck_drop_target_style(accent: Color) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.text),
        background: Some(Background::Color(Color::from_rgba(
            accent.r, accent.g, accent.b, 0.10,
        ))),
        border: Border {
            color: accent,
            width: 2.0,
            radius: iced::border::radius(10.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the banner that marks the target of a dropped file.
///
/// The banner is filled with the accent of the deck and carries the
/// background colour as its text, so it is read in a fraction of a
/// second.
pub fn drop_target_banner_style(accent: Color) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.background),
        background: Some(Background::Color(accent)),
        border: Border {
            color: accent,
            width: 1.0,
            radius: iced::border::radius(6.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of a button that stays pressed, like the loop or a kill.
///
/// A latched button keeps its accent; a released one stays quiet.
pub fn toggle_button_style(
    active: bool,
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color, border_color) = if active {
            let background = match status {
                button::Status::Active => accent,
                button::Status::Hovered => accent,
                button::Status::Pressed => accent,
                button::Status::Disabled => TOKENS.surface_raised,
            };
            (background, TOKENS.background, accent)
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
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of a button that is red while it is engaged.
///
/// The panic mute and the recorder of the macros share the style: a
/// button that changes the behaviour of the studio must be read in a
/// fraction of a second.
pub fn danger_button_style(
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color) = if active {
            let background = match status {
                button::Status::Active => TOKENS.danger,
                button::Status::Hovered => TOKENS.danger,
                button::Status::Pressed => TOKENS.danger,
                button::Status::Disabled => TOKENS.surface_raised,
            };
            (background, TOKENS.background)
        } else {
            let background = match status {
                button::Status::Active => TOKENS.surface_raised,
                button::Status::Hovered => TOKENS.surface_hover,
                button::Status::Pressed => TOKENS.surface_pressed,
                button::Status::Disabled => TOKENS.surface,
            };
            (background, TOKENS.danger)
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color: TOKENS.danger,
                width: 1.0,
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of the panic mute button.
///
/// The button is red when it is engaged, because the panic mute is the
/// one control of the mixer that must be read in a fraction of a
/// second.
pub fn panic_button_style(
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    danger_button_style(active)
}

/// The style of the small button that loads a track onto a deck.
///
/// The button carries the accent of the deck it loads onto.
pub fn deck_load_button_style(
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color) = match status {
            button::Status::Active => (
                Background::Color(Color::from_rgba(accent.r, accent.g, accent.b, 0.18)),
                accent,
            ),
            button::Status::Hovered => (
                Background::Color(Color::from_rgba(accent.r, accent.g, accent.b, 0.28)),
                accent,
            ),
            button::Status::Pressed => (
                Background::Color(Color::from_rgba(accent.r, accent.g, accent.b, 0.38)),
                accent,
            ),
            button::Status::Disabled => (Background::Color(TOKENS.surface), TOKENS.text_subtle),
        };

        button::Style {
            background: Some(background),
            text_color,
            border: Border {
                color: accent,
                width: 1.0,
                radius: iced::border::radius(4.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of the box that holds a level meter.
pub fn meter_style() -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(TOKENS.text_muted),
        background: Some(Background::Color(TOKENS.background)),
        border: Border {
            color: TOKENS.border,
            width: 1.0,
            radius: iced::border::radius(4.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of one LED of the meter of the master.
///
/// A lit LED wears the colour of the state it names: the danger colour
/// of the token set, because a peak that reaches the ceiling of the
/// output is a bad state.  An LED that is not lit keeps the raised
/// surface and a quiet text, so the strip of the LEDs reads the same
/// way whether the LEDs burn or not.
pub fn meter_led_style(lit: bool, color: Color) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_theme| container::Style {
        text_color: Some(if lit {
            TOKENS.background
        } else {
            TOKENS.text_subtle
        }),
        background: Some(Background::Color(if lit {
            color
        } else {
            TOKENS.surface_raised
        })),
        border: Border {
            color: if lit { color } else { TOKENS.border },
            width: 1.0,
            radius: iced::border::radius(3.0),
        },
        shadow: Shadow::default(),
    }
}

/// The style of the badge of the clip of the meter of the master.
///
/// The badge is a button: a click acknowledges the clip.  A latched
/// badge wears the danger colour of the token set, because a peak that
/// reached the ceiling of the output is a bad state; a badge that is
/// not latched keeps the raised surface and a quiet text, so the strip
/// of the meter reads the same way whether the badge burns or not.
pub fn meter_clip_button_style(
    latched: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color, border) = if latched {
            (TOKENS.danger, TOKENS.background, TOKENS.danger)
        } else {
            match status {
                button::Status::Hovered => (TOKENS.surface_hover, TOKENS.text_muted, TOKENS.border),
                button::Status::Pressed => {
                    (TOKENS.surface_pressed, TOKENS.text_muted, TOKENS.border)
                }
                _ => (TOKENS.surface_raised, TOKENS.text_subtle, TOKENS.border),
            }
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color: border,
                width: 1.0,
                radius: iced::border::radius(3.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of one LED of the beat counter of a deck.
///
/// The LED is a small square of the colour it carries: the colour of the
/// deck on the downbeat, the info colour on the other beats.  A LED that
/// is not lit keeps the raised surface, so the strip reads as four beats
/// even when the deck has no beatgrid.
pub fn beat_led_style(color: Color) -> impl Fn(&Theme) -> container::Style + 'static {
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

/// The style of the time readout of a deck.
///
/// The readout is a button, because a click switches it between the
/// remaining and the elapsed time.  While the track is about to end the
/// readout wears the danger colour of the token set: the DJ must see
/// the end of the track before the room hears it.
pub fn time_button_style(
    ending_soon: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color, border_color) = if ending_soon {
            let background = match status {
                button::Status::Active => {
                    Color::from_rgba(TOKENS.danger.r, TOKENS.danger.g, TOKENS.danger.b, 0.18)
                }
                button::Status::Hovered => {
                    Color::from_rgba(TOKENS.danger.r, TOKENS.danger.g, TOKENS.danger.b, 0.28)
                }
                button::Status::Pressed => {
                    Color::from_rgba(TOKENS.danger.r, TOKENS.danger.g, TOKENS.danger.b, 0.38)
                }
                button::Status::Disabled => TOKENS.surface,
            };
            (background, TOKENS.danger, TOKENS.danger)
        } else {
            let background = match status {
                button::Status::Active => TOKENS.surface,
                button::Status::Hovered => TOKENS.surface_raised,
                button::Status::Pressed => TOKENS.surface_pressed,
                button::Status::Disabled => TOKENS.surface,
            };
            (background, TOKENS.text_bright, TOKENS.border)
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
// Hot cue pads
// ---------------------------------------------------------------------------

/// The style of a hot cue pad.
///
/// An armed pad is filled with its own colour and carries the background
/// colour as its text, so the pad stands out from the empty ones.  An
/// empty pad keeps the outline of its colour and stays quiet.
pub fn hot_cue_pad_style(
    color: Color,
    armed: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color) = if armed {
            let background = match status {
                button::Status::Active => color,
                button::Status::Hovered => color,
                button::Status::Pressed => color,
                button::Status::Disabled => TOKENS.surface_raised,
            };
            (background, TOKENS.background)
        } else {
            let background = match status {
                button::Status::Active => TOKENS.surface,
                button::Status::Hovered => TOKENS.surface_hover,
                button::Status::Pressed => TOKENS.surface_pressed,
                button::Status::Disabled => TOKENS.surface,
            };
            (background, color)
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color,
                width: 1.0,
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}

/// The style of the small button that clears a hot cue point.
///
/// The button is the same colour as the pad it belongs to; it stays
/// quiet until the mouse is over it.
pub fn hot_cue_clear_style(
    color: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color) = match status {
            button::Status::Active => (TOKENS.surface, color),
            button::Status::Hovered => (TOKENS.surface_hover, color),
            button::Status::Pressed => (TOKENS.surface_pressed, color),
            button::Status::Disabled => (TOKENS.surface, TOKENS.text_subtle),
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color,
                width: 1.0,
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Performance sampler
// ---------------------------------------------------------------------------

/// The style of a pad of the performance sampler.
///
/// A pad that sounds is filled with the accent of the sampler, so the
/// DJ sees which pad is playing without reading a word.  A quiet pad
/// keeps the outline of the accent and shows the name of its sample.
pub fn sampler_pad_style(
    color: Color,
    playing: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, text_color) = if playing {
            let background = match status {
                button::Status::Active => color,
                button::Status::Hovered => color,
                button::Status::Pressed => color,
                button::Status::Disabled => TOKENS.surface_raised,
            };
            (background, TOKENS.background)
        } else {
            let background = match status {
                button::Status::Active => TOKENS.surface,
                button::Status::Hovered => TOKENS.surface_hover,
                button::Status::Pressed => TOKENS.surface_pressed,
                button::Status::Disabled => TOKENS.surface,
            };
            (background, color)
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color,
                width: 1.0,
                radius: iced::border::radius(6.0),
            },
            shadow: Shadow::default(),
        }
    }
}
