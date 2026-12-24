// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/sampler_kit.rs — the kit of the performance sampler of the user.
//!
//! The kit is the four pads of the performance sampler as the user left
//! them: the file of every pad, its gain, its loop and its choke.  The
//! kit is written into the configuration directory of the platform, next
//! to the settings of the user, and it is read again when the
//! application starts.
//!
//! The file belongs to the user, so it is written like the controller
//! profile is written:
//!
//!   * the file is replaced in one step — a temporary file is written
//!     first and renamed afterwards — so that a half written kit can
//!     never be read;
//!   * the file carries the permissions of a private file (0600 on the
//!     platforms that have them);
//!   * a symbolic link in the place of the kit is refused: the
//!     application never writes a file it does not own (SEC-004).
//!
//! Two rules hold for the reading:
//!
//!   * a kit that is damaged — broken JSON or a revision this build
//!     does not know — is reported and never guessed.  The pads start
//!     empty, and the file of the user is left alone: a kit that could
//!     not be read is never overwritten in that session, so the user can
//!     repair it;
//!   * a pad whose file is not on the disk any more keeps its place in
//!     the kit — the file may come back — but it is not loaded, and the
//!     studio says which file is missing.  The other pads of the kit are
//!     never touched by it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::sampler::{sample_name, DEFAULT_SAMPLE_GAIN, MAX_SAMPLE_GAIN, MIN_SAMPLE_GAIN};
use super::{DjState, SamplerState, SAMPLER_SLOT_COUNT};

/// The name of the file the kit of the user is written to.
pub const SAMPLER_KIT_FILE_NAME: &str = "sampler_kit.json";

/// The revision of the kit format this build understands.
///
/// A file that declares another revision is refused instead of being
/// read with a guess (CORE-006).
pub const SAMPLER_KIT_VERSION: u32 = 1;

/// One pad of the kit of the user.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerKitPad {
    /// The file of the sample, when the pad holds one.
    pub path: Option<PathBuf>,
    /// The linear gain of the pad: 1.0 is unity.
    ///
    /// A gain that is not a number never reaches the studio: the value
    /// is read as the gain of a fresh pad.
    #[serde(default = "default_gain", deserialize_with = "gain_from_json")]
    pub gain: f32,
    /// True when the sample repeats.
    pub loop_enabled: bool,
    /// True when the pad takes the sample away from the other pads of
    /// the choke group.
    pub choke_enabled: bool,
}

/// The gain of a pad that was never touched.
fn default_gain() -> f32 {
    DEFAULT_SAMPLE_GAIN
}

/// The gain of a pad that is read from a file.
///
/// A gain that is not a number — the empty value of a file that was
/// written by a broken program — is read as the gain of a fresh pad:
/// one broken value never costs the user the whole kit.
fn gain_from_json<'de, D>(deserializer: D) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<f64>::deserialize(deserializer)?;

    Ok(match value {
        Some(gain) if gain.is_finite() => gain as f32,
        _ => DEFAULT_SAMPLE_GAIN,
    })
}

impl Default for SamplerKitPad {
    fn default() -> Self {
        Self {
            path: None,
            gain: DEFAULT_SAMPLE_GAIN,
            loop_enabled: false,
            choke_enabled: false,
        }
    }
}

impl SamplerKitPad {
    /// The pad of the kit that belongs to a pad of the studio.
    pub fn of(pad: &super::sampler::SamplerPadState) -> Self {
        Self {
            path: pad.path.clone(),
            gain: pad.gain,
            loop_enabled: pad.loop_enabled,
            choke_enabled: pad.choke_enabled,
        }
    }
}

/// The kit of the performance sampler of the user.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerKit {
    /// The revision of the kit format.
    pub version: u32,
    /// The pads of the kit, in the order of the pads of the studio.
    pub pads: Vec<SamplerKitPad>,
}

