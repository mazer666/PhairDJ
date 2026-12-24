// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/backend.rs — the backend of the agent bridge of the desktop shell.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), SEC-005
//! (agent access is explicit, bounded and audited).
//!
//! The backend is the window: it reads the published view of the studio,
//! it looks a track up in the library of the user and it puts the actions
//! of the studio into the queue the window empties with every tick.
//! The backend never opens a second audio device and never opens a second
//! database.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};

use phairdj_core::types::Deck;
use phairdj_macros::{MacroStore, MacroSummary};
use phairdj_plugins::mcp::arguments::{
    ApplyMacroArguments, CreateMacroArguments, CuePoint, GetDeckStateArguments,
    ListMacrosArguments, LoadTrackArguments, SearchLibraryArguments, SetCrossfaderCurveArguments,
    SetTempoRatioArguments, TriggerCueArguments,
};
use phairdj_plugins::mcp::backend::McpBackend;
use phairdj_plugins::mcp::macro_documents;
use phairdj_plugins::mcp::McpError;
use serde_json::{json, Value};

use crate::dj::{DeckState, DjMessage, LoadedTrack, LoudnessMeasurement};

use super::{lock, StudioAction, StudioView};

/// The time the bridge waits for the studio to answer a call.
///
/// The studio answers with its next tick, which is a few milliseconds
/// away.  The limit keeps a call from blocking an agent forever when
/// the window is gone.
const STUDIO_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The actions of the curated set, carried out by the studio.
pub(super) struct AgentBackend {
    /// The view of the studio.
    view: Arc<Mutex<StudioView>>,
    /// The actions the studio has to carry out.
    actions: Arc<Mutex<VecDeque<StudioAction>>>,
    /// The database of the library.
    library_path: PathBuf,
    /// The directory of the macro documents.
    macro_root: PathBuf,
}

impl AgentBackend {
    /// Build the backend around the view and the queue of the bridge.
    pub(super) fn new(
        view: Arc<Mutex<StudioView>>,
        actions: Arc<Mutex<VecDeque<StudioAction>>>,
        library_path: &Path,
        user_data_dir: &Path,
    ) -> Self {
        Self {
            view,
            actions,
            library_path: library_path.to_path_buf(),
            macro_root: crate::dj::macro_root_in(user_data_dir),
        }
    }
}

impl McpBackend for AgentBackend {
    fn search_library(&self, arguments: &SearchLibraryArguments) -> Result<Value, McpError> {
        let library = open_library(&self.library_path)?;
        let tracks = library
            .search(&phairdj_library::Query {
                text: Some(arguments.query.clone()),
                limit: Some(arguments.limit),
                ..Default::default()
            })
            .map_err(|error| backend_error("search_library", error.to_string()))?;

        let rows: Vec<Value> = tracks
            .iter()
            .map(|track| {
                json!({
                    "id": track.id.to_string(),
                    "title": track.title,
                    "artist": track.artist,
                    "album": track.album,
                    "bpm": track.bpm,
                    "key": track.key,
                    "duration_ms": track.duration_ms,
                })
            })
            .collect();

        Ok(json!({ "count": rows.len(), "tracks": rows }))
    }

    fn get_deck_state(&self, arguments: &GetDeckStateArguments) -> Result<Value, McpError> {
        let view = lock(&self.view);

        let decks: Vec<Value> = view
            .decks
            .iter()
            .enumerate()
            .filter(|(index, _)| match arguments.deck {
                Some(deck) => deck == deck_of_index(*index as u32),
                None => true,
            })
            .map(|(index, deck)| deck_json(index as u32, deck, view.sample_rate))
            .collect();

        Ok(json!({ "decks": decks }))
    }

