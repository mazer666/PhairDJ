// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/profile.rs — the controller profiles of the user.
//!
//! A profile is the set of the bindings of a controller.  PhairDJ ships
//! a few ready-made profiles; the user writes the profile of the
//! controller at hand into the file of the user configuration and it is
//! read again when the application starts.
//!
//! The file belongs to the user: it is written with the permissions of
//! a private file and it is never sent anywhere.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::binding::MidiBinding;
use super::controls::{MidiControlMap, MidiTarget, BEAT_ROLL_QUARTER_BEATS};

/// The name of the file the profile of the user is written to.
pub const PROFILE_FILE_NAME: &str = "midi_profile.json";

/// The number of hot cue pads in one bank.
///
/// The deck shows its hot cue pads in two banks of four, so the second
/// bank holds the slots four to seven.
const HOT_CUE_BANK_SIZE: usize = 4;

/// The number of the note the second bank of the hot cue pads starts at.
///
/// The first bank of the pads stands on the notes 40 to 43, the beat-roll
/// pads follow the slip mode on the notes 49 to 52; the second bank of
/// the hot cue pads takes the notes 53 to 56.
const SECOND_HOT_CUE_BANK_NOTE: u8 = 53;

/// The note of the vinyl brake of a deck.
///
/// The button of the brake follows the second bank of the hot cue pads.
const VINYL_BRAKE_NOTE: u8 = 57;

/// The note of the cycle of the slot of the effect rack.
///
/// The button follows the vinyl brake.
const FX_SLOT_CYCLE_NOTE: u8 = 58;

/// The first continuous control of the platter and of the effect rack.
///
/// The controls 1 to 7 belong to the mixer of a deck, the controls 8
/// and 9 of the first channel belong to the mixer of the studio.  The
/// controls of the platter and of the rack start behind them, so that
/// no control of the preset drives two targets.
const PLATTER_AND_FX_CC_START: u8 = 10;

/// The revision of the profile format this build understands.
///
/// A file that declares another revision is refused instead of being
/// read with a guess (CORE-006).
pub const PROFILE_VERSION: u32 = 1;

/// A controller profile that is shipped with the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerPreset {
    /// The bindings PhairDJ ships with.
    PhairDJDefault,
    /// The layout of a controller with two decks, one bank of eight
    /// continuous controls and one bank of eight keys.
    TwoDeckStandard,
    /// The layout of a controller that sends the deck A on the first
    /// MIDI channel and the deck B on the second one.
    DdjFlx4Style,
}

impl ControllerPreset {
    /// The presets the user can choose.
    pub fn all() -> [ControllerPreset; 3] {
        [
            ControllerPreset::PhairDJDefault,
            ControllerPreset::TwoDeckStandard,
            ControllerPreset::DdjFlx4Style,
        ]
    }

    /// The identifier of the preset in the profile file.
    pub fn id(&self) -> &'static str {
        match self {
            ControllerPreset::PhairDJDefault => "phairdj_default",
            ControllerPreset::TwoDeckStandard => "two_deck_standard",
            ControllerPreset::DdjFlx4Style => "ddj_flx4_style",
        }
    }

    /// The name of the preset in the user interface.
    pub fn label(&self) -> &'static str {
        match self {
            ControllerPreset::PhairDJDefault => "PhairDJ Default",
            ControllerPreset::TwoDeckStandard => "2-Deck Controller (CC/Note Standard)",
            ControllerPreset::DdjFlx4Style => "DDJ-FLX4 Style (Ch 1/2)",
        }
    }

    /// The bindings of the preset.
    pub fn bindings(&self) -> MidiControlMap {
        match self {
            ControllerPreset::PhairDJDefault => MidiControlMap::shipped_defaults(),
            ControllerPreset::TwoDeckStandard => two_deck_standard_bindings(),
            ControllerPreset::DdjFlx4Style => ddj_flx4_style_bindings(),
        }
    }

    /// The preset an identifier belongs to.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::all().into_iter().find(|preset| preset.id() == id)
    }
}

/// The bindings of a controller with two decks.
///
/// The keys drive the transport, the cue points and the cue source; the
/// continuous controls drive the faders, the crossfader, the master
/// gain and the filters.
fn two_deck_standard_bindings() -> MidiControlMap {
    let mut map = MidiControlMap::default();

    for (note, target) in [
        (36, MidiTarget::TogglePlay { deck: 0 }),
        (37, MidiTarget::TogglePlay { deck: 1 }),
        (38, MidiTarget::JumpToCue { deck: 0 }),
        (39, MidiTarget::JumpToCue { deck: 1 }),
        (40, MidiTarget::SyncDeck { deck: 0 }),
        (41, MidiTarget::SyncDeck { deck: 1 }),
        (42, MidiTarget::PflCue { deck: 0 }),
        (43, MidiTarget::PflCue { deck: 1 }),
    ] {
        map.bind(MidiBinding::Note { channel: 1, note }, target);
    }

    for (cc, target) in [
        (1, MidiTarget::Fader { deck: 0 }),
        (2, MidiTarget::Fader { deck: 1 }),
        (3, MidiTarget::Crossfader),
        (4, MidiTarget::MasterGain),
        (5, MidiTarget::Filter { deck: 0 }),
        (6, MidiTarget::Filter { deck: 1 }),
        (7, MidiTarget::CueMix),
        (8, MidiTarget::CueGain),
    ] {
        map.bind(MidiBinding::ControlChange { channel: 1, cc }, target);
    }

    map
}

