// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! camelot.rs — the Camelot wheel: the keys of the tracks and their
//! harmonic fit.
//!
//! The module is pure: it reads a key as text and answers questions
//! about it.  No window, no widget, no I/O — the tests can therefore
//! prove the whole wheel without a display server.
//!
//! The wheel lives in the library and not in the interface, because two
//! places need it: the smart crates of the library match a key against
//! the wheel, and the interface shows the badge of the wheel.  One wheel
//! for both, so a crate that asks for "8A" and a badge that reads
//! "8A · Am" can never disagree.
//!
//! Two spellings are understood:
//!
//!   * the standard spelling of a key ("Am", "C", "F#m", "Bbm", "Db",
//!     "G#"), with an optional sharp or flat and an optional minor
//!     marker;
//!   * the code of the Camelot wheel ("1A" … "12B"), where the letter
//!     A marks a minor key and the letter B a major key.
//!
//! The wheel numbers its hours clockwise: 1B is B major, and the major
//! keys run through F#, Db, Ab, Eb, Bb, F, C, G, D, A, E until 12B.  The
//! minor key of an hour carries the letter A; it is the relative minor
//! of the major key of the same hour (8A is A minor, the relative minor
//! of C major in 8B).
//!
//! The wheel is the vocabulary of the harmonic matching: two keys fit
//! together when they are the same key, when they stand one hour apart
//! (the wheel wraps around, so 12 and 1 are neighbours), or when they
//! share an hour (the relative major and the relative minor of that
//! hour).

/// The letter of the Camelot wheel.
///
/// The letter tells the mode of the key: A is a minor key, B is a
/// major key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CamelotLetter {
    /// The minor key of an hour.
    A,
    /// The major key of an hour.
    B,
}

impl CamelotLetter {
    /// The letter as it is written on the wheel.
    pub fn as_char(self) -> char {
        match self {
            CamelotLetter::A => 'A',
            CamelotLetter::B => 'B',
        }
    }
}

/// The names of the major key of every hour of the wheel.
///
/// The table is indexed by the hour minus one: the hour 1 holds B major,
/// the hour 8 holds C major.
const MAJOR_NAMES: [&str; 12] = [
    "B", "F#", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E",
];

/// The names of the minor key of every hour of the wheel.
///
/// The table is indexed by the hour minus one, like [`MAJOR_NAMES`].
const MINOR_NAMES: [&str; 12] = [
    "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m",
];

/// A key on the Camelot wheel.
///
/// The key is a pair: the hour of the wheel and the letter that tells
/// the mode.  Both are always in range, so a key of this type can be
/// shown to the user without a further check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CamelotKey {
    /// The hour of the wheel, 1 … 12.
    number: u8,
    /// The letter of the wheel.
    letter: CamelotLetter,
}

impl CamelotKey {
    /// A key of the wheel.
    fn new(number: u8, letter: CamelotLetter) -> Option<Self> {
        if !(1..=12).contains(&number) {
            return None;
        }
        Some(Self { number, letter })
    }

    /// The key of a pitch class in a mode.
    ///
    /// The pitch class counts the semitones above C: C is zero, C# is
    /// one, A is nine.  A minor key sits on the hour of its relative
    /// major, three semitones above it.
    pub fn from_pitch_class(pitch_class: u8, minor: bool) -> Self {
        let relative_major = if minor {
            (pitch_class + 3) % 12
        } else {
            pitch_class % 12
        };

        // The hours of the wheel follow the circle of fifths: the hour
        // of a key grows by one with every fifth above it.  The fifth of
        // a pitch class is the seventh of it, counted around the twelve
        // semitones.
        let fifths = (7 * u32::from(relative_major)) % 12;

        // The fifths start at the hour eight, which holds C major.
        let number = ((fifths + 7) % 12 + 1) as u8;

        let letter = if minor {
            CamelotLetter::A
        } else {
            CamelotLetter::B
        };

        Self { number, letter }
    }

    /// Read a key, in either spelling.
    ///
    /// The text may be a standard key ("Am", "F#m", "Db") or a code of
    /// the wheel ("8A", "12B").  Surrounding spaces are ignored.
    pub fn parse(text: &str) -> Option<Self> {
        parse_standard(text).or_else(|| parse_code(text))
    }

    /// True when the key is a minor key.
    pub fn is_minor(&self) -> bool {
        self.letter == CamelotLetter::A
    }

    /// The position of the key on the wheel.
    ///
    /// The answer is the hour of the wheel and the rank of its letter:
    /// the hour runs from one to twelve, the letter A (a minor key)
    /// comes before the letter B (a major key), the way the codes of the
    /// wheel are written ("8A" before "8B").  Two keys can therefore be
    /// ordered the way the wheel orders them.
    pub fn wheel_position(&self) -> (u8, u8) {
        let letter = match self.letter {
            CamelotLetter::A => 0,
            CamelotLetter::B => 1,
        };
        (self.number, letter)
    }

