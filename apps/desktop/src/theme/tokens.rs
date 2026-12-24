// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! theme/tokens.rs — the colour tokens of the interface.
//!
//! Every colour of PhairDJ is named here.  A panel asks for a token and
//! never names a colour itself, so the look of the interface is decided
//! in one place and its contrast can be checked in one place.

use iced::Color;

use crate::dj::SectionKind;

/// The colour tokens of the PhairDJ interface.
///
/// Every field is a decision about the surface the application draws on.
/// The set is defined once, in [`TOKENS`]; no other module in the
/// application holds a colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tokens {
    /// The window background: deep obsidian.
    pub background: Color,
    /// The background of a card, a panel or a table.
    pub surface: Color,
    /// The background of a raised element: an input, a filled button.
    pub surface_raised: Color,
    /// The background of a hovered element.
    pub surface_hover: Color,
    /// The background of a pressed element.
    pub surface_pressed: Color,
    /// The background of the second row of a table.
    pub surface_striped: Color,
    /// The hairline between two surfaces.
    pub border: Color,
    /// The hairline of a focused element.
    pub border_focus: Color,
    /// The colour of a headline.
    pub text_bright: Color,
    /// The colour of a running text.
    pub text: Color,
    /// The colour of a secondary text.
    pub text_muted: Color,
    /// The colour of a hint or of a disabled text.
    pub text_subtle: Color,
    /// The accent of deck A: cyan.
    pub deck_a: Color,
    /// The accent of deck B: amber.
    pub deck_b: Color,
    /// The accent of the main action and of the open panel.
    pub accent: Color,
    /// The accent of the main action under the mouse.
    pub accent_hover: Color,
    /// The accent of the main action while it is pressed.
    pub accent_pressed: Color,
    /// The colour of a good state.
    pub success: Color,
    /// The colour of a state that needs attention.
    pub warning: Color,
    /// The colour of a bad state.
    pub danger: Color,
    /// The colour of an informational state.
    pub info: Color,
    /// The colour of the first hot cue pad.
    pub hot_cue_1: Color,
    /// The colour of the second hot cue pad.
    pub hot_cue_2: Color,
    /// The colour of the third hot cue pad.
    pub hot_cue_3: Color,
    /// The colour of the fourth hot cue pad.
    pub hot_cue_4: Color,
    /// The colour of the fifth hot cue pad.
    pub hot_cue_5: Color,
    /// The colour of the sixth hot cue pad.
    pub hot_cue_6: Color,
    /// The colour of the seventh hot cue pad.
    pub hot_cue_7: Color,
    /// The colour of the eighth hot cue pad.
    pub hot_cue_8: Color,
    /// The colour of the vocals stem.
    pub stem_vocals: Color,
    /// The colour of the drums stem.
    pub stem_drums: Color,
    /// The colour of the bass stem.
    pub stem_bass: Color,
    /// The colour of the other stem.
    pub stem_other: Color,
    /// The colour of the intro of a track.
    pub section_intro: Color,
    /// The colour of the verse of a track.
    pub section_verse: Color,
    /// The colour of the build of a track.
    pub section_build: Color,
    /// The colour of the drop of a track.
    pub section_drop: Color,
    /// The colour of the break of a track.
    pub section_break: Color,
    /// The colour of the outro of a track.
    pub section_outro: Color,
}

