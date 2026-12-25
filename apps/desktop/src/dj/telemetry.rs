// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/telemetry.rs — the live telemetry of the engine, in one block.
//!
//! A bug report that names only the state of the interface tells half of
//! the story: the interface shows what it believes the engine does, and
//! the engine is the one that decides.  The telemetry block puts the two
//! side by side:
//!
//!   * the status of the engine, its sample rate and the underruns it
//!     counted;
//!   * the peak of the master and the number of clips the meter latched;
//!   * the transport, the playhead, the loop and the slip mode of every
//!     deck, with the peaks and the clips of the deck;
//!   * the recorder of the master mix and the pads that sound.
//!
//! The rows come from two places, and the difference is deliberate: the
//! levels, the playheads, the loops and the slip mode are the truth the
//! engine reported in its last snapshot, while the clip counters are the
//! latches of the interface.  A bug report therefore shows the engine and
//! the studio next to each other, and a disagreement between them is
//! visible.
//!
//! The rows are plain data: the diagnostics panel shows them, and the
//! exported report writes them into the file.  Both read the same rows,
//! so the panel and the bug report never disagree.

use phairdj_core::config::MeterSettings;

use super::meters::linear_to_dbfs;
use super::readback::{DeckTelemetry, EngineSnapshot};
use super::{DjState, DECK_A, DECK_B};

/// One line of the telemetry: a label and its value.
pub type TelemetryRow = (String, String);

/// The name of a deck in the rows of the telemetry.
fn deck_name(deck: u32) -> &'static str {
    match deck {
        DECK_A => "Deck A",
        _ => "Deck B",
    }
}

impl DjState {
    /// The rows of the live audio telemetry.
    ///
    /// The rows are the truth of the last read of the engine plus the
    /// latches of the studio.  A studio that has not read the engine yet
    /// says so in the first row instead of showing a state that was never
    /// measured.
    pub fn engine_telemetry_rows(&self) -> Vec<TelemetryRow> {
        let snapshot = self.latest_snapshot();
        let mut rows = vec![
            ("Engine".to_string(), engine_status(snapshot)),
            ("Underruns".to_string(), snapshot.underruns.to_string()),
            (
                "Master peak L/R".to_string(),
                peak_pair(
                    snapshot.master_levels.left,
                    snapshot.master_levels.right,
                    &self.mixer.meter,
                ),
            ),
            (
                "Master clips L/R".to_string(),
                clip_pair(self.mixer.clip_events[0], self.mixer.clip_events[1]),
            ),
        ];

        for deck in [DECK_A, DECK_B] {
            let name = deck_name(deck);
            let telemetry = snapshot.decks[deck as usize];

            rows.push((format!("{name} transport"), transport_label(telemetry)));
            rows.push((
                format!("{name} playhead"),
                playhead_label(telemetry.position_frames, self.telemetry_sample_rate()),
            ));
            rows.push((format!("{name} loop"), loop_label(telemetry.loop_region)));
            rows.push((format!("{name} slip"), slip_label(telemetry)));
            rows.push((
                format!("{name} peak L/R"),
                peak_pair(
                    telemetry.levels.left,
                    telemetry.levels.right,
                    &self.mixer.meter,
                ),
            ));
            rows.push((
                format!("{name} clips L/R"),
                clip_pair(
                    self.mixer.channel_clip_events[deck as usize][0],
                    self.mixer.channel_clip_events[deck as usize][1],
                ),
            ));
        }

        rows.push((
            "Recorder".to_string(),
            recorder_label(self.recording.active, self.recording.elapsed_seconds),
        ));
        rows.push((
            "Sampler".to_string(),
            sampler_label(self.sampler.pads.iter().filter(|pad| pad.playing).count()),
        ));

        rows
    }

    /// The sample rate the telemetry counts with.
    ///
    /// The snapshot names the rate of the engine; the studio falls back
    /// to its own rate when the engine did not report one.
    fn telemetry_sample_rate(&self) -> u32 {
        if self.latest_snapshot.sample_rate > 0 {
            self.latest_snapshot.sample_rate
        } else {
            self.sample_rate
        }
    }
}

/// The status of the engine, as the last read of it says.
fn engine_status(snapshot: &EngineSnapshot) -> String {
    if !snapshot.engine_present {
        return "not present".to_string();
    }

    if !snapshot.engine_running {
        return "present, not running".to_string();
    }

    format!("running at {} Hz", snapshot.sample_rate)
}

/// The transport of a deck.
fn transport_label(telemetry: DeckTelemetry) -> String {
    if telemetry.playing {
        "playing".to_string()
    } else {
        "stopped".to_string()
    }
}

/// The playhead of a deck, in frames and in seconds.
fn playhead_label(frames: u64, sample_rate: u32) -> String {
    if sample_rate == 0 {
        return format!("{frames} frames");
    }

    let seconds = frames as f32 / sample_rate as f32;

    format!("{frames} frames ({seconds:.2} s)")
}

/// The loop that runs on a deck.
fn loop_label(region: Option<(u64, u64)>) -> String {
    match region {
        Some((start, end)) => format!("{start} – {end}"),
        None => "none".to_string(),
    }
}

/// The slip mode of a deck and its hidden playhead.
fn slip_label(telemetry: DeckTelemetry) -> String {
    if telemetry.slip_enabled {
        format!("on, hidden playhead {}", telemetry.slip_frame)
    } else {
        "off".to_string()
    }
}

/// The peak of a channel pair, in dBFS.
fn peak_pair(left: f32, right: f32, meter: &MeterSettings) -> String {
    format!(
        "{:.1} / {:.1} dBFS",
        linear_to_dbfs(left, meter),
        linear_to_dbfs(right, meter)
    )
}

/// The clips of a channel pair that the meter latched.
fn clip_pair(left: u32, right: u32) -> String {
    format!("{left} / {right}")
}

/// The recorder of the master mix.
fn recorder_label(active: bool, elapsed_seconds: u64) -> String {
    if active {
        format!(
            "recording, {}",
            super::recorder::format_duration(elapsed_seconds)
        )
    } else {
        "idle".to_string()
    }
}

/// The pads of the performance sampler that sound.
fn sampler_label(active: usize) -> String {
    if active == 0 {
        "silent".to_string()
    } else {
        format!("{active} pad(s) sounding")
    }
}
