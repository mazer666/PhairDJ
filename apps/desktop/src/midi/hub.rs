// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/hub.rs — the MIDI hub of the desktop shell.
//!
//! The hub owns the worker thread, the list of the devices, the
//! bindings of the controller, the state of the MIDI learn and the
//! profile of the user.  It never blocks: the commands go into a
//! channel and the events come back through the outbox.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use iced::futures::channel::mpsc::UnboundedSender;
use phairdj_midi::{MidiDeviceInfo, MidiEvent};

use super::binding::MidiBinding;
use super::controls::{MidiControlMap, MidiTarget, SoftTakeover, TAKEOVER_TOLERANCE};
use super::map::MidiMap;
use super::profile::{ControllerPreset, MidiProfile};
use super::{MidiCommand, MidiUpdate, Outbox};

/// The name the profile of the user carries until the user renames it.
const DEFAULT_PROFILE_NAME: &str = "My Controller";

/// The MIDI hub of the window.
///
/// The hub owns the worker thread, the devices and the bindings of the
/// controller.  The bindings live in a [`MidiMap`], which also holds
/// the state of the MIDI learn.
#[derive(Debug)]
pub struct MidiHub {
    /// The commands of the worker.
    commands: Sender<MidiCommand>,
    /// The outbox the worker and the window share.
    outbox: Arc<Mutex<Outbox>>,
    /// The devices the system knows.
    devices: Vec<MidiDeviceInfo>,
    /// The device whose session is open.
    connected: Option<MidiDeviceInfo>,
    /// The last error of the MIDI subsystem.
    error: Option<String>,
    /// The bindings of the controller and the state of the learn.
    map: MidiMap,
    /// The soft takeover of the continuous controls.
    takeover: SoftTakeover,
    /// The preset the current bindings started from.
    preset: ControllerPreset,
    /// The name of the controller the bindings belong to.
    profile_name: String,
    /// The file the profile of the user is written to.
    profile_path: Option<PathBuf>,
    /// The message about the last profile action.
    profile_status: Option<String>,
}

impl MidiHub {
    /// Build the hub and start the worker thread.
    ///
    /// A machine on which the worker cannot be started still gets a hub:
    /// the window runs, it simply has no controller.
    pub fn new() -> Self {
        let (commands, receiver) = std::sync::mpsc::channel();
        let outbox = Arc::new(Mutex::new(Outbox::default()));
        let worker_outbox = Arc::clone(&outbox);

        if let Err(error) = std::thread::Builder::new()
            .name("phairdj-midi".to_string())
            .spawn(move || super::midi_worker(receiver, worker_outbox))
        {
            tracing::warn!("the MIDI worker could not be started: {}", error);
        }

        Self {
            commands,
            outbox,
            devices: Vec::new(),
            connected: None,
            error: None,
            map: MidiMap::shipped_defaults(),
            takeover: SoftTakeover::new(TAKEOVER_TOLERANCE),
            preset: ControllerPreset::PhairDJDefault,
            profile_name: DEFAULT_PROFILE_NAME.to_string(),
            profile_path: None,
            profile_status: None,
        }
    }

    /// The devices the system knows.
    pub fn devices(&self) -> &[MidiDeviceInfo] {
        &self.devices
    }

    /// The device whose session is open.
    pub fn connected(&self) -> Option<&MidiDeviceInfo> {
        self.connected.as_ref()
    }

    /// The last error of the MIDI subsystem.
    pub fn last_error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The text the panels show about the MIDI subsystem.
    pub fn status_text(&self) -> String {
        match self.connected.as_ref() {
            Some(device) => format!("Connected to {}.", device.name),
            None => match self.error.as_ref() {
                Some(error) => format!("No device is connected. {error}"),
                None => "No device is connected.".to_string(),
            },
        }
    }

    /// Send a command to the worker.
    pub fn send(&mut self, command: MidiCommand) {
        if self.commands.send(command).is_err() {
            self.error = Some("The MIDI worker is not running any more.".to_string());
        }
    }

    /// Attach the subscription channel of the window.
    ///
    /// The events which arrived before the channel existed are handed
    /// over now.
    pub fn attach(&mut self, sender: UnboundedSender<MidiUpdate>) {
        let mut guard = self
            .outbox
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        guard.attach(sender);
    }

    // -----------------------------------------------------------------------
    // The bindings of the controller
    // -----------------------------------------------------------------------

    /// The bindings of the controller.
    pub fn control_map(&self) -> &MidiControlMap {
        self.map.controls()
    }

    /// The binding that drives a target.
    pub fn binding_for(&self, target: MidiTarget) -> Option<MidiBinding> {
        self.map.controls().binding_for(target)
    }

    /// The takeover of the continuous controls.
    pub fn takeover(&mut self) -> &mut SoftTakeover {
        &mut self.takeover
    }

    /// The takeover of the continuous controls, for reading.
    ///
    /// The interface shows which controls wait for their takeover
    /// (MIDI-007 criterion 3); it only reads the state.
    pub fn takeover_state(&self) -> &SoftTakeover {
        &self.takeover
    }

    /// Arm the takeover of a control.
    ///
    /// The software moved the parameter: the hardware is ignored until
    /// it reaches the new value of the software.
    pub fn arm(&mut self, target: MidiTarget) {
        self.takeover.arm(target);
    }

    /// The bindings of the controller, one line each.
    pub fn bindings(&self) -> Vec<String> {
        self.map.controls().bindings()
    }