    /// The code of the wheel, for example "8A".
    pub fn format(&self) -> String {
        format!("{}{}", self.number, self.letter.as_char())
    }

    /// The standard name of the key, for example "Am".
    ///
    /// The name is the one of the hour of the wheel, so the same key
    /// always carries the same name.
    pub fn standard_name(&self) -> &'static str {
        let index = (self.number - 1) as usize;

        if self.is_minor() {
            MINOR_NAMES[index]
        } else {
            MAJOR_NAMES[index]
        }
    }

    /// The pitch class of the key: the semitones above C.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pitch_class(&self) -> u8 {
        // The hour tells the position on the circle of fifths; the
        // fifths of a pitch class are the seventh of it.
        let fifths = (self.number + 4) % 12;
        let major = ((7 * u32::from(fifths)) % 12) as u8;

        if self.is_minor() {
            (major + 9) % 12
        } else {
            major
        }
    }

    /// True when the two keys fit together harmonically.
    ///
    /// Two keys fit together when they are the same key, when they
    /// stand one hour apart on the wheel — the wheel wraps around, so
    /// the hours twelve and one are neighbours — or when they share an
    /// hour, which is the case of a major key and its relative minor.
    pub fn is_harmonically_compatible_with(&self, other: &Self) -> bool {
        if self == other {
            return true;
        }

        // The same hour: the relative major and the relative minor.
        if self.number == other.number {
            return true;
        }

        if self.letter != other.letter {
            return false;
        }

        let distance = i32::from(self.number) - i32::from(other.number);
        let distance = distance.unsigned_abs();

        // One hour apart, on either side of the wheel.
        distance == 1 || distance == 11
    }
}

// ---------------------------------------------------------------------------
// Reading a key
// ---------------------------------------------------------------------------

/// Read a key, in either spelling.
///
/// The function is the entry point of the module for the panels: it
/// takes the text of the library and gives back the key of the wheel.
pub fn parse(text: &str) -> Option<CamelotKey> {
    CamelotKey::parse(text)
}

/// Read a key in the standard spelling.
///
/// The spelling is a letter of the scale, an optional sharp or flat and
/// an optional mode marker: "C", "F#", "Db", "Am", "F#m", "A minor".
fn parse_standard(text: &str) -> Option<CamelotKey> {
    let trimmed = text.trim();
    let mut characters = trimmed.chars();

    let root = characters.next()?;
    let base = root_pitch_class(root)?;

    let mut accidental = 0i32;
    let mut mode_text = String::new();

    for character in characters {
        match character {
            '#' => accidental += 1,
            'b' => accidental -= 1,
            other => mode_text.push(other),
        }
    }

    let minor = match mode_text.trim().to_ascii_lowercase().as_str() {
        "" | "maj" | "major" => false,
        "m" | "min" | "minor" => true,
        _ => return None,
    };

    let pitch_class = (i32::from(base) + accidental).rem_euclid(12) as u8;

    Some(CamelotKey::from_pitch_class(pitch_class, minor))
}

/// Read a key in the spelling of the wheel: "1A" … "12B".
fn parse_code(text: &str) -> Option<CamelotKey> {
    let trimmed = text.trim();

    let split = trimmed
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(trimmed.len());

    let (digits, letter) = trimmed.split_at(split);

    if digits.is_empty() {
        return None;
    }

    let number: u8 = digits.parse().ok()?;
    let letter = match letter.trim().to_ascii_uppercase().as_str() {
        "A" => CamelotLetter::A,
        "B" => CamelotLetter::B,
        _ => return None,
    };

    CamelotKey::new(number, letter)
}

/// True when the text is a code of the wheel rather than a standard key.
fn is_code(text: &str) -> bool {
    let trimmed = text.trim();
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();

    digits > 0 && digits < trimmed.len()
}

