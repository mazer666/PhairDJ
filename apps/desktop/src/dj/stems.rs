// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/stems.rs — the separated stems of a deck (M5).
//!
//! A deck can show the four separated stems instead of the equaliser:
//! the vocals, the drums, the bass and the rest of the track.  Every
//! stem has its own fader and its own mute.
//!
//! The separation is real work: it runs in the background, so the deck
//! stays playable while the model works.  The stems are cached on disk,
//! so a track is never separated twice.
//!
//! The engine knows one gain per stem, so a muted stem is played with
//! the gain zero.  The gain the interface shows is the gain of the
//! fader; the gain the engine gets is the gain of the fader, unless
//! the stem is muted.
//!
//! # The key of the cache
//!
//! The stems of a track are cached under an identifier.  A track of the
//! library keeps the identifier of the database.  A track that was
//! dropped onto a deck has none: it is named by the content of its
//! file, so a file that was moved or renamed finds its stems again.

use std::path::{Path, PathBuf};

use iced::Task;
use phairdj_core::{StemsSettings, TrackId};
use phairdj_stems::{StemPaths, StemService, StemStatus};

use super::background_messages::BackgroundMessage;
use super::content_id;
use super::*;

// ---------------------------------------------------------------------------
// The state of the studio
// ---------------------------------------------------------------------------

impl DjState {
    /// The folder the separated stems of the studio live in.
    ///
    /// The folder holds the stems that were separated on this machine.
    /// It belongs to the user and nothing in it is sent anywhere.
    pub fn stems_cache_dir(&self) -> &Path {
        self.stems_cache_dir.as_path()
    }

    /// Set the folder the separated stems of the studio live in.
    pub fn set_stems_cache_dir(&mut self, path: PathBuf) {
        self.stems_cache_dir = path;
    }

    /// The settings of the stem separation.
    ///
    /// They come from the settings of the user: the number of parallel
    /// jobs decides how much CPU the separation may take.
    pub fn stems_settings(&self) -> &StemsSettings {
        &self.stems_settings
    }

    /// Set the settings of the stem separation.
    pub fn set_stems_settings(&mut self, settings: StemsSettings) {
        self.stems_settings = settings;
    }
}

// ---------------------------------------------------------------------------
// The cache
// ---------------------------------------------------------------------------

/// The paths of the cached stems of a track, when all four are there.
///
/// The cache is named by the key of the track: one folder per track
/// with the four stem files in it.  A track that was never separated
/// has no folder, and a folder with a missing file is no cache either.
pub(super) fn cached_stems(cache_dir: &Path, key: TrackId) -> Option<StemPaths> {
    if cache_dir.as_os_str().is_empty() {
        return None;
    }

    let paths = phairdj_stems::paths::stem_paths_for(cache_dir, key);

    if paths.all_exist() {
        Some(paths)
    } else {
        None
    }
}

/// The key the stems of a track are cached under.
///
/// A track of the library keeps the identifier of the database.  A track
/// that was dropped onto a deck is named by the content of its file: the
/// hash of the file is known, so the identifier is derived from it
/// without reading the file again.
fn stems_key(track: &LoadedTrack) -> Option<TrackId> {
    if let Some(track_id) = track.track_id {
        return Some(track_id);
    }

    track
        .content_hash
        .as_deref()
        .and_then(content_id::track_id_from_digest)
}

/// The key the stems of a track on a deck are cached under.
///
/// The key of a track of the library is the identifier of the database.
/// A track that was dropped onto a deck has none: the worker derives it
/// from the content of the file, because reading the file must not
/// happen on the thread of the window.
fn stems_key_of_deck(deck: &DeckState) -> Option<TrackId> {
    deck.track_id
}

// ---------------------------------------------------------------------------
// Loading the stems
// ---------------------------------------------------------------------------

/// Load the cached stems of a track onto a deck.
///
/// The function is called after a track was loaded: when the stems of
/// that track are already in the cache, the deck plays them right away
/// and the stem faders are live from the first frame.
pub(super) fn apply_cached_stems(state: &mut DjState, deck: u32, track: &LoadedTrack) {
    let Some(key) = stems_key(track) else {
        // A track without an identifier and without a known hash
        // cannot be looked up in the cache without reading the file.
        // The separation finds the cached stems later.
        return;
    };

    let Some(paths) = cached_stems(state.stems_cache_dir(), key) else {
        return;
    };

    state.load_stems_into_deck(deck, &track.path, paths);
}

