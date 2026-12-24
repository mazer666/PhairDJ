// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/tests.rs — the tests of the agent bridge.
//!
//! The tests drive the bridge over a real library and a real studio:
//! no mock stands in for the database or for the decks.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use phairdj_audio::CrossfaderCurve;
use phairdj_library::Library;
use serde_json::json;

use crate::dj::LoadedTrack;
use crate::dj::LoudnessMeasurement;

use super::*;

/// A library with one track and a bridge that points at it.
fn bridge_with_track() -> (McpBridge, tempfile::TempDir) {
    let temp = tempfile::tempdir().expect("a temporary directory");
    let library_path = temp.path().join("library.db");
    let library = Library::open(&library_path).expect("the library opens");

    let mut track = phairdj_library::Track::new_from_path(
        temp.path()
            .join("Artist/Title.mp3")
            .to_string_lossy()
            .to_string(),
    );
    track.title = Some("Title".to_string());
    track.artist = Some("Artist".to_string());
    library.insert_track(&track).expect("the track is imported");

    let bridge = McpBridge::new(temp.path(), &library_path).expect("the bridge opens");
    (bridge, temp)
}

/// The studio that answers the actions of the agent.
///
/// The thread plays the part of the window: it empties the queue of
/// the bridge, carries the actions out on a real studio and publishes
/// the view of the studio afterwards.  The flag stops the thread, so the
/// test does not leave a worker behind.
fn studio(
    bridge: &McpBridge,
    user_data_dir: &Path,
) -> (Arc<Mutex<DjState>>, Arc<AtomicBool>, JoinHandle<()>) {
    let mut state = DjState::new();
    // The macros of the studio live in the same directory as the ones of
    // the bridge: the studio and the agent write into one store.
    state.set_macro_root(crate::dj::macro_root_in(user_data_dir));
    let studio = Arc::new(Mutex::new(state));
    let worker_studio = Arc::clone(&studio);
    let actions = Arc::clone(bridge.actions());
    let view = Arc::clone(bridge.view());
    let stop = Arc::new(AtomicBool::new(false));
    let worker_stop = Arc::clone(&stop);

    let worker = std::thread::spawn(move || {
        while !worker_stop.load(Ordering::Relaxed) {
            let action = { actions.lock().unwrap().pop_front() };
            let Some(action) = action else {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            };

            let StudioAction { message, reply } = action;
            let mut studio = worker_studio.lock().unwrap();
            let task = crate::dj::update(&mut studio, message);
            drop(task);

            {
                let mut view = view.lock().unwrap();
                view.decks = vec![studio.deck(0).clone(), studio.deck(1).clone()];
                view.macros = studio.macros().saved_macros().to_vec();
                view.sample_rate = studio.sample_rate();
            }

            let _ = reply.send(Ok(()));
        }
    });

    (studio, stop, worker)
}

/// The bridge refuses every tool while no access is granted.
#[test]
fn the_bridge_refuses_every_call_until_the_user_grants_an_access() {
    let (mut bridge, _temp) = bridge_with_track();

    let outcome = bridge.invoke("list_macros", "{}");

    assert!(outcome.is_err(), "the default-deny mode refuses the call");
    assert!(
        bridge.audit_entry_count() > 0,
        "the refusal is written into the audit log"
    );
}

/// The safe mode keeps the tools that move the decks out of reach.
#[test]
fn the_safe_mode_refuses_the_transport_tools() {
    let (mut bridge, _temp) = bridge_with_track();
    bridge.set_access(McpAccess::ReadOnly);

    let outcome = bridge.invoke(
        "set_tempo_ratio",
        &json!({ "deck": "A", "ratio": 1.05 }).to_string(),
    );

    assert!(outcome.is_err(), "the safe mode refuses the tool");
    assert!(bridge.safe_mode(), "the safe mode is on");
    assert_eq!(
        bridge.active_tool_count(),
        3,
        "only the read tools are reachable"
    );
}

/// The read tools work once the user grants the read-only access.
#[test]
fn the_search_finds_the_track_of_the_library() {
    let (mut bridge, _temp) = bridge_with_track();
    bridge.set_access(McpAccess::ReadOnly);

    let outcome = bridge.invoke("search_library", &json!({ "query": "Title" }).to_string());

    let value = outcome.expect("the search succeeds");
    let tracks = value["tracks"].as_array().expect("a list of tracks");
    assert_eq!(tracks.len(), 1, "the track of the library is found");
    assert_eq!(tracks[0]["title"], "Title");
}