    /// Remove the binding of a target.
    ///
    /// The takeover of the target is forgotten: the control that comes
    /// next starts at the value of the software.
    pub fn unbind_target(&mut self, target: MidiTarget) -> Option<MidiBinding> {
        let removed = self.map.unbind_target(target);
        self.takeover.forget(target);
        removed
    }

    // -----------------------------------------------------------------------
    // The MIDI learn
    // -----------------------------------------------------------------------

    /// The target the learn waits for.
    pub fn armed_target(&self) -> Option<MidiTarget> {
        self.map.armed_target()
    }

    /// True while the learn waits for a message of the controller.
    pub fn is_learning(&self) -> bool {
        self.map.is_learning()
    }

    /// Arm the learn for a target.
    pub fn arm_learn(&mut self, target: MidiTarget) {
        self.map.arm_learn(target);
    }

    /// Cancel the learn.
    pub fn cancel_learn(&mut self) {
        self.map.cancel_learn();
    }

    /// Arm the learn for a target, or cancel it when it is already armed.
    pub fn toggle_learn(&mut self, target: MidiTarget) {
        if self.armed_target() == Some(target) {
            self.cancel_learn();
        } else {
            self.arm_learn(target);
        }
    }

    /// Learn a target from a message of the controller.
    ///
    /// The takeover of the learned target is armed again, so that the
    /// new control does not jump the value of the software.
    pub fn learn_from_message(&mut self, event: &MidiEvent) -> Option<(MidiTarget, MidiBinding)> {
        let learned = self.map.learn_from_message(event);

        if let Some((target, _)) = learned {
            self.takeover.arm(target);
        }

        learned
    }

    /// The message about the last attempt to learn.
    pub fn learn_notice(&self) -> Option<&str> {
        self.map.notice()
    }

    /// Set the message about the last attempt to learn.
    pub fn set_notice(&mut self, message: String) {
        self.map.set_notice(message);
    }

    // -----------------------------------------------------------------------
    // The profile of the user
    // -----------------------------------------------------------------------

    /// The preset the current bindings started from.
    pub fn preset(&self) -> ControllerPreset {
        self.preset
    }

    /// The name of the controller the bindings belong to.
    pub fn profile_name(&self) -> &str {
        &self.profile_name
    }

    /// The file the profile of the user is written to.
    pub fn profile_path(&self) -> Option<&Path> {
        self.profile_path.as_deref()
    }

    /// The file the profile of the user is written to.
    pub fn set_profile_path(&mut self, path: PathBuf) {
        self.profile_path = Some(path);
    }

    /// The message about the last profile action.
    pub fn profile_status(&self) -> Option<&str> {
        self.profile_status.as_deref()
    }

    /// Use the bindings of a built-in preset.
    pub fn apply_preset(&mut self, preset: ControllerPreset) {
        self.map.set_controls(preset.bindings());
        self.preset = preset;
        self.profile_name = preset.label().to_string();
        self.takeover.clear();
        self.profile_status = Some(format!("The bindings of '{}' are used.", preset.label()));
    }

    /// Restore the bindings that are shipped with the application.
    pub fn reset_defaults(&mut self) {
        self.map.reset_to_default();
        self.preset = ControllerPreset::PhairDJDefault;
        self.takeover.clear();
        self.profile_status = Some("The shipped bindings are used again.".to_string());
    }

    /// Read the profile of the user.
    ///
    /// A profile that cannot be read is reported and the bindings that
    /// are shipped with the application stay in place; the application
    /// never stops because of a damaged profile.
    pub fn load_profile(&mut self) -> Result<(), String> {
        let Some(path) = self.profile_path.clone() else {
            return Ok(());
        };

        match MidiProfile::load(&path) {
            Ok(Some(profile)) => {
                self.map.set_controls(profile.to_map());
                self.profile_name = profile.name.clone();
                if let Some(preset) = profile.preset() {
                    self.preset = preset;
                }
                self.takeover.clear();
                self.profile_status = Some(format!(
                    "The controller profile {} was loaded.",
                    path.display()
                ));
                Ok(())
            }
            Ok(None) => {
                self.profile_status = Some(format!(
                    "No controller profile was found in {}; the shipped bindings are used.",
                    path.display()
                ));
                Ok(())
            }
            Err(error) => {
                self.profile_status = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Write the profile of the user.
    pub fn save_profile(&mut self) -> Result<(), String> {
        let Some(path) = self.profile_path.clone() else {
            return Err("The path of the controller profile is unknown.".to_string());
        };

        let profile = MidiProfile::from_map(&self.profile_name, self.preset, self.map.controls());
        profile.save(&path)?;

        self.profile_status = Some(format!(
            "The controller profile was written to {}.",
            path.display()
        ));

        Ok(())
    }

    // -----------------------------------------------------------------------
    // The reports of the worker
    // -----------------------------------------------------------------------

    /// The devices the system knows.
    pub fn set_devices(&mut self, devices: Vec<MidiDeviceInfo>) {
        self.devices = devices;
    }

    /// The session of a device was opened.
    pub fn set_connected(&mut self, device: MidiDeviceInfo) {
        self.connected = Some(device);
        self.error = None;
    }

    /// The session was closed.
    pub fn set_disconnected(&mut self) {
        self.connected = None;
    }

    /// The MIDI subsystem reported an error.
    pub fn set_error(&mut self, message: String) {
        self.error = Some(message);
    }
}