/// The pitch class of a letter of the scale: C is zero, D is two.
fn root_pitch_class(root: char) -> Option<u8> {
    match root.to_ascii_uppercase() {
        'C' => Some(0),
        'D' => Some(2),
        'E' => Some(4),
        'F' => Some(5),
        'G' => Some(7),
        'A' => Some(9),
        'B' => Some(11),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// The harmonic fit
// ---------------------------------------------------------------------------

/// True when two keys fit together harmonically.
///
/// Both keys may be written in either spelling.  A key that cannot be
/// read fits to nothing: the interface must not claim a match it has
/// not understood.
#[cfg(test)]
pub fn is_harmonically_compatible(first: &str, second: &str) -> bool {
    let (Some(first), Some(second)) = (parse(first), parse(second)) else {
        return false;
    };

    first.is_harmonically_compatible_with(&second)
}

/// True when a key fits to one of the given keys.
///
/// The function answers the question of the library: does this track
/// fit to what is on one of the decks?
pub fn is_compatible_with_any(candidate: &str, references: &[&str]) -> bool {
    let Some(candidate) = parse(candidate) else {
        return false;
    };

    references.iter().any(|reference| {
        parse(reference)
            .map(|reference| candidate.is_harmonically_compatible_with(&reference))
            .unwrap_or(false)
    })
}

// ---------------------------------------------------------------------------
// The badge
// ---------------------------------------------------------------------------

/// The badge of a key: the code of the wheel and the name of the key.
///
/// The badge keeps the spelling of the library: a track that was filed
/// as "G#" is shown as "G#", not as the enharmonic "Ab" of the wheel.
/// A key that was filed as a code of the wheel is shown with the name
/// of that hour, because the code alone says nothing about the notes.
pub fn badge(text: &str) -> Option<String> {
    let key = parse(text)?;

    if is_code(text) {
        Some(format!("{} · {}", key.format(), key.standard_name()))
    } else {
        Some(format!("{} · {}", key.format(), text.trim()))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The code of the wheel of a key.
    fn code(text: &str) -> String {
        parse(text).expect("the key must be readable").format()
    }

    // -----------------------------------------------------------------------
    // The standard keys
    // -----------------------------------------------------------------------

    #[test]
    fn the_major_keys_sit_on_their_hour_of_the_wheel() {
        assert_eq!(code("C"), "8B");
        assert_eq!(code("G"), "9B");
        assert_eq!(code("D"), "10B");
        assert_eq!(code("A"), "11B");
        assert_eq!(code("E"), "12B");
        assert_eq!(code("B"), "1B");
        assert_eq!(code("F#"), "2B");
        assert_eq!(code("Db"), "3B");
        assert_eq!(code("Ab"), "4B");
        assert_eq!(code("Eb"), "5B");
        assert_eq!(code("Bb"), "6B");
        assert_eq!(code("F"), "7B");
    }

    #[test]
    fn the_minor_keys_sit_on_the_hour_of_their_relative_major() {
        assert_eq!(code("Am"), "8A");
        assert_eq!(code("Em"), "9A");
        assert_eq!(code("Bm"), "10A");
        assert_eq!(code("F#m"), "11A");
        assert_eq!(code("C#m"), "12A");
        assert_eq!(code("Abm"), "1A");
        assert_eq!(code("Ebm"), "2A");
        assert_eq!(code("Bbm"), "3A");
        assert_eq!(code("Fm"), "4A");
        assert_eq!(code("Cm"), "5A");
        assert_eq!(code("Gm"), "6A");
        assert_eq!(code("Dm"), "7A");
    }

    #[test]
    fn the_mode_marker_is_read_in_its_long_form() {
        assert_eq!(code("a minor"), "8A");
        assert_eq!(code("A MIN"), "8A");
        assert_eq!(code("C major"), "8B");
        assert_eq!(code("Cmaj"), "8B");
    }

    #[test]
    fn the_spaces_around_a_key_do_not_matter() {
        assert_eq!(code("  Am  "), "8A");
        assert_eq!(code("\tC\n"), "8B");
    }

    #[test]
    fn the_sharps_and_the_flats_are_the_enharmonic_neighbours() {
        // G# is the sharp of the hour four, the same hour as Ab.
        assert_eq!(code("G#"), code("Ab"));
        // D# is the sharp of the hour five, the same hour as Eb.
        assert_eq!(code("D#"), code("Eb"));
        // F# is the sharp of the hour two, the same hour as Gb.
        assert_eq!(code("F#"), code("Gb"));
    }

    #[test]
    fn a_text_that_is_no_key_is_not_read() {
        assert!(parse("").is_none());
        assert!(parse("H").is_none());
        assert!(parse("Blue Monday").is_none());
        assert!(parse("13A").is_none());
        assert!(parse("0B").is_none());
        assert!(parse("8C").is_none());
    }

    // -----------------------------------------------------------------------
    // The codes of the wheel
    // -----------------------------------------------------------------------

    #[test]
    fn the_codes_of_the_wheel_are_read() {
        assert_eq!(code("1A"), "1A");
        assert_eq!(code("12B"), "12B");
        assert_eq!(code("8a"), "8A");
        assert_eq!(code(" 9b "), "9B");
    }

    #[test]
    fn a_code_and_a_key_of_the_same_hour_are_the_same_key() {
        assert_eq!(code("8B"), code("C"));
        assert_eq!(code("8A"), code("Am"));
        assert_eq!(code("3A"), code("Bbm"));
        assert_eq!(code("11A"), code("F#m"));
    }

    // -----------------------------------------------------------------------
    // The names of the wheel
    // -----------------------------------------------------------------------

    #[test]
    fn the_name_of_an_hour_is_the_name_of_its_key() {
        assert_eq!(parse("8B").unwrap().standard_name(), "C");
        assert_eq!(parse("8A").unwrap().standard_name(), "Am");
        assert_eq!(parse("3A").unwrap().standard_name(), "Bbm");
        assert_eq!(parse("1B").unwrap().standard_name(), "B");
    }

    #[test]
    fn the_pitch_class_of_a_key_is_the_number_of_semitones_above_c() {
        assert_eq!(parse("C").unwrap().pitch_class(), 0);
        assert_eq!(parse("C#").unwrap().pitch_class(), 1);
        assert_eq!(parse("Db").unwrap().pitch_class(), 1);
        assert_eq!(parse("A").unwrap().pitch_class(), 9);
        assert_eq!(parse("Am").unwrap().pitch_class(), 9);
        assert_eq!(parse("B").unwrap().pitch_class(), 11);
    }

    #[test]
    fn the_pitch_class_survives_the_round_trip_over_the_wheel() {
        for number in 1..=12u8 {
            for letter in [CamelotLetter::A, CamelotLetter::B] {
                let key = CamelotKey::new(number, letter).unwrap();
                let back = CamelotKey::from_pitch_class(key.pitch_class(), key.is_minor());

                assert_eq!(back, key, "{}{:?}", number, letter);
            }
        }
    }

    // -----------------------------------------------------------------------
    // The harmonic fit
    // -----------------------------------------------------------------------

    #[test]
    fn a_key_fits_to_itself() {
        assert!(is_harmonically_compatible("Am", "Am"));
        assert!(is_harmonically_compatible("C", "8B"));
        assert!(is_harmonically_compatible("8A", "Am"));
    }

    #[test]
    fn a_key_fits_to_its_neighbour_on_the_wheel() {
        // One hour apart, same letter.
        assert!(is_harmonically_compatible("8A", "9A"));
        assert!(is_harmonically_compatible("9A", "8A"));
        assert!(is_harmonically_compatible("8B", "9B"));
        assert!(is_harmonically_compatible("1A", "2A"));
    }

    #[test]
    fn the_wheel_wraps_around_between_the_twelve_and_the_one() {
        assert!(is_harmonically_compatible("12A", "1A"));
        assert!(is_harmonically_compatible("1A", "12A"));
        assert!(is_harmonically_compatible("12B", "1B"));
        assert!(is_harmonically_compatible("1B", "12B"));
    }

    #[test]
    fn the_relative_major_and_the_relative_minor_share_their_hour() {
        assert!(is_harmonically_compatible("8A", "8B"));
        assert!(is_harmonically_compatible("8B", "8A"));
        assert!(is_harmonically_compatible("Am", "C"));
        assert!(is_harmonically_compatible("C", "Am"));
    }

    #[test]
    fn the_keys_that_are_far_apart_do_not_fit() {
        assert!(!is_harmonically_compatible("C", "Db"));
        assert!(!is_harmonically_compatible("Am", "Bm"));
        assert!(!is_harmonically_compatible("8A", "10A"));
        assert!(!is_harmonically_compatible("3B", "9B"));
    }

    #[test]
    fn a_key_that_cannot_be_read_fits_to_nothing() {
        assert!(!is_harmonically_compatible("", "C"));
        assert!(!is_harmonically_compatible("C", ""));
        assert!(!is_harmonically_compatible("Blue Monday", "C"));
    }

    #[test]
    fn a_key_fits_to_one_of_the_given_keys() {
        assert!(is_compatible_with_any("Am", &["C"]));
        assert!(is_compatible_with_any("C", &["Fm", "C"]));
        assert!(!is_compatible_with_any("C", &["Em", "Fm"]));
        assert!(!is_compatible_with_any("Blue Monday", &["C"]));
        assert!(!is_compatible_with_any("C", &[]));
    }

    // -----------------------------------------------------------------------
    // The badge
    // -----------------------------------------------------------------------

    #[test]
    fn the_badge_shows_the_code_and_the_name_of_the_library() {
        assert_eq!(badge("Am").unwrap(), "8A · Am");
        assert_eq!(badge("C").unwrap(), "8B · C");
        assert_eq!(badge("Bbm").unwrap(), "3A · Bbm");
    }

    #[test]
    fn the_badge_of_a_code_shows_the_name_of_the_hour() {
        assert_eq!(badge("8A").unwrap(), "8A · Am");
        assert_eq!(badge("12B").unwrap(), "12B · E");
    }

    #[test]
    fn a_track_without_a_key_has_no_badge() {
        assert!(badge("").is_none());
        assert!(badge("unknown").is_none());
    }
}