impl DjState {
    /// Load separated stems onto a deck and switch the mixer strip.
    ///
    /// The place in the track and the playback state are kept: the deck
    /// does not jump back to the beginning when the stems arrive.
    fn load_stems_into_deck(&mut self, deck: u32, main: &Path, paths: StemPaths) {
        let position = self.engine.as_ref().map(|engine| engine.position(deck));
        let playing = self.deck(deck).playing;

        if let Some(engine) = self.engine.clone() {
            let stems = [
                paths.vocals.as_path(),
                paths.drums.as_path(),
                paths.bass.as_path(),
                paths.other.as_path(),
            ];

            if let Err(error) = engine.load_stems(deck, main, &stems) {
                self.errors
                    .push(format!("Deck {}: {error}", deck_label(deck)));
                self.set_stems_notice(
                    deck,
                    format!("The separated stems could not be loaded ({error})."),
                );
                return;
            }

            self.dispatched.push(EngineCommand::LoadStems {
                deck,
                path: main.to_path_buf(),
            });

            // The stems arrive in the middle of the track: the deck goes
            // back to the place it was at and keeps playing.
            if let Some(position) = position {
                if position > 0 {
                    let _ = engine.seek(deck, position);
                }
            }
            if playing {
                let _ = engine.play(deck);
            }
        }

        // The studio can run without an engine: a machine without an
        // audio device gets a window and the reason is shown.  The deck
        // holds the stems anyway, so the strip shows them; the missing
        // engine is reported on its own.
        if let Some(slot) = self.deck_mut(deck) {
            slot.has_stems = true;
            slot.mixer_mode = MixerMode::Stems;
            slot.stems_separating = false;
            slot.stems_notice = None;
        }
    }

    /// Put a notice about the stems onto a deck.
    fn set_stems_notice(&mut self, deck: u32, notice: String) {
        if let Some(slot) = self.deck_mut(deck) {
            slot.stems_separating = false;
            slot.stems_notice = Some(notice);
        }
    }
}

// ---------------------------------------------------------------------------
// Separating
// ---------------------------------------------------------------------------

/// The work a separation needs.
pub(super) struct SeparationJob {
    /// The deck the separation runs for.
    pub(super) deck: u32,
    /// The identifier of the track, when it has one.
    pub(super) track_id: Option<TrackId>,
    /// The file the stems are separated from.
    pub(super) path: PathBuf,
    /// The folder the stems are cached in.
    pub(super) cache_dir: PathBuf,
    /// The settings of the separation.
    pub(super) settings: StemsSettings,
}

impl DjState {
    /// Start the separation of the track on a deck.
    ///
    /// The separation runs in the background: the deck stays playable
    /// while the model works.  The result arrives later as
    /// `DjMessage::StemsReady`.
    pub(super) fn separate_stems(&mut self, index: usize) -> Task<DjMessage> {
        let Some(deck) = self.deck_at(index).map(|deck| deck.index) else {
            return Task::none();
        };

        let Some(job) = self.prepare_separation(deck) else {
            return Task::none();
        };

        let deck_number = job.deck;
        let message_path = job.path.clone();

        Task::perform(
            async move {
                let (sender, receiver) = iced::futures::channel::oneshot::channel();

                std::thread::spawn(move || {
                    let outcome = run_separation(&job);
                    let _ = sender.send(outcome);
                });

                receiver.await.unwrap_or_else(|_| {
                    (
                        TrackId::new(),
                        Err("The separation worker stopped.".to_string()),
                    )
                })
            },
            move |(track_id, result)| {
                DjMessage::Background(BackgroundMessage::StemsReady {
                    deck: deck_number,
                    track_id,
                    path: message_path.clone(),
                    result,
                })
            },
        )
    }

    /// Prepare the separation of the track on a deck.
    ///
    /// The function marks the deck as separating and returns the work
    /// that has to be done in the background.  It is separate from
    /// [`Self::separate_stems`] so that the state of the deck can be
    /// checked without starting a separation.
    pub(super) fn prepare_separation(&mut self, deck: u32) -> Option<SeparationJob> {
        let path = self.deck(deck).path.clone()?;
        let track_id = stems_key_of_deck(self.deck(deck));
        let cache_dir = self.stems_cache_dir().to_path_buf();
        let settings = self.stems_settings().clone();

        if let Some(slot) = self.deck_mut(deck) {
            slot.stems_separating = true;
            slot.stems_notice = None;
        }

        Some(SeparationJob {
            deck,
            track_id,
            path,
            cache_dir,
            settings,
        })
    }
}

