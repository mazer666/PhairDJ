// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/background_messages.rs — the answers of the work in the background.
//!
//! The studio starts work that does not finish at once: the waveform of
//! a track, the analysis of a track, the lyrics of a track, the
//! separation of its stems and the load of a sample into a pad.  The
//! answers of that work come back as messages of their own enum, so
//! that the file of the messages of the studio stays readable.
//!
//! Every answer names the deck or the pad it belongs to, so that a
//! late answer cannot change a deck that holds another track in the
//! meantime.

use std::path::PathBuf;

use phairdj_audio::WaveformPeaks;
use phairdj_core::TrackId;
use phairdj_stems::StemPaths;

use crate::analysis::TempoOutcome;

use super::lyrics::LyricsOutcome;
use super::sampler::SampleRequest;
use super::waveform::WaveformRequest;

/// The answer of the work that runs in the background.
///
/// The messages live in their own enum, so that the file of the
/// messages of the studio stays inside the limit of 600 lines
/// (`CODE-001`).
#[derive(Debug, Clone)]
pub enum BackgroundMessage {
    /// The waveform of a deck was measured in the background; the deck
    /// is only filled when it still holds that track.
    WaveformReady {
        /// The track the waveform was measured for.
        request: WaveformRequest,
        /// The peaks, when the file could be decoded.
        peaks: Option<WaveformPeaks>,
    },
    /// The offline analysis of a track finished; the deck is only filled
    /// when it still holds the analysed track.
    AnalysisReady {
        /// The deck the analysis was started for.
        deck: u32,
        /// The track that was analysed.
        track_id: TrackId,
        /// The file that was analysed.
        path: PathBuf,
        /// The tempo of the track, when the analysis succeeded.
        result: TempoOutcome,
        /// The musical key of the track, when the engine found one.
        ///
        /// The key is written onto the deck and into the library.
        key: Option<String>,
    },
    /// The lyrics of a track were resolved; the deck is only filled when
    /// it still holds that track (LYR-001).
    LyricsReady {
        /// The deck the resolution was started for.
        deck: u32,
        /// The track the lyrics belong to.
        ///
        /// The value is the identifier the lyrics are stored under.
        track_id: TrackId,
        /// The file the lyrics were resolved for.
        ///
        /// A track of the library is named by its identifier; a dropped
        /// track by the file it lies in.
        path: PathBuf,
        /// The result of the resolution.
        result: LyricsOutcome,
    },
    /// The separation of a track finished.
    ///
    /// The deck is only filled when it still holds that track: a late
    /// separation changes nothing.
    StemsReady {
        /// The deck the separation was started for.
        deck: u32,
        /// The track the stems belong to.
        track_id: TrackId,
        /// The file the stems were separated from.
        path: PathBuf,
        /// The stems, when the separation succeeded.
        ///
        /// The reason is in the error branch when it failed: the studio
        /// shows it on the deck instead of pretending the stems exist.
        result: Result<StemPaths, String>,
    },
    /// The worker thread finished loading a sample into a pad.
    ///
    /// The pad is only filled when it still holds the file of the request.
    SampleLoaded {
        /// The load the result belongs to.
        request: SampleRequest,
        /// The outcome of the load.
        result: Result<(), String>,
    },
}