/// The transport tools work once the user unlocks them.
#[test]
fn the_transport_tools_reach_the_studio() {
    let (mut bridge, _temp) = bridge_with_track();
    bridge.set_access(McpAccess::TransportControl);
    let (studio, stop, worker) = studio(&bridge, _temp.path());

    let outcome = bridge.invoke(
        "set_tempo_ratio",
        &json!({ "deck": "A", "ratio": 1.05 }).to_string(),
    );

    outcome.expect("the tool succeeds");
    let studio = studio.lock().unwrap();
    assert!(
        (studio.deck(0).tempo_ratio - 1.05).abs() < 0.001,
        "the deck of the studio carries the new tempo"
    );
    drop(studio);

    // The worker stops, so the test leaves no thread behind.
    stop.store(true, Ordering::Relaxed);
    worker.join().expect("the worker stops");
}

/// The audit log is exported as a plain text file the user alone owns.
#[test]
fn the_audit_log_is_exported_as_a_private_text_file() {
    let (mut bridge, _temp) = bridge_with_track();
    bridge.set_access(McpAccess::ReadOnly);
    let _ = bridge.invoke("search_library", &json!({ "query": "Title" }).to_string());

    let path = bridge.export_audit_log().expect("the export succeeds");

    let text = std::fs::read_to_string(&path).expect("the export is readable");
    assert!(text.contains("search_library"), "the call is in the export");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path)
            .expect("the file exists")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "the export belongs to the user alone");
    }
}

/// The arguments of a macro with one step.
fn macro_arguments(name: &str) -> String {
    json!({
        "name": name,
        "duration_beats": 16,
        "steps": [
            { "beat_offset": 0, "channel": "crossfader", "value": 0.5 },
        ],
    })
    .to_string()
}

/// The agent writes a macro into the store of the user.
#[test]
fn the_agent_writes_a_macro_and_the_studio_lists_it() {
    let (mut bridge, temp) = bridge_with_track();
    bridge.set_access(McpAccess::TransportControl);
    let (_studio, stop, worker) = studio(&bridge, temp.path());

    let outcome = bridge.invoke("create_macro", &macro_arguments("Filter sweep"));
    let value = outcome.expect("the macro is written");
    assert_eq!(value["name"], "Filter sweep");

    let id = value["id"].as_str().expect("the macro has an identifier");
    let document = temp.path().join("macros").join(format!("{id}.json"));
    assert!(document.exists(), "the macro must be a document on disk");

    // The studio reads the list of the store again, so the agent sees the
    // macro it has just written.
    let listed = bridge.invoke("list_macros", "{}").expect("the list works");
    let macros = listed["macros"].as_array().expect("a list of macros");
    assert_eq!(macros.len(), 1);
    assert_eq!(macros[0]["name"], "Filter sweep");

    stop.store(true, Ordering::Relaxed);
    worker.join().expect("the worker stops");
}

/// The agent fires a macro, and the studio replays it.
#[test]
fn the_agent_fires_a_macro_and_the_studio_replays_it() {
    let (mut bridge, temp) = bridge_with_track();
    bridge.set_access(McpAccess::TransportControl);
    let (studio, stop, worker) = studio(&bridge, temp.path());

    // The deck knows its tempo, so that the macro has an anchor.
    {
        let mut state = studio.lock().unwrap();
        let _ = crate::dj::update(
            &mut state,
            DjMessage::LoadTrack {
                deck: 0,
                track: LoadedTrack {
                    path: std::path::PathBuf::from("/music/Sweep.mp3"),
                    title: "Sweep".to_string(),
                    artist: "Artist".to_string(),
                    bpm: Some(120.0),
                    key: None,
                    track_id: None,
                    content_hash: None,
                    loudness: LoudnessMeasurement::new(None, None, None),
                },
            },
        );
    }

    let written = bridge
        .invoke("create_macro", &macro_arguments("Sweep"))
        .expect("the macro is written");
    let id = written["id"].as_str().expect("an identifier").to_string();

    let outcome = bridge.invoke("apply_macro", &json!({ "macro_id": id }).to_string());
    let value = outcome.expect("the macro is replayed");
    assert_eq!(value["status"], "replaying");

    let state = studio.lock().unwrap();
    assert!(
        state.macros().is_replaying(),
        "the studio must replay the macro the agent fired"
    );
    drop(state);

    stop.store(true, Ordering::Relaxed);
    worker.join().expect("the worker stops");
}

