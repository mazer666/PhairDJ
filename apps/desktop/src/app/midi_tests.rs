// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/midi_tests.rs — the tests of the MIDI integration of the window.
//!
//! The tests drive the window the way the worker of the MIDI hub does:
//! a message of the controller arrives and the window has to learn, to
//! bind or to drive the studio with it.

use phairdj_midi::parse_event;

use super::*;
use crate::midi::binding::MidiBinding;
use crate::midi::controls::MidiTarget;
use crate::midi::profile::ControllerPreset;
use crate::midi::MidiUpdate;
use std::path::Path;

/// The paths of a start-up in a temporary directory.
fn temp_paths(directory: &Path) -> BootstrapPaths {
    BootstrapPaths {
        settings_file: directory.join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.join("data").join("library.db"),
        cache_root: directory.join("cache"),
    }
}

/// A state of the window in a temporary directory.
fn temp_state(directory: &Path) -> AppState {
    bootstrap_with(&temp_paths(directory))
}

/// A control change of the controller.
fn control_change(channel: u8, cc: u8, value: u8) -> phairdj_midi::MidiEvent {
    parse_event(&[0xB0 | (channel - 1), cc, value]).expect("the packet is a control change")
}

/// A key press of the controller.
fn note_on(channel: u8, note: u8) -> phairdj_midi::MidiEvent {
    parse_event(&[0x90 | (channel - 1), note, 0x7F]).expect("the packet is a note on")
}

#[test]
fn a_learned_control_becomes_the_binding_of_the_target() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());

    state.midi.arm_learn(MidiTarget::Crossfader);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(4, 22, 64)));

    assert_eq!(
        state.midi.binding_for(MidiTarget::Crossfader),
        Some(MidiBinding::ControlChange { channel: 4, cc: 22 })
    );
    assert!(!state.midi.is_learning());
}

#[test]
fn a_message_of_the_controller_does_not_drive_the_studio_while_a_target_learns() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());

    // The control 1 of the shipped map drives the fader of deck A.
    let fader_before = state.dj.deck(0).fader;
    state.midi.arm_learn(MidiTarget::TogglePlay { deck: 0 });
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(1, 1, 127)));

    // The learn captured the message: the fader of the deck did not move.
    assert_eq!(state.dj.deck(0).fader, fader_before);
}

#[test]
fn a_learned_slip_button_switches_the_slip_mode_of_the_deck() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());

    // The user learns the slip mode of deck A on a key of the
    // controller.
    state.midi.arm_learn(MidiTarget::SlipToggle { deck: 0 });
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(5, 70)));

    assert_eq!(
        state.midi.binding_for(MidiTarget::SlipToggle { deck: 0 }),
        Some(MidiBinding::Note {
            channel: 5,
            note: 70
        })
    );
    assert!(!state.dj.deck(0).slip_enabled);

    // The next press of the key drives the studio.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(5, 70)));

    assert!(state.dj.deck(0).slip_enabled);
}

#[test]
fn the_soft_takeover_survives_a_rebinding() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::Fader { deck: 0 };

    // The control of the shipped map reaches the value of the software:
    // the takeover is done.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(1, 1, 127)));
    assert!(!state.midi.takeover().is_pending(&target));

    // The user binds another knob to the fader.  The new knob has to
    // reach the value of the software first, so that it does not jump
    // the volume of the deck (MIDI-007).
    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(6, 30, 127)));

    assert_eq!(
        state.midi.binding_for(target),
        Some(MidiBinding::ControlChange { channel: 6, cc: 30 })
    );
    assert!(state.midi.takeover().is_pending(&target));

    // The new knob stands far away from the value of the software: it is
    // ignored.
    let fader_before = state.dj.deck(0).fader;
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(6, 30, 127)));
    assert_eq!(state.dj.deck(0).fader, fader_before);
}

#[test]
fn a_rebound_control_of_the_old_binding_is_free_again() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::Fader { deck: 0 };

    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(6, 30, 127)));

    assert_eq!(
        state
            .midi
            .control_map()
            .target_for(&control_change(1, 1, 64)),
        None,
        "the old control of the fader does not drive it any more"
    );
}

#[test]
fn the_binding_of_a_target_can_be_removed() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::TogglePlay { deck: 1 };

    state.midi.unbind_target(target);

    assert_eq!(state.midi.binding_for(target), None);
    assert_eq!(
        state.midi.control_map().target_for(&note_on(1, 37)),
        None,
        "the key does not drive the transport any more"
    );
}

#[test]
fn the_shipped_bindings_come_back_with_the_reset() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());

    state.midi.unbind_target(MidiTarget::Fader { deck: 0 });
    state.midi.reset_defaults();

    assert_eq!(
        state.midi.binding_for(MidiTarget::Fader { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 })
    );
}