    fn load_track(&self, arguments: &LoadTrackArguments) -> Result<Value, McpError> {
        let library = open_library(&self.library_path)?;
        let track = library
            .get_track(arguments.track_id)
            .map_err(|error| backend_error("load_track", error.to_string()))?;

        let loaded = LoadedTrack {
            path: PathBuf::from(&track.path),
            title: track.title.clone().unwrap_or_default(),
            artist: track.artist.clone().unwrap_or_default(),
            bpm: track.bpm,
            key: track.key.clone(),
            track_id: Some(track.id),
            content_hash: track.content_hash.clone(),
            loudness: LoudnessMeasurement::new(
                track.loudness_lufs,
                track.peak_dbfs,
                track.true_peak_dbfs,
            ),
        };

        let deck = index_of_deck(arguments.deck);
        self.request(
            "load_track",
            DjMessage::LoadTrack {
                deck,
                track: loaded,
            },
        )?;

        self.deck_state(deck)
    }

    fn set_tempo_ratio(&self, arguments: &SetTempoRatioArguments) -> Result<Value, McpError> {
        let deck = index_of_deck(arguments.deck);
        self.request(
            "set_tempo_ratio",
            DjMessage::SetTempo {
                deck,
                ratio: arguments.ratio,
            },
        )?;

        Ok(json!({ "deck": deck_name(deck), "tempo_ratio": arguments.ratio }))
    }

    fn trigger_cue(&self, arguments: &TriggerCueArguments) -> Result<Value, McpError> {
        let deck = index_of_deck(arguments.deck);
        let message = match arguments.cue {
            // The agent counts the pads from one, the studio counts its
            // slots from zero; the slot of the pad carries both numbers.
            CuePoint::HotCue { slot } => DjMessage::HotCuePad {
                deck,
                slot: slot.index(),
            },
            CuePoint::Play => DjMessage::TogglePlay { deck },
        };

        self.request("trigger_cue", message)?;

        Ok(json!({ "deck": deck_name(deck), "cue": arguments.cue.name() }))
    }

    fn list_macros(&self, arguments: &ListMacrosArguments) -> Result<Value, McpError> {
        let view = lock(&self.view);

        let limit = arguments.limit as usize;
        let macros: Vec<Value> = view
            .macros
            .iter()
            .take(limit)
            .map(|summary| {
                json!({
                    "id": summary.id,
                    "name": summary.name,
                    "duration_bars": summary.duration_bars,
                    "event_count": summary.event_count,
                })
            })
            .collect();

        Ok(json!({ "count": macros.len(), "macros": macros }))
    }

    fn create_macro(&self, arguments: &CreateMacroArguments) -> Result<Value, McpError> {
        let store = MacroStore::new(&self.macro_root)
            .map_err(|error| backend_error("create_macro", error.to_string()))?;
        let macro_ = macro_documents::save_agent_macro(&store, arguments)?;

        // The studio reads the list of the store again, so that the macro
        // appears in the macro strip of the user.
        self.request("create_macro", DjMessage::RefreshMacroList)?;

        Ok(json!({
            "id": macro_.id,
            "name": macro_.name,
            "duration_bars": macro_.duration_bars(),
            "event_count": macro_.event_count(),
        }))
    }

    fn apply_macro(&self, arguments: &ApplyMacroArguments) -> Result<Value, McpError> {
        let macro_ = self.find_macro(arguments)?;

        // The studio reports the outcome of the start: the agent must not
        // be told that a macro replays when it does not.
        let outcome = Arc::new(Mutex::new(None));
        self.request(
            "apply_macro",
            DjMessage::StartMacroReplayForAgent {
                id: macro_.id.clone(),
                deck: arguments.deck.map(index_of_deck),
                outcome: Arc::clone(&outcome),
            },
        )?;

        let reported = lock(&outcome)
            .clone()
            .unwrap_or_else(|| Err("the studio did not report the outcome of the replay".into()));
        reported.map_err(|message| backend_error("apply_macro", message))?;

        Ok(json!({
            "macro": macro_.id,
            "name": macro_.name,
            "status": "replaying",
        }))
    }