/// The safe mode keeps the macro tools out of reach.
#[test]
fn the_safe_mode_refuses_the_macro_tools() {
    let (mut bridge, _temp) = bridge_with_track();
    bridge.set_access(McpAccess::ReadOnly);

    let written = bridge.invoke("create_macro", &macro_arguments("Sweep"));
    assert!(written.is_err(), "the safe mode refuses to write a macro");

    let fired = bridge.invoke("apply_macro", &json!({ "name": "Sweep" }).to_string());
    assert!(fired.is_err(), "the safe mode refuses to fire a macro");

    assert!(bridge.safe_mode(), "the safe mode is on");
    assert!(
        bridge.audit_entry_count() >= 2,
        "both refusals are written into the audit log"
    );
}

/// The default-deny mode refuses the macro tools as well.
#[test]
fn the_inactive_bridge_refuses_the_macro_tools() {
    let (mut bridge, _temp) = bridge_with_track();

    assert!(bridge
        .invoke("create_macro", &macro_arguments("Sweep"))
        .is_err());
    assert!(bridge
        .invoke("apply_macro", &json!({ "name": "Sweep" }).to_string())
        .is_err());
}

/// The agent reaches the pads of the second bank of the hot cues.
///
/// The agent counts the pads from one, the studio counts its slots from
/// zero: the fifth pad is the slot four, the eighth pad is the slot
/// seven.
#[test]
fn the_agent_triggers_the_pads_of_the_second_bank_of_the_hot_cues() {
    let (mut bridge, temp) = bridge_with_track();
    bridge.set_access(McpAccess::TransportControl);
    let (studio, stop, worker) = studio(&bridge, temp.path());

    let mut triggered = Vec::new();

    for (cue, slot) in [("hot_cue_5", 4usize), ("hot_cue_8", 7usize)] {
        let outcome = bridge.invoke(
            "trigger_cue",
            &json!({ "deck": "A", "cue": cue }).to_string(),
        );
        let value = outcome.expect("the cue is triggered");

        assert_eq!(
            value["cue"], cue,
            "the answer names the cue that was asked for"
        );
        assert_eq!(value["deck"], "A");

        triggered.push((cue, slot));
    }

    let state = studio.lock().unwrap();
    for (cue, slot) in triggered {
        assert!(
            state.deck(0).hot_cues[slot].is_some(),
            "the pad {slot} of {cue} holds the cue point of the playhead"
        );
    }
    assert!(
        state.deck(0).hot_cues[0].is_none(),
        "the first bank is untouched"
    );
    drop(state);

    stop.store(true, Ordering::Relaxed);
    worker.join().expect("the worker stops");
}

/// The pads of the agent and the slots of the studio are the same count.
///
/// The bridge names the pads, the studio numbers the slots; the two
/// counts have to agree, or a pad of the agent would drive another slot
/// of the studio.
#[test]
fn the_agent_and_the_studio_know_the_same_number_of_hot_cues() {
    assert_eq!(
        usize::from(phairdj_plugins::mcp::arguments::HOT_CUE_SLOTS),
        crate::dj::HOT_CUE_SLOTS
    );
}

/// The agent changes the curve the crossfader follows.
#[test]
fn the_agent_changes_the_curve_of_the_crossfader() {
    let (mut bridge, temp) = bridge_with_track();
    bridge.set_access(McpAccess::TransportControl);
    let (studio, stop, worker) = studio(&bridge, temp.path());

    let outcome = bridge.invoke(
        "set_crossfader_curve",
        &json!({ "curve": "scratch_cut" }).to_string(),
    );
    let value = outcome.expect("the curve is set");
    assert_eq!(value["curve"], "scratch_cut");

    let state = studio.lock().unwrap();
    assert_eq!(
        state.crossfader_curve(),
        CrossfaderCurve::ScratchCut,
        "the mixer of the studio follows the curve the agent named"
    );
    drop(state);

    stop.store(true, Ordering::Relaxed);
    worker.join().expect("the worker stops");
}

/// The safe mode keeps the curve of the crossfader out of reach.
#[test]
fn the_safe_mode_refuses_the_curve_of_the_crossfader() {
    let (mut bridge, _temp) = bridge_with_track();
    bridge.set_access(McpAccess::ReadOnly);

    let outcome = bridge.invoke(
        "set_crossfader_curve",
        &json!({ "curve": "linear" }).to_string(),
    );

    assert!(outcome.is_err(), "the safe mode refuses the tool");
    assert!(
        bridge.audit_entry_count() > 0,
        "the refusal is written into the audit log"
    );
}
