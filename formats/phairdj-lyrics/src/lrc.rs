// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! LRC parsing and formatting (LYR-001).
//!
//! The parser understands the common LRC dialect:
//!
//! * time tags `[mm:ss.xx]` and `[mm:ss.xxx]`,
//! * several time tags in front of one line of text,
//! * metadata tags such as `[ti:…]`, `[ar:…]` and `[al:…]`, which are
//!   recognised and skipped — the timed lines are what the player needs.
//!
//! The lines of a parsed document are sorted by their start time, and every
//! line gets its end time from the following line.  The last line gets a
//! span of [`DEFAULT_LAST_LINE_DURATION_MS`].

use crate::{LyricLine, Result};

/// The span given to the last line of a document when no following line
/// exists.
pub const DEFAULT_LAST_LINE_DURATION_MS: u64 = 5_000;

/// Parse an LRC document into timed lyric lines.
///
/// The document is parsed line by line.  A line without a time tag carries
/// no time information and is skipped; this is how metadata lines and stray
/// text are treated.
pub fn parse(text: &str) -> Result<Vec<LyricLine>> {
    let mut entries: Vec<(u64, String)> = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        let (timestamps, content) = split_tags(line);
        if timestamps.is_empty() {
            // A metadata line such as `[ti:Title]` or a line without any
            // time information: it carries no timed text.
            continue;
        }

        let content = content.trim().to_string();
        for start_ms in timestamps {
            entries.push((start_ms, content.clone()));
        }
    }

    // A stable sort keeps the document order of lines that share a start
    // time — an LRC file may repeat the same timestamp for a line break.
    entries.sort_by_key(|(start_ms, _)| *start_ms);

    let mut lines: Vec<LyricLine> = entries
        .into_iter()
        .map(|(start_ms, text)| LyricLine {
            start_ms,
            end_ms: 0,
            text,
        })
        .collect();

    compute_spans(&mut lines);
    Ok(lines)
}

/// Split a line into its time tags and the text that follows them.
///
/// Every leading `[…]` group is examined.  A group that holds a valid time
/// tag contributes a timestamp; every other group — a metadata tag such as
/// `[ar:Artist]` — is skipped.  The text behind the tags is returned
/// unchanged apart from the surrounding whitespace.
fn split_tags(line: &str) -> (Vec<u64>, &str) {
    let mut timestamps = Vec::new();
    let mut rest = line;

    while let Some(stripped) = rest.strip_prefix('[') {
        let Some(end) = stripped.find(']') else {
            // An unterminated tag is not a tag: the rest of the line is text.
            break;
        };
        if let Some(start_ms) = parse_timestamp(&stripped[..end]) {
            timestamps.push(start_ms);
        }
        rest = &stripped[end + 1..];
    }

    (timestamps, rest)
}

/// Parse a time tag into milliseconds since the start of the track.
///
/// The tag is the text between the brackets, for example `01:02.50`.  Both
/// the centisecond form `mm:ss.xx` and the millisecond form `mm:ss.xxx` are
/// understood, as is the plain `mm:ss` form.  A tag that is not a time is
/// not a time tag, and the function returns `None` for it.
pub fn parse_timestamp(tag: &str) -> Option<u64> {
    let tag = tag.trim();
    let (minutes, rest) = tag.split_once(':')?;
    let minutes: u64 = minutes.trim().parse().ok()?;

    let (seconds, fraction) = match rest.split_once('.') {
        Some((seconds, fraction)) => (seconds, Some(fraction)),
        None => (rest, None),
    };
    let seconds: u64 = seconds.trim().parse().ok()?;

    let milliseconds = match fraction {
        None => 0,
        Some(fraction) => {
            let digits = fraction.trim();
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            match digits.len() {
                1 => digits.parse::<u64>().ok()? * 100,
                2 => digits.parse::<u64>().ok()? * 10,
                3 => digits.parse::<u64>().ok()?,
                _ => return None,
            }
        }
    };

    Some(minutes * 60_000 + seconds * 1_000 + milliseconds)
}

/// Format milliseconds as a time tag, for example `[01:02.50]`.
///
/// The centisecond form is used because it is the form the LRC format
/// defines; a millisecond value is rounded to the nearest centisecond.
pub fn format_timestamp(milliseconds: u64) -> String {
    let total_seconds = milliseconds / 1_000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    let centiseconds = ((milliseconds % 1_000) + 5) / 10;
    format!("[{minutes:02}:{seconds:02}.{centiseconds:02}]")
}

/// Format timed lines as an LRC document.
///
/// The lines are sorted by their start time, so the result is a clean
/// document whatever order the lines were in.  Every line is written as
/// `[mm:ss.xx]text`.
pub fn format(lines: &[LyricLine]) -> String {
    let mut sorted: Vec<&LyricLine> = lines.iter().collect();
    sorted.sort_by_key(|line| line.start_ms);

    let mut document = String::new();
    for line in sorted {
        document.push_str(&format_timestamp(line.start_ms));
        document.push_str(line.text.trim_end());
        document.push('\n');
    }
    document
}

/// Give every line the span that reaches to the beginning of the next one.
///
/// The last line reaches [`DEFAULT_LAST_LINE_DURATION_MS`] past its start.
/// The function assumes that the lines are sorted by their start time.
pub fn compute_spans(lines: &mut [LyricLine]) {
    for index in 0..lines.len() {
        let end_ms = match lines.get(index + 1) {
            Some(next) => next.start_ms,
            None => lines[index].start_ms + DEFAULT_LAST_LINE_DURATION_MS,
        };
        lines[index].end_ms = end_ms;
    }
}