/// The bindings of a controller in the style of a DDJ-FLX4.
///
/// The controller sends the deck A on the first MIDI channel and the
/// deck B on the second one.  The keys of a deck are the transport, the
/// cue point, the sync, the cue source, the eight hot cue pads, the two
/// beat jumps, the four beat loop, the key lock, the slip mode, the
/// four beat-roll pads, the vinyl brake and the cycle of the slot of the
/// effect rack; the continuous controls of a deck are its fader, its
/// trim, its filter, the three bands of its equaliser, the mix of its
/// effect rack, the platter of the jog bend and every value of the
/// effect rack.  The crossfader and the cue mix of the mixer stand on
/// the first channel.
///
/// The numbers of the keys follow the usual layout of the pads of a
/// two deck controller.  A controller that numbers its keys or its
/// channels differently is bound with the MIDI learn.
fn ddj_flx4_style_bindings() -> MidiControlMap {
    let mut map = MidiControlMap::default();

    for (channel, deck) in [(1u8, 0usize), (2u8, 1usize)] {
        for (note, target) in [
            (36, MidiTarget::TogglePlay { deck }),
            (37, MidiTarget::JumpToCue { deck }),
            (38, MidiTarget::SyncDeck { deck }),
            (39, MidiTarget::PflCue { deck }),
            (40, MidiTarget::HotCue { deck, slot: 0 }),
            (41, MidiTarget::HotCue { deck, slot: 1 }),
            (42, MidiTarget::HotCue { deck, slot: 2 }),
            (43, MidiTarget::HotCue { deck, slot: 3 }),
            (44, MidiTarget::BeatJump { deck, beats: 1 }),
            (45, MidiTarget::BeatJump { deck, beats: -1 }),
            (46, MidiTarget::LoopToggle4 { deck }),
            (47, MidiTarget::KeyLock { deck }),
            (48, MidiTarget::SlipToggle { deck }),
        ] {
            map.bind(MidiBinding::Note { channel, note }, target);
        }

        // The second bank of the hot cue pads: the pads five to eight.
        // They follow the beat-roll pads, so the first bank of the pads
        // keeps its four notes.
        for (offset, slot) in (HOT_CUE_BANK_SIZE..crate::dj::HOT_CUE_SLOTS).enumerate() {
            let note = SECOND_HOT_CUE_BANK_NOTE + offset as u8;

            map.bind(
                MidiBinding::Note { channel, note },
                MidiTarget::HotCue { deck, slot },
            );
        }

        // The four beat-roll pads follow the slip mode; they run a
        // quarter beat, a half beat, a beat and two beats.
        for (offset, quarter_beats) in BEAT_ROLL_QUARTER_BEATS.iter().enumerate() {
            let note = 49 + offset as u8;

            map.bind(
                MidiBinding::Note { channel, note },
                MidiTarget::BeatRoll {
                    deck,
                    quarter_beats: *quarter_beats,
                },
            );
        }

        // The buttons of the platter and of the effect rack follow the
        // second bank of the hot cue pads.
        map.bind(
            MidiBinding::Note {
                channel,
                note: VINYL_BRAKE_NOTE,
            },
            MidiTarget::VinylBrake { deck },
        );
        map.bind(
            MidiBinding::Note {
                channel,
                note: FX_SLOT_CYCLE_NOTE,
            },
            MidiTarget::FxSlotCycle { deck },
        );

        for (cc, target) in [
            (1, MidiTarget::Fader { deck }),
            (2, MidiTarget::Trim { deck }),
            (3, MidiTarget::Filter { deck }),
            (4, MidiTarget::Eq { deck, band: 0 }),
            (5, MidiTarget::Eq { deck, band: 1 }),
            (6, MidiTarget::Eq { deck, band: 2 }),
            (7, MidiTarget::FxMix { deck }),
        ] {
            map.bind(MidiBinding::ControlChange { channel, cc }, target);
        }

        // The controls of the platter and of the effect rack follow the
        // controls of the mixer of the deck: the jog bend, the wet mix
        // and the modulation of the flanger and of the phaser, the
        // feedback of the echo and the decay of the reverb.
        for (offset, target) in [
            MidiTarget::JogBend { deck },
            MidiTarget::FxFlangerWet { deck },
            MidiTarget::FxPhaserWet { deck },
            MidiTarget::FxFlangerRate { deck },
            MidiTarget::FxFlangerDepth { deck },
            MidiTarget::FxFlangerFeedback { deck },
            MidiTarget::FxPhaserRate { deck },
            MidiTarget::FxPhaserDepth { deck },
            MidiTarget::FxPhaserFeedback { deck },
            MidiTarget::FxEchoFeedback { deck },
            MidiTarget::FxReverbDecay { deck },
        ]
        .into_iter()
        .enumerate()
        {
            let cc = PLATTER_AND_FX_CC_START + offset as u8;

            map.bind(MidiBinding::ControlChange { channel, cc }, target);
        }
    }

    // The mixer stands on the first channel.
    map.bind(
        MidiBinding::ControlChange { channel: 1, cc: 8 },
        MidiTarget::Crossfader,
    );
    map.bind(
        MidiBinding::ControlChange { channel: 1, cc: 9 },
        MidiTarget::CueMix,
    );

    map
}