/// The token set of the interface.
///
/// The name of every token says what it is for, not how it looks: the
/// colour of deck A is `deck_a`, not `cyan`.
pub const TOKENS: Tokens = Tokens {
    background: rgb(0x0A0D12),
    surface: rgb(0x141A23),
    surface_raised: rgb(0x1B2230),
    surface_hover: rgb(0x232C3B),
    surface_pressed: rgb(0x10161F),
    surface_striped: rgb(0x111721),
    border: rgb(0x232C3A),
    border_focus: rgb(0x33415A),
    text_bright: rgb(0xE9EEF7),
    text: rgb(0xC6D0DE),
    text_muted: rgb(0x8E9AAC),
    text_subtle: rgb(0x626E7F),
    deck_a: rgb(0x22D3EE),
    deck_b: rgb(0xF5A524),
    accent: rgb(0x22D3EE),
    accent_hover: rgb(0x6EE7F5),
    accent_pressed: rgb(0x0FA9C4),
    success: rgb(0x3DD68C),
    warning: rgb(0xF5A524),
    danger: rgb(0xF76D6D),
    info: rgb(0x6AA6F8),
    // The eight hot cue pads carry eight different colours, so the pads
    // of a deck can be told apart in a fraction of a second.  The four
    // stem colours are a second, separate set: a stem is not a cue
    // point.
    hot_cue_1: rgb(0xFF5C5C),
    hot_cue_2: rgb(0xFFA23A),
    hot_cue_3: rgb(0x46D97F),
    hot_cue_4: rgb(0x5B8FF9),
    hot_cue_5: rgb(0xC084FC),
    hot_cue_6: rgb(0x22D3EE),
    hot_cue_7: rgb(0xF472B6),
    hot_cue_8: rgb(0xFACC15),
    stem_vocals: rgb(0xE879F9),
    stem_drums: rgb(0xFF8A5B),
    stem_bass: rgb(0x2ED3C6),
    stem_other: rgb(0xC4B5FD),
    // The six sections of a track carry six different colours, so the
    // pills of the phrase strip can be told apart in a fraction of a
    // second.  A section is a third set of colours: a section is
    // neither a cue point nor a stem.
    section_intro: rgb(0x7FD1B9),
    section_verse: rgb(0x9BB8D3),
    section_build: rgb(0xF5A524),
    section_drop: rgb(0xFF5C5C),
    section_break: rgb(0x6AA6F8),
    section_outro: rgb(0xC084FC),
};

/// A colour from a hexadecimal value.
///
/// The helper keeps the token set readable: the value is written the way
/// a designer writes it.
const fn rgb(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    )
}

// ---------------------------------------------------------------------------
// The colours of the numbered controls
// ---------------------------------------------------------------------------

/// The colour of a hot cue pad.
///
/// The pads are numbered from one to eight; the colour of the pad is the
/// colour of the marker the pad draws on the waveform, so the pad and
/// its marker are recognised as one thing.
pub fn hot_cue_color(index: usize) -> Color {
    match index {
        0 => TOKENS.hot_cue_1,
        1 => TOKENS.hot_cue_2,
        2 => TOKENS.hot_cue_3,
        3 => TOKENS.hot_cue_4,
        4 => TOKENS.hot_cue_5,
        5 => TOKENS.hot_cue_6,
        6 => TOKENS.hot_cue_7,
        7 => TOKENS.hot_cue_8,
        _ => TOKENS.text_muted,
    }
}

/// The colour of a separated stem.
///
/// The stems are addressed in the order of the engine: 0 = vocals,
/// 1 = drums, 2 = bass, 3 = other.
pub fn stem_color(index: usize) -> Color {
    match index {
        0 => TOKENS.stem_vocals,
        1 => TOKENS.stem_drums,
        2 => TOKENS.stem_bass,
        3 => TOKENS.stem_other,
        _ => TOKENS.text_muted,
    }
}

/// The colour of a section of a track.
///
/// The six sections carry six different colours, so the pills of the
/// phrase strip can be told apart at a glance.
pub fn section_color(kind: SectionKind) -> Color {
    match kind {
        SectionKind::Intro => TOKENS.section_intro,
        SectionKind::Verse => TOKENS.section_verse,
        SectionKind::Build => TOKENS.section_build,
        SectionKind::Drop => TOKENS.section_drop,
        SectionKind::Break => TOKENS.section_break,
        SectionKind::Outro => TOKENS.section_outro,
    }
}
