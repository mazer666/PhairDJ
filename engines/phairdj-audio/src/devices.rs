// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! devices.rs — Output device enumeration and selection.
//!
//! The module holds the C bindings of the output device API and the safe
//! facade on top of them.  It is the fifth part of the FFI layer of this
//! crate; like `ffi.rs`, `cue.rs`, `fx.rs` and `tempo.rs` it contains
//! `unsafe` blocks, and no other module does.
//!
//! The device names are the ones the native engine matches a requested
//! device against: a requested name selects a device whose name contains it.

use crate::ffi::PhairdjEngine;
use crate::types::{self, BridgeError, EngineConfig, Result};
use crate::{lifecycle_guard, Engine};

use std::ffi::{CStr, CString};
use std::os::raw::c_char;

extern "C" {
    pub fn phairdj_engine_create_with_device(
        config: *const types::PhairdjEngineConfig,
        output_device_name: *const c_char,
    ) -> *mut PhairdjEngine;

    pub fn phairdj_engine_output_device_count() -> u32;

    pub fn phairdj_engine_output_device_name(
        index: u32,
        buf: *mut c_char,
        buf_len: u32,
    ) -> types::PhairdjResult;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

/// Maximum length of a device name the facade reads, including the terminator.
///
/// A longer name is refused by the native layer; the facade reports the
/// failure instead of truncating the name, because a truncated name would
/// not select the device it came from.
const MAX_DEVICE_NAME_LEN: usize = 1024;

/// Number of output devices the audio backend reports.
fn output_device_count() -> u32 {
    // SAFETY: the call takes no pointer and only reads the device list.
    unsafe { phairdj_engine_output_device_count() }
}

/// Read the name of the output device at `index` into `buf`.
///
/// `buf` holds the name and its terminator on success.
fn output_device_name(index: u32, buf: &mut [c_char]) -> types::PhairdjResult {
    debug_assert!(buf.len() <= u32::MAX as usize);
    // SAFETY: `buf` is a live buffer of the length passed to the native
    // function, which only writes within that length.
    unsafe { phairdj_engine_output_device_name(index, buf.as_mut_ptr(), buf.len() as u32) }
}

/// Create an engine for the given device name (`None` = system default).
fn create_with_device(
    config: &types::PhairdjEngineConfig,
    device_name: Option<&CString>,
) -> Option<*mut PhairdjEngine> {
    let name_ptr = device_name.map_or(std::ptr::null(), |name| name.as_ptr());
    // SAFETY: `config` and the name pointer are valid for the call duration;
    // a null name means "system default device".
    let handle = unsafe { phairdj_engine_create_with_device(config, name_ptr) };
    if handle.is_null() {
        None
    } else {
        Some(handle)
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// List the output devices the audio backend can play through.
///
/// The names are the ones [`Engine::with_output_device`] accepts.  Only
/// devices that can play audio are listed; the list is empty on a machine
/// without an audio backend.
pub fn list_output_devices() -> Vec<String> {
    let count = output_device_count();
    let mut devices = Vec::with_capacity(count as usize);

    for index in 0..count {
        let mut buffer = vec![0 as c_char; MAX_DEVICE_NAME_LEN];
        if output_device_name(index, &mut buffer) != types::PhairdjResult::Ok {
            // The device list changed between the count and the read, or the
            // name does not fit.  The device is skipped instead of being
            // reported with a broken name.
            continue;
        }
        // SAFETY: the native function writes a NUL-terminated string into the
        // buffer and reports success, so the buffer holds a valid C string.
        let name = unsafe { CStr::from_ptr(buffer.as_ptr()) };
        devices.push(name.to_string_lossy().into_owned());
    }

    devices
}

impl Engine {
    /// Create a new engine that plays through a specific output device.
    ///
    /// `device_name` selects the output device; `None` uses the system
    /// default device.  The name selects a device whose name contains it —
    /// the same rule the native engine applies.
    ///
    /// Without a device name the engine is created even when no output device
    /// is available (headless machines); [`Engine::is_running`] then reports
    /// `false`.  With a device name the call fails if the device does not
    /// exist or cannot be opened: an engine that plays through a different
    /// device than the one that was asked for would silently do the wrong
    /// thing.
    pub fn with_output_device(config: EngineConfig, device_name: Option<&str>) -> Result<Self> {
        let cfg = types::PhairdjEngineConfig {
            sample_rate: config.sample_rate,
            buffer_size: config.buffer_size,
            channel_count: config.channel_count,
        };

        let name = match device_name {
            Some(name) => {
                let name = CString::new(name).map_err(|_| BridgeError::BadPath)?;
                if !device_exists(&name) {
                    return Err(BridgeError::DeviceNotFound);
                }
                Some(name)
            }
            None => None,
        };

        // The lock serialises the PortAudio initialisation inside the native
        // engine; see ENGINE_LIFECYCLE_LOCK.
        let lifecycle_guard = lifecycle_guard();
        let handle = create_with_device(&cfg, name.as_ref());
        drop(lifecycle_guard);

        let Some(handle) = handle else {
            return Err(BridgeError::CreateFailed);
        };
        Ok(Self { handle })
    }
}

/// True when a device matches the requested name.
///
/// The rule is the one of the native engine: the name of the device contains
/// the requested name.
fn device_exists(requested: &CStr) -> bool {
    let requested = requested.to_string_lossy();
    list_output_devices()
        .iter()
        .any(|device| device.contains(requested.as_ref()))
}