/// Parse a plain-text document into lines that carry no time information.
///
/// A plain text sidecar has no timestamps.  Its lines get the start time
/// zero and the end time zero, which marks them as not time-aligned.
pub fn parse_plain_text(text: &str) -> Vec<LyricLine> {
    text.lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .map(|line| LyricLine {
            start_ms: 0,
            end_ms: 0,
            text: line.to_string(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_timestamped_line_is_parsed() {
        let lines = parse("[00:12.00]Hello world").expect("parse");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].start_ms, 12_000);
        assert_eq!(lines[0].text, "Hello world");
    }

    #[test]
    fn the_centisecond_and_the_millisecond_form_are_both_read() {
        let lines = parse("[00:12.50]A\n[01:02.500]B").expect("parse");
        assert_eq!(lines[0].start_ms, 12_500);
        assert_eq!(lines[1].start_ms, 62_500);
    }

    #[test]
    fn a_line_without_a_fraction_is_read_as_a_whole_second() {
        let lines = parse("[01:05]Plain").expect("parse");
        assert_eq!(lines[0].start_ms, 65_000);
    }

    #[test]
    fn several_timestamps_in_front_of_one_line_produce_several_lines() {
        let lines = parse("[00:12.00][01:02.50]Chorus").expect("parse");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].start_ms, 12_000);
        assert_eq!(lines[1].start_ms, 62_500);
        assert_eq!(lines[0].text, "Chorus");
        assert_eq!(lines[1].text, "Chorus");
    }

    #[test]
    fn metadata_tags_are_skipped() {
        let document = "[ti:Song Title]\n[ar:Artist]\n[al:Album]\n[by:Someone]\n[00:10.00]Text";
        let lines = parse(document).expect("parse");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Text");
    }

    #[test]
    fn a_metadata_tag_before_a_timestamp_is_skipped_but_the_timestamp_is_kept() {
        let lines = parse("[ti:Song][00:10.00]Text").expect("parse");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].start_ms, 10_000);
    }

    #[test]
    fn lines_are_sorted_by_their_start_time() {
        let document = "[00:30.00]Third\n[00:10.00]First\n[00:20.00]Second";
        let lines = parse(document).expect("parse");
        let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, ["First", "Second", "Third"]);
    }

    #[test]
    fn the_end_of_a_line_is_the_start_of_the_next_one() {
        let lines = parse("[00:10.00]A\n[00:20.00]B").expect("parse");
        assert_eq!(lines[0].end_ms, 20_000);
    }

    #[test]
    fn the_last_line_reaches_five_seconds_past_its_start() {
        let lines = parse("[00:10.00]A").expect("parse");
        assert_eq!(lines[0].end_ms, 15_000);
    }

    #[test]
    fn a_line_without_text_is_kept_as_a_marker() {
        let lines = parse("[00:10.00]\n[00:20.00]Text").expect("parse");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "");
        assert_eq!(lines[1].text, "Text");
    }

    #[test]
    fn a_document_without_timestamps_yields_no_lines() {
        assert!(parse("just a text file\nwith two lines")
            .expect("parse")
            .is_empty());
        assert!(parse("").expect("parse").is_empty());
    }

    #[test]
    fn a_time_tag_is_rejected_when_it_is_not_a_time() {
        assert_eq!(parse_timestamp("ti:Song"), None);
        assert_eq!(parse_timestamp("mm:ss.xx"), None);
        assert_eq!(parse_timestamp("00:12.abc"), None);
        assert_eq!(parse_timestamp("00:12.1234"), None);
        assert_eq!(parse_timestamp("00:ab"), None);
        assert_eq!(parse_timestamp(""), None);
    }

    #[test]
    fn a_minute_and_a_second_value_are_read() {
        assert_eq!(parse_timestamp("00:00.00"), Some(0));
        assert_eq!(parse_timestamp("03:07.09"), Some(187_090));
        assert_eq!(parse_timestamp("10:00"), Some(600_000));
    }

    #[test]
    fn a_time_tag_is_formatted_in_the_centisecond_form() {
        assert_eq!(format_timestamp(0), "[00:00.00]");
        assert_eq!(format_timestamp(12_500), "[00:12.50]");
        assert_eq!(format_timestamp(62_500), "[01:02.50]");
        assert_eq!(format_timestamp(600_000), "[10:00.00]");
    }

    #[test]
    fn a_formatted_document_is_read_back_unchanged() {
        let document = "[00:10.00]First\n[01:20.50]Second\n[02:00.25]Third";
        let lines = parse(document).expect("parse");
        let formatted = format(&lines);
        let reread = parse(&formatted).expect("parse");
        assert_eq!(reread, lines);
    }

    #[test]
    fn the_formatter_sorts_the_lines_it_writes() {
        let lines = vec![
            LyricLine {
                start_ms: 30_000,
                end_ms: 40_000,
                text: "Second".into(),
            },
            LyricLine {
                start_ms: 10_000,
                end_ms: 20_000,
                text: "First".into(),
            },
        ];
        assert_eq!(format(&lines), "[00:10.00]First\n[00:30.00]Second\n");
    }

    #[test]
    fn a_plain_text_document_has_lines_without_a_time() {
        let lines = parse_plain_text("First line\n\nSecond line\n");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].start_ms, 0);
        assert_eq!(lines[0].end_ms, 0);
        assert_eq!(lines[1].text, "Second line");
    }
}