/// One binding of a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileAssignment {
    /// What the binding drives.
    pub target: MidiTarget,
    /// The control of the controller that drives it.
    pub binding: MidiBinding,
}

/// The controller profile of the user.
///
/// The profile is the list of the bindings; the name and the preset are
/// the information about the controller the profile belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiProfile {
    /// The revision of the profile format.
    pub version: u32,
    /// The name of the controller the profile belongs to.
    pub name: String,
    /// The identifier of the preset the profile started from.
    pub preset: String,
    /// The bindings of the controller.
    pub assignments: Vec<ProfileAssignment>,
}

impl MidiProfile {
    /// The profile of a set of bindings.
    pub fn from_map(name: &str, preset: ControllerPreset, map: &MidiControlMap) -> Self {
        let assignments = map
            .assignments()
            .into_iter()
            .map(|(target, binding)| ProfileAssignment { target, binding })
            .collect();

        Self {
            version: PROFILE_VERSION,
            name: name.to_string(),
            preset: preset.id().to_string(),
            assignments,
        }
    }

    /// The bindings of the profile.
    pub fn to_map(&self) -> MidiControlMap {
        MidiControlMap::from_assignments(
            self.assignments
                .iter()
                .map(|assignment| (assignment.target, assignment.binding)),
        )
    }

    /// The preset the profile started from, when it is known.
    pub fn preset(&self) -> Option<ControllerPreset> {
        ControllerPreset::from_id(&self.preset)
    }

    /// Write the profile into a file.
    ///
    /// The file is written with the permissions of a private file and
    /// it replaces the old one in one step, so that a half written
    /// profile can never be read.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| format!("The controller profile could not be written: {error}"))?;

        let directory = path.parent().ok_or_else(|| {
            format!(
                "The controller profile {} has no directory.",
                path.display()
            )
        })?;

        std::fs::create_dir_all(directory).map_err(|error| {
            format!(
                "The directory {} could not be created: {error}",
                directory.display()
            )
        })?;

        // A symbolic link in the place of the profile would change a
        // file the application does not own (SEC-004 criterion 3).
        if let Ok(metadata) = std::fs::symlink_metadata(path) {
            if metadata.file_type().is_symlink() {
                return Err(format!(
                    "The controller profile {} is a symbolic link; it was not written.",
                    path.display()
                ));
            }
        }

        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(PROFILE_FILE_NAME);
        let temporary = directory.join(format!("{file_name}.tmp"));

        std::fs::write(&temporary, text.as_bytes()).map_err(|error| {
            format!(
                "The controller profile {} could not be written: {error}",
                temporary.display()
            )
        })?;
        set_private_permissions(&temporary)?;

        std::fs::rename(&temporary, path).map_err(|error| {
            format!(
                "The controller profile {} could not be written: {error}",
                path.display()
            )
        })?;

        Ok(())
    }

    /// Read the profile of a file.
    ///
    /// A file that does not exist is not an error: the application falls
    /// back to the bindings that are shipped with it.  A file that
    /// cannot be read is reported, never guessed.
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        if !path.exists() {
            return Ok(None);
        }

        let text = std::fs::read_to_string(path).map_err(|error| {
            format!(
                "The controller profile {} could not be read: {error}",
                path.display()
            )
        })?;

        let profile: MidiProfile = serde_json::from_str(&text).map_err(|error| {
            format!(
                "The controller profile {} is damaged and was not read: {error}",
                path.display()
            )
        })?;

        if profile.version != PROFILE_VERSION {
            return Err(format!(
                "The controller profile {} declares the version {} but this build understands version {PROFILE_VERSION}.",
                path.display(),
                profile.version
            ));
        }

        Ok(Some(profile))
    }
}

/// The path the profile of the user is written to.
///
/// The file lives next to the settings of the user, in the
/// configuration directory of the platform.
pub fn user_profile_path() -> Result<PathBuf, String> {
    phairdj_core::config::user_config_file_path(PROFILE_FILE_NAME)
        .map_err(|error| format!("The path of the controller profile is unknown: {error}"))
}

/// Give a file the permissions of a private file.
///
/// The permissions are a property of the platforms that have them; a
/// platform without them keeps the default of the file system.
fn set_private_permissions(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(
            |error| {
                format!(
                    "The permissions of {} could not be set: {error}",
                    path.display()
                )
            },
        )?;
    }

    #[cfg(not(unix))]
    {
        let _ = path;
    }

    Ok(())
}