#[test]
fn a_preset_replaces_the_bindings_of_the_controller() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());

    state.midi.apply_preset(ControllerPreset::TwoDeckStandard);

    assert_eq!(state.midi.preset(), ControllerPreset::TwoDeckStandard);
    assert_eq!(
        state.midi.binding_for(MidiTarget::CueMix),
        Some(MidiBinding::ControlChange { channel: 1, cc: 7 })
    );
    assert_eq!(
        state.midi.binding_for(MidiTarget::Eq { deck: 0, band: 0 }),
        None,
        "the preset does not bind the equaliser"
    );
}

#[test]
fn the_profile_of_the_user_is_written_and_read_again() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let path = directory.path().join("config").join("midi_profile.json");

    state.midi.set_profile_path(path.clone());
    state.midi.arm_learn(MidiTarget::CueGain);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(2, 44, 64)));
    state.midi.save_profile().expect("the profile is written");

    assert!(path.exists(), "the profile is on the disk");

    // A second window reads the profile of the first one.
    let mut second = temp_state(directory.path());
    second.midi.set_profile_path(path);
    second.midi.load_profile().expect("the profile is read");

    assert_eq!(
        second.midi.binding_for(MidiTarget::CueGain),
        Some(MidiBinding::ControlChange { channel: 2, cc: 44 })
    );
}

#[test]
fn a_damaged_profile_is_reported_and_the_shipped_bindings_stay() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let path = directory.path().join("config").join("midi_profile.json");
    std::fs::create_dir_all(path.parent().expect("a directory")).expect("the directory");

    std::fs::write(&path, "not a profile at all").expect("the file is written");

    state.midi.set_profile_path(path);
    let outcome = state.midi.load_profile();

    assert!(outcome.is_err(), "the damage is reported");
    assert_eq!(
        state.midi.binding_for(MidiTarget::Fader { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 }),
        "the shipped bindings stay in place"
    );
}

#[test]
fn a_damaged_profile_is_reported_as_a_warning_of_the_window() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let config_directory = paths
        .settings_file
        .parent()
        .expect("a directory")
        .to_path_buf();
    std::fs::create_dir_all(&config_directory).expect("the directory is created");
    std::fs::write(config_directory.join("midi_profile.json"), "broken {").expect("the file");

    let state = bootstrap_with(&paths);

    assert!(
        state
            .warnings
            .iter()
            .any(|warning| warning.contains("controller profile")),
        "the damage is reported: {:?}",
        state.warnings
    );
}

// ---------------------------------------------------------------------------
// The performance targets
// ---------------------------------------------------------------------------

#[test]
fn a_learned_hot_cue_drives_the_pad_of_the_deck() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::HotCue { deck: 0, slot: 1 };

    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(3, 60)));

    assert_eq!(
        state.midi.binding_for(target),
        Some(MidiBinding::Note {
            channel: 3,
            note: 60
        })
    );

    // The pad was empty: the press stores the playhead as its cue
    // point.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(3, 60)));
    assert_eq!(
        state.dj.deck(0).hot_cues[1],
        Some(state.dj.deck(0).position_frames)
    );

    // The second press finds the cue point and keeps it.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(3, 60)));
    assert!(state.dj.deck(0).hot_cues[1].is_some());
}

#[test]
fn a_learned_loop_reaches_the_studio() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::LoopToggle4 { deck: 1 };

    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(2, 46)));

    assert_eq!(
        state.midi.binding_for(target),
        Some(MidiBinding::Note {
            channel: 2,
            note: 46
        })
    );

    // The press asks the studio for the loop of four beats.  A deck
    // without a track has no loop region, so the engine refuses it and
    // the studio reports the refusal; a studio without an engine places
    // the loop right away.  Both prove that the message of the
    // controller reached the studio.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(2, 46)));

    let placed = state.dj.deck(1).loop_enabled;
    let refused = state
        .dj
        .errors()
        .iter()
        .any(|error| error.contains("Deck B"));

    assert!(
        placed || refused,
        "the studio received the loop: placed {placed}, refused {refused}, errors {:?}",
        state.dj.errors()
    );
}

#[test]
fn a_learned_beat_jump_reaches_the_studio() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::BeatJump { deck: 0, beats: -1 };

    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(4, 70)));

    assert_eq!(
        state.midi.binding_for(target),
        Some(MidiBinding::Note {
            channel: 4,
            note: 70
        })
    );

    // The deck has no tempo yet, so the studio refuses the jump and
    // says so.  The message reached the studio all the same.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(4, 70)));
    assert!(
        state
            .dj
            .last_notice()
            .is_some_and(|notice| notice.contains("tempo of deck A")),
        "the studio answered: {:?}",
        state.dj.last_notice()
    );
}

