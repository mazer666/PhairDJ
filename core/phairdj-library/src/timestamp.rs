// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! timestamp.rs — the time of the last write, as a text of the ISO 8601 form.
//!
//! Several tables of the library carry the moment of their last write:
//! the cached waveform, the phrases and the hot cue points.  The stamp
//! is written in UTC, so that a row can be read without knowing the time
//! zone of the machine it was written on.
//!
//! The stamp is a text and not a number of milliseconds: a row of the
//! library is meant to be readable, and a date reads better than a
//! counter.

use crate::schema::now_unix_ms;

/// The time of the last write, as a text of the ISO 8601 form.
///
/// The stamp is written in UTC and carries the second, so two writes in
/// the same second carry the same stamp.
pub(crate) fn now_timestamp() -> String {
    let seconds = now_unix_ms() / 1_000;
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        (rest % 3_600) / 60,
        rest % 60
    )
}

/// The calendar day of a number of days since the Unix epoch.
///
/// The conversion follows the well known algorithm of Howard Hinnant:
/// the days are counted in 400 year eras, so the leap years fall where
/// they belong.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        (month_index + 3) as u32
    } else {
        (month_index - 9) as u32
    };
    let year = if month <= 2 { year + 1 } else { year };

    (year, month, day)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_epoch_is_the_first_of_january_1970() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    }

    #[test]
    fn the_stamp_has_the_form_of_a_date_in_utc() {
        let stamp = now_timestamp();
        assert_eq!(stamp.len(), 20, "the stamp is {stamp}");
        assert!(stamp.ends_with('Z'), "the stamp is {stamp}");
        assert_eq!(&stamp[4..5], "-");
        assert_eq!(&stamp[10..11], "T");
    }
}