impl SamplerKit {
    /// The kit that belongs to the pads of the studio.
    pub fn of(state: &SamplerState) -> Self {
        Self {
            version: SAMPLER_KIT_VERSION,
            pads: state.pads.iter().map(SamplerKitPad::of).collect(),
        }
    }

    /// The pad of the kit that belongs to a pad of the studio.
    ///
    /// A kit with fewer pads than the studio has an empty pad for the
    /// missing ones: the pads of the studio are never shorter than the
    /// kit.
    pub fn pad(&self, index: usize) -> SamplerKitPad {
        self.pads.get(index).cloned().unwrap_or_default()
    }
}

/// What the restoration of a kit did.
///
/// The report names the pads that are loaded in the background and the
/// pads whose file is not on the disk any more.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SamplerRestore {
    /// The pads whose sample is loaded in the background: the pad of the
    /// studio and the file it holds.
    pub loads: Vec<(u8, PathBuf)>,
    /// The pads whose file is not on the disk any more.
    pub missing: Vec<(u8, PathBuf)>,
}

// ---------------------------------------------------------------------------
// The file of the kit
// ---------------------------------------------------------------------------

/// The path the kit of the user is written to.
///
/// The file lives next to the settings of the user, in the configuration
/// directory of the platform.
pub fn user_sampler_kit_path() -> Result<PathBuf, String> {
    phairdj_core::config::user_config_file_path(SAMPLER_KIT_FILE_NAME)
        .map_err(|error| format!("The path of the sampler kit is unknown: {error}"))
}

/// Write the kit of the user into a file.
///
/// The file is written with the permissions of a private file and it
/// replaces the old one in one step, so that a half written kit can
/// never be read.
pub fn save_kit(path: &Path, kit: &SamplerKit) -> Result<(), String> {
    let text = serde_json::to_string_pretty(kit)
        .map_err(|error| format!("The sampler kit could not be written: {error}"))?;

    let directory = path
        .parent()
        .ok_or_else(|| format!("The sampler kit {} has no directory.", path.display()))?;

    std::fs::create_dir_all(directory).map_err(|error| {
        format!(
            "The directory {} could not be created: {error}",
            directory.display()
        )
    })?;

    // A symbolic link in the place of the kit would change a file the
    // application does not own (SEC-004 criterion 3).
    if let Ok(metadata) = std::fs::symlink_metadata(path) {
        if metadata.file_type().is_symlink() {
            return Err(format!(
                "The sampler kit {} is a symbolic link; it was not written.",
                path.display()
            ));
        }
    }

    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(SAMPLER_KIT_FILE_NAME);
    let temporary = directory.join(format!("{file_name}.tmp"));

    std::fs::write(&temporary, text.as_bytes()).map_err(|error| {
        format!(
            "The sampler kit {} could not be written: {error}",
            temporary.display()
        )
    })?;
    set_private_permissions(&temporary)?;

    std::fs::rename(&temporary, path).map_err(|error| {
        format!(
            "The sampler kit {} could not be written: {error}",
            path.display()
        )
    })?;

    Ok(())
}

/// Read the kit of the user from a file.
///
/// A file that does not exist is not an error: the application starts
/// with empty pads.  A file that cannot be read is reported, never
/// guessed.
pub fn load_kit(path: &Path) -> Result<Option<SamplerKit>, String> {
    if !path.exists() {
        return Ok(None);
    }

    let text = std::fs::read_to_string(path).map_err(|error| {
        format!(
            "The sampler kit {} could not be read: {error}",
            path.display()
        )
    })?;

    let kit: SamplerKit = serde_json::from_str(&text).map_err(|error| {
        format!(
            "The sampler kit {} is damaged and was not read: {error}",
            path.display()
        )
    })?;

    if kit.version != SAMPLER_KIT_VERSION {
        return Err(format!(
            "The sampler kit {} declares the version {} but this build understands version {SAMPLER_KIT_VERSION}.",
            path.display(),
            kit.version
        ));
    }

    Ok(Some(kit))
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

/// The gain of a pad that is read from a file.
///
/// A gain that is not a number, or one that lies outside the range of
/// the studio, is brought back into the range: the kit of the user never
/// sets a gain the studio cannot play.
fn sanitize_gain(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.clamp(MIN_SAMPLE_GAIN, MAX_SAMPLE_GAIN)
    } else {
        DEFAULT_SAMPLE_GAIN
    }
}

