// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! glob.rs — Minimal glob matching for the scan ignore patterns.
//!
//! The library honours the ignore patterns from the user settings
//! (`library.ignore_files`, e.g. `"*.tmp"`).  A dedicated glob crate is
//! not worth the dependency for this narrow job, so this module implements
//! the subset that the settings actually use:
//!
//!   * `*`  — any run of characters, but never a path separator
//!   * `**` — any run of characters, including path separators
//!   * `?`  — exactly one character, but never a path separator
//!
//! Every other character matches literally.

use std::path::Path;

/// Match a path against a single glob pattern.
///
/// The pattern is matched against the whole text.  `*` never crosses a
/// `/`, `**` does.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    match_chars(&pattern, &text)
}

/// Match a path against a list of glob patterns.
///
/// A pattern is tried against the file name *and* against the path relative
/// to the scan root, so both `"*.tmp"` and `"cache/**"` work as expected.
pub fn matches_any(patterns: &[String], relative_path: &Path, file_name: &str) -> bool {
    let relative = relative_path.to_string_lossy().replace('\\', "/");
    patterns.iter().any(|pattern| {
        let pattern = pattern.replace('\\', "/");
        glob_match(&pattern, file_name) || glob_match(&pattern, &relative)
    })
}

/// Recursive matcher for the character patterns.
fn match_chars(pattern: &[char], text: &[char]) -> bool {
    if pattern.is_empty() {
        return text.is_empty();
    }

    match pattern[0] {
        '*' => {
            let mut stars = 0;
            while stars < pattern.len() && pattern[stars] == '*' {
                stars += 1;
            }
            let rest = &pattern[stars..];
            if stars >= 2 {
                // "**" crosses directory separators.
                for skip in 0..=text.len() {
                    if match_chars(rest, &text[skip..]) {
                        return true;
                    }
                }
                false
            } else {
                // A single "*" stops at a path separator.
                let mut skip = 0;
                loop {
                    if match_chars(rest, &text[skip..]) {
                        return true;
                    }
                    if skip >= text.len() || text[skip] == '/' {
                        return false;
                    }
                    skip += 1;
                }
            }
        }
        '?' => {
            if text.is_empty() || text[0] == '/' {
                false
            } else {
                match_chars(&pattern[1..], &text[1..])
            }
        }
        literal => {
            if text.is_empty() || text[0] != literal {
                false
            } else {
                match_chars(&pattern[1..], &text[1..])
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_literal_pattern_matches_only_itself() {
        assert!(glob_match("readme.txt", "readme.txt"));
        assert!(!glob_match("readme.txt", "readme.md"));
    }

    #[test]
    fn a_star_matches_any_run_inside_one_segment() {
        assert!(glob_match("*.tmp", "song.tmp"));
        assert!(glob_match("*.tmp", ".tmp"));
        assert!(!glob_match("*.tmp", "cache/song.tmp"));
    }

    #[test]
    fn a_double_star_crosses_separators() {
        assert!(glob_match("cache/**", "cache/a/b/song.flac"));
        assert!(glob_match("**/tmp", "a/b/tmp"));
        assert!(!glob_match("cache/**", "other/song.flac"));
    }

    #[test]
    fn a_question_mark_matches_exactly_one_character() {
        assert!(glob_match("song?.flac", "song1.flac"));
        assert!(!glob_match("song?.flac", "song12.flac"));
    }

    #[test]
    fn a_question_mark_does_not_match_a_separator() {
        assert!(!glob_match("song?.flac", "song/.flac"));
    }

    #[test]
    fn patterns_are_matched_against_the_file_name_and_the_relative_path() {
        let patterns = vec!["*.part".to_string(), "cache/**".to_string()];
        assert!(matches_any(
            &patterns,
            &PathBuf::from("song.part"),
            "song.part"
        ));
        assert!(matches_any(
            &patterns,
            &PathBuf::from("cache/deep/song.flac"),
            "song.flac"
        ));
        assert!(!matches_any(
            &patterns,
            &PathBuf::from("music/song.flac"),
            "song.flac"
        ));
    }

    #[test]
    fn an_empty_pattern_list_matches_nothing() {
        assert!(!matches_any(&[], &PathBuf::from("song.flac"), "song.flac"));
    }

    #[test]
    fn a_directory_pattern_matches_a_directory_entry() {
        let patterns = vec![".*".to_string()];
        assert!(matches_any(&patterns, &PathBuf::from(".hidden"), ".hidden"));
        assert!(!matches_any(
            &patterns,
            &PathBuf::from("visible"),
            "visible"
        ));
    }
}