    fn set_crossfader_curve(
        &self,
        arguments: &SetCrossfaderCurveArguments,
    ) -> Result<Value, McpError> {
        self.request(
            "set_crossfader_curve",
            DjMessage::SetCrossfaderCurve(crate::dj::engine_curve(arguments.curve)),
        )?;

        Ok(json!({ "curve": arguments.curve.as_str() }))
    }
}

impl AgentBackend {
    /// Put an action into the queue and wait for the studio.
    fn request(&self, tool: &str, message: DjMessage) -> Result<(), McpError> {
        let (sender, receiver) = mpsc::channel();
        let action = StudioAction {
            message,
            reply: sender,
        };

        {
            let mut queue = lock(&self.actions);
            queue.push_back(action);
        }

        match receiver.recv_timeout(STUDIO_TIMEOUT) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(message)) => Err(backend_error(tool, message)),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(backend_error(
                tool,
                "the studio did not answer in time".to_string(),
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err(backend_error(tool, "the studio is gone".to_string()))
            }
        }
    }

    /// The macro the agent named, read from the store of the user.
    ///
    /// The identifier wins over the name; a name is matched without regard
    /// to its case, because the agent reads it from the list of the macros.
    fn find_macro(&self, arguments: &ApplyMacroArguments) -> Result<MacroSummary, McpError> {
        let store = MacroStore::new(&self.macro_root)
            .map_err(|error| backend_error("apply_macro", error.to_string()))?;
        let macros = store
            .list()
            .map_err(|error| backend_error("apply_macro", error.to_string()))?;

        let found = match (&arguments.macro_id, &arguments.name) {
            (Some(id), _) => macros.into_iter().find(|macro_| &macro_.id == id),
            (None, Some(name)) => macros
                .into_iter()
                .find(|macro_| macro_.name.eq_ignore_ascii_case(name)),
            (None, None) => None,
        };

        found.ok_or_else(|| {
            backend_error(
                "apply_macro",
                "the macro is not in the store of the user".to_string(),
            )
        })
    }

    /// The state of one deck, read from the published view.
    fn deck_state(&self, deck: u32) -> Result<Value, McpError> {
        let view = lock(&self.view);
        let state = view
            .decks
            .get(deck as usize)
            .map(|state| deck_json(deck, state, view.sample_rate))
            .unwrap_or_else(|| json!({ "deck": deck_name(deck), "loaded": false }));

        Ok(json!({ "decks": [state] }))
    }
}

/// Open the library of the user.
///
/// The bridge does not open a second database: it opens the database of
/// the application, the one the user imported the music into.
fn open_library(path: &Path) -> Result<phairdj_library::Library, McpError> {
    phairdj_library::Library::open(path)
        .map_err(|error| backend_error("search_library", error.to_string()))
}

/// The error of a tool whose action failed.
fn backend_error(tool: &str, message: String) -> McpError {
    McpError::Backend {
        tool: tool.to_string(),
        message,
    }
}

/// The place of a deck in the studio: 0 is deck A, 1 is deck B.
fn index_of_deck(deck: Deck) -> u32 {
    match deck {
        Deck::A => 0,
        Deck::B => 1,
    }
}

/// The deck of a place in the studio.
fn deck_of_index(index: u32) -> Deck {
    match index {
        0 => Deck::A,
        _ => Deck::B,
    }
}

/// The name of a deck.
fn deck_name(index: u32) -> &'static str {
    match index {
        0 => "A",
        1 => "B",
        _ => "?",
    }
}

/// The state of a deck as the agent reads it.
fn deck_json(index: u32, deck: &DeckState, sample_rate: u32) -> Value {
    json!({
        "deck": deck_name(index),
        "loaded": deck.is_loaded(),
        "title": deck.title,
        "artist": deck.artist,
        "bpm": deck.bpm,
        "key": deck.key,
        "tempo_ratio": deck.tempo_ratio,
        "playing": deck.playing,
        "position_seconds": deck.position_seconds(sample_rate),
        "duration_seconds": deck.total_seconds(sample_rate),
    })
}