// ---------------------------------------------------------------------------
// The studio and the kit
// ---------------------------------------------------------------------------

impl DjState {
    /// The file the kit of the performance sampler is written to.
    pub fn sampler_kit_path(&self) -> Option<&Path> {
        self.sampler_kit_path.as_deref()
    }

    /// Tell the studio where the kit of the user is written.
    ///
    /// The application knows the directories of the platform; the studio
    /// alone does not touch the disk until the path is known.
    pub fn set_sampler_kit_path(&mut self, path: PathBuf) {
        self.sampler_kit_path = Some(path);
    }

    /// Write the kit of the performance sampler.
    ///
    /// The kit is written whenever a pad changes: a pad that holds a
    /// file, a gain, a loop or a choke.  A studio without a path writes
    /// nothing, and a kit that could not be read is never overwritten.
    pub fn persist_sampler_kit(&mut self) {
        let Some(path) = self.sampler_kit_path.clone() else {
            return;
        };

        if !self.sampler_kit_writable {
            return;
        }

        let kit = SamplerKit::of(&self.sampler);

        if let Err(error) = save_kit(&path, &kit) {
            self.errors
                .push(format!("The sampler kit could not be saved ({error})."));
        }
    }

    /// Restore the pads of the performance sampler from a kit.
    ///
    /// The gain, the loop and the choke of every pad are restored right
    /// away; the sample of a pad whose file is on the disk is loaded in
    /// the background afterwards.  A pad whose file is missing keeps its
    /// place in the kit, but it is not loaded and the report says which
    /// file is missing.
    pub fn restore_sampler_kit(&mut self, kit: &SamplerKit) -> SamplerRestore {
        let mut restore = SamplerRestore::default();

        for index in 0..SAMPLER_SLOT_COUNT {
            let kit_pad = kit.pad(index);
            let gain = sanitize_gain(kit_pad.gain);
            let path = kit_pad.path.clone();

            if let Some(pad) = self.sampler.pads.get_mut(index) {
                pad.gain = gain;
                pad.loop_enabled = kit_pad.loop_enabled;
                pad.choke_enabled = kit_pad.choke_enabled;
                pad.playing = false;
                pad.path = path.clone();
                pad.name = path.as_deref().map(sample_name);
            }

            // The gain and the loop of the pad belong to the engine as
            // well: the studio and the engine must not disagree about
            // the level of a pad.
            self.send_pad_gain_to_engine(index, gain);
            self.send_pad_loop_to_engine(index, kit_pad.loop_enabled);

            let Some(path) = path else {
                continue;
            };

            if path.is_file() {
                restore.loads.push((index as u8, path.clone()));
                // The sample of the pad is decoded in the background:
                // the window keeps drawing while the kit is restored.
                self.queue_sampler_restore(index as u8, path);
            } else {
                restore.missing.push((index as u8, path));
            }
        }

        restore
    }

    /// The pads that wait for the background load of their sample.
    pub(super) fn take_sampler_restore(&mut self) -> Vec<(u8, PathBuf)> {
        std::mem::take(&mut self.sampler_restore_pending)
    }

    /// Remember that a pad waits for the background load of its sample.
    pub(super) fn queue_sampler_restore(&mut self, slot: u8, path: PathBuf) {
        self.sampler_restore_pending.push((slot, path));
    }

    /// Refuse to write the kit of the user.
    ///
    /// A kit that could not be read belongs to the user: it is left
    /// alone until the user repairs or removes it.
    pub fn lock_sampler_kit(&mut self) {
        self.sampler_kit_writable = false;
    }
}