/// Run the separation of a track in the background.
///
/// The function owns a runtime of its own: the separation is a long
/// job and it must not run on the thread of the window.  The result is
/// the key the stems are cached under and the stems themselves.
fn run_separation(job: &SeparationJob) -> (TrackId, Result<StemPaths, String>) {
    // The key of a track of the library is the identifier of the
    // database.  A track that was dropped onto a deck is named by the
    // content of its file: the file is read here, on the worker
    // thread, never on the thread of the window.  A file that cannot be
    // read gets a fresh identifier; the separation of it fails anyway.
    let key = job
        .track_id
        .unwrap_or_else(|| content_id::content_track_id(&job.path).unwrap_or_default());

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build();

    let outcome = match runtime {
        Ok(runtime) => runtime.block_on(async {
            let service = StemService::start(job.settings.clone(), job.cache_dir.clone());

            // The subscription comes before the job: a separation that
            // finishes very fast must not be missed.
            let mut statuses = service.subscribe();

            if let Err(error) = service.enqueue(key, job.path.clone()).await {
                return Err(error.to_string());
            }

            // The queue publishes every change of a job; the studio
            // waits for the one that ends it.  When the channel breaks,
            // the cache on disk is the truth: the stems are there or
            // they are not.
            let paths = phairdj_stems::paths::stem_paths_for(&job.cache_dir, key);

            loop {
                match statuses.recv().await {
                    Ok((track, StemStatus::Cached { paths })) if track == key => {
                        return Ok(paths);
                    }
                    Ok((track, StemStatus::Failed { reason })) if track == key => {
                        return Err(reason);
                    }
                    Ok(_) => {
                        // Another track, or a status that is not the end
                        // of the job: keep waiting.
                    }
                    Err(error) => {
                        return if paths.all_exist() {
                            Ok(paths)
                        } else {
                            Err(error.to_string())
                        };
                    }
                }
            }
        }),
        Err(error) => Err(format!(
            "The background runtime could not be started ({error})."
        )),
    };

    (key, outcome)
}

// ---------------------------------------------------------------------------
// The result
// ---------------------------------------------------------------------------

/// Put the result of a separation onto a deck.
///
/// The deck is only changed when it still holds the track the stems
/// belong to: a separation that finishes after another track was loaded
/// changes nothing.
pub(super) fn apply_stems_ready(
    state: &mut DjState,
    deck: u32,
    track_id: TrackId,
    path: PathBuf,
    result: Result<StemPaths, String>,
) {
    {
        let Some(slot) = state.deck_mut(deck) else {
            return;
        };

        if !holds_stem_track(slot, track_id, &path) {
            return;
        }
    }

    match result {
        Ok(paths) => state.load_stems_into_deck(deck, &path, paths),
        Err(reason) => state.set_stems_notice(
            deck,
            format!("The stems could not be separated ({reason})."),
        ),
    }
}

/// True when the deck still holds the track the stems belong to.
///
/// A track of the library has an identifier of its own.  A track that
/// was dropped onto a deck has none: the deck holds it when it still
/// holds the file the stems were separated from.
fn holds_stem_track(deck: &DeckState, track_id: TrackId, path: &Path) -> bool {
    match deck.track_id {
        Some(identifier) => identifier == track_id,
        None => deck.path.as_deref() == Some(path),
    }
}

// ---------------------------------------------------------------------------
// The gain of a stem
// ---------------------------------------------------------------------------

impl DjState {
    /// Set the gain of a separated stem of a deck.
    ///
    /// The gain is the gain of the fader; a muted stem keeps its mute
    /// and is still played with the gain zero.
    pub(super) fn set_stem_gain(&mut self, deck: u32, stem: u32, gain: f32) {
        let Some(stem) = stem_index(stem) else {
            return;
        };

        let gain = gain.clamp(0.0, 1.5);

        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.stem_gains[stem] = gain;
        }

        let effective = self.deck(deck).effective_stem_gain(stem);
        self.dispatch_stem_gain(deck, stem, effective);
    }

    /// Mute a separated stem of a deck or release the mute.
    pub(super) fn toggle_stem_mute(&mut self, deck: u32, stem: u32) {
        let Some(stem) = stem_index(stem) else {
            return;
        };

        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.stem_mutes[stem] = !deck_state.stem_mutes[stem];
        }

        let effective = self.deck(deck).effective_stem_gain(stem);
        self.dispatch_stem_gain(deck, stem, effective);
    }

    /// Switch the mixer strip of a deck.
    ///
    /// The strip either shows the equaliser or the separated stems; the
    /// engine is not told about it, because the strip is a part of the
    /// interface and not of the sound.
    pub(super) fn set_mixer_mode(&mut self, deck: u32, mode: MixerMode) {
        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.mixer_mode = mode;
        }
    }

    /// Send the gain of a separated stem to the engine.
    fn dispatch_stem_gain(&mut self, deck: u32, stem: usize, gain: f32) {
        if let Some(engine) = self.engine.clone() {
            engine.set_stem_gain(deck, stem as u32, gain);
        }

        self.dispatched.push(EngineCommand::SetStemGain {
            deck,
            stem: stem as u32,
            gain,
        });
    }
}

/// The stem of a deck, when the stem exists.
///
/// A stem outside of the four stems of a deck is not a stem; such a
/// message is ignored instead of changing another stem.
fn stem_index(stem: u32) -> Option<usize> {
    if (stem as usize) < STEM_COUNT {
        Some(stem as usize)
    } else {
        None
    }
}