#[test]
fn a_learned_mix_of_the_effect_rack_waits_for_the_hardware() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::FxMix { deck: 0 };

    // The software mix stands in the middle of the range.
    let _ = crate::dj::update(
        &mut state.dj,
        crate::dj::DjMessage::SetFxMix {
            deck: 0,
            value: 0.5,
        },
    );

    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(5, 21, 64)));

    assert_eq!(
        state.midi.binding_for(target),
        Some(MidiBinding::ControlChange { channel: 5, cc: 21 })
    );

    // The knob of the controller stands far away from the value of the
    // software: it is ignored (MIDI-007).
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(5, 21, 0)));
    assert_eq!(state.dj.deck(0).fx_mix, 0.5);

    // The knob reaches the value of the software: it drives the mix.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(5, 21, 64)));
    assert!(
        (state.dj.deck(0).fx_mix - 0.5).abs() < 0.02,
        "the mix followed the knob: {}",
        state.dj.deck(0).fx_mix
    );
}

#[test]
fn the_learn_of_a_performance_target_can_be_cleared_again() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::HotCue { deck: 1, slot: 0 };

    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(3, 60)));
    assert!(state.midi.binding_for(target).is_some());

    state.midi.unbind_target(target);

    assert_eq!(state.midi.binding_for(target), None);
    assert_eq!(
        state.midi.control_map().target_for(&note_on(3, 60)),
        None,
        "the key does not drive the pad any more"
    );
}

// ---------------------------------------------------------------------------
// The actions of the window
// ---------------------------------------------------------------------------

#[test]
fn a_learned_quick_library_toggles_the_quick_library() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::QuickLibraryExpandToggle;

    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(5, 64)));

    assert_eq!(
        state.midi.binding_for(target),
        Some(MidiBinding::Note {
            channel: 5,
            note: 64
        })
    );
    assert!(!state.quick_library_expanded);

    // The next press of the key expands the quick library.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(5, 64)));

    assert!(state.quick_library_expanded);
    assert!(
        state.settings.ui.quick_library_expanded,
        "the state of the quick library is a setting of the user"
    );

    // The next press compacts it again.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(note_on(5, 64)));

    assert!(!state.quick_library_expanded);
    assert!(!state.settings.ui.quick_library_expanded);
}

#[test]
fn a_learned_shortcuts_toggles_the_reference_of_the_shortcuts() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());
    let target = MidiTarget::ShortcutsToggle;

    state.midi.arm_learn(target);
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(2, 44, 64)));

    assert_eq!(
        state.midi.binding_for(target),
        Some(MidiBinding::ControlChange { channel: 2, cc: 44 })
    );
    assert_ne!(state.panel, Panel::Shortcuts);

    // The next message opens the reference of the keyboard shortcuts.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(2, 44, 64)));

    assert_eq!(state.panel, Panel::Shortcuts);

    // The next message closes it again.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(2, 44, 64)));

    assert_ne!(state.panel, Panel::Shortcuts);
}

// ---------------------------------------------------------------------------
// The visible state of the soft takeover
// ---------------------------------------------------------------------------

#[test]
fn a_change_of_the_software_reports_the_control_that_waits_for_its_takeover() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());

    // The user moves the fader of deck A in the software.  The control
    // of the controller is ignored until it reaches the new value, so
    // the interface has to show that (MIDI-007 criterion 3).
    let _ = super::update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetFader {
            deck: 0,
            value: 0.25,
        }),
    );

    let pending = pending_takeovers(&state);

    assert_eq!(pending.len(), 1, "one control waits: {pending:?}");
    assert_eq!(pending[0].label, "Fader A");
    assert!(
        (pending[0].percent - 25.0).abs() < 0.5,
        "the badge names the value of the software: {}",
        pending[0].percent
    );
}

#[test]
fn the_takeover_is_cleared_when_the_hardware_crosses_the_value_of_the_software() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());

    let _ = super::update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetFader {
            deck: 0,
            value: 0.5,
        }),
    );
    assert_eq!(
        pending_takeovers(&state).len(),
        1,
        "the control waits for the hardware"
    );

    // The control 1 of the shipped map drives the fader of deck A.  It
    // stands at zero and is moved to the value of the software: the
    // takeover is done and the badge disappears.
    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(1, 1, 0)));
    assert_eq!(
        pending_takeovers(&state).len(),
        1,
        "the control still waits: the hardware did not reach the value"
    );

    let _ = midi::handle_update(&mut state, MidiUpdate::Event(control_change(1, 1, 64)));
    assert!(
        pending_takeovers(&state).is_empty(),
        "the badge disappears: {:?}",
        pending_takeovers(&state)
    );
}

#[test]
fn a_control_that_is_never_touched_does_not_show_up_in_the_badge() {
    let directory = tempfile::tempdir().unwrap();
    let state = temp_state(directory.path());

    assert!(
        pending_takeovers(&state).is_empty(),
        "no control waits for its takeover"
    );
}
