// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/tests.rs — the tests of the agent bridge.
//!
//! The tests drive the bridge over a real library and a real studio:
//! no mock stands in for the database or for the decks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use phairdj_library::Library;
use serde_json::json;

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
fn studio(bridge: &McpBridge) -> (Arc<Mutex<DjState>>, Arc<AtomicBool>, JoinHandle<()>) {
    let studio = Arc::new(Mutex::new(DjState::new()));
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
    let (studio, stop, worker) = studio(&bridge);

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
