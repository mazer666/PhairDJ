// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// MLX backend for stem separation on Apple Silicon.
///
/// # Availability
///
/// The MLX backend is an **opt-in** Cargo feature.  It is only compiled
/// when the `mlx` feature is enabled *and* the target is macOS on
/// Apple Silicon:
///
/// ```text
/// #[cfg(all(feature = "mlx", target_os = "macos", target_arch = "aarch64"))]
/// ```
///
/// The feature is off by default because the vendored `mlx-sys` build
/// requires Xcode's optional MetalToolchain, which is not part of a
/// default macOS installation.  With the feature disabled this module
/// still exists — so the public API is identical on every platform — but
/// the backend reports itself as unavailable and the fully functional
/// ONNX backend performs the separation instead.
///
/// # Status
///
/// HTDemucs graph porting to MLX Rust is currently pending. To ensure
/// no silent silence/stubs are produced, `is_available()` returns `false`,
/// forcing the engine to use the fully functional ONNX backend.
///
/// Once the model architecture is ported to `mlx-rs`, this backend will
/// provide the highest performance on Apple Silicon.
///
/// See `specs/03-ai-stems.md` for the full design.
use phairdj_core::{Error, Result};

use crate::backend::{InferenceRequest, InferenceResult, StemBackend};

/// `true` when the MLX backend code was compiled into this build.
///
/// This is the single source of truth for "is MLX part of this binary".
/// It is `false` when the Cargo feature `mlx` is disabled, or when the
/// target is not macOS on Apple Silicon.
pub const MLX_COMPILED_IN: bool = cfg!(all(
    feature = "mlx",
    target_os = "macos",
    target_arch = "aarch64"
));

// ---------------------------------------------------------------------------
// MlxBackend
// ---------------------------------------------------------------------------

/// Apple Silicon / MLX inference backend.
pub struct MlxBackend {
    #[cfg(all(feature = "mlx", target_os = "macos", target_arch = "aarch64"))]
    model_loaded: std::sync::Mutex<bool>,
}

impl MlxBackend {
    /// Create a new MLX backend instance.
    ///
    /// Does not load model weights yet — weights are loaded lazily on the
    /// first `infer()` call.  This keeps app startup fast.
    pub fn new() -> Self {
        Self {
            #[cfg(all(feature = "mlx", target_os = "macos", target_arch = "aarch64"))]
            model_loaded: std::sync::Mutex::new(false),
        }
    }

    /// Human readable reason why the MLX backend cannot serve requests.
    ///
    /// This is surfaced in the logs so the operator knows *why* the ONNX
    /// backend is active instead of guessing.
    pub fn unavailable_reason(&self) -> &'static str {
        if !cfg!(feature = "mlx") {
            "MLX backend unavailable: Cargo feature 'mlx' is disabled"
        } else if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            "MLX backend unavailable: only supported on macOS on Apple Silicon"
        } else {
            "MLX backend compiled in, but the HTDemucs graph is not ported to MLX yet"
        }
    }

    /// `true` when an MLX GPU device is reachable.
    ///
    /// Only meaningful when the backend was compiled in; it always returns
    /// `false` otherwise.
    pub fn hardware_available(&self) -> bool {
        #[cfg(all(feature = "mlx", target_os = "macos", target_arch = "aarch64"))]
        {
            metal_device_available()
        }
        #[cfg(not(all(feature = "mlx", target_os = "macos", target_arch = "aarch64")))]
        {
            false
        }
    }

    #[cfg(all(feature = "mlx", target_os = "macos", target_arch = "aarch64"))]
    fn get_or_load_model(&self) -> Result<()> {
        let mut loaded = self
            .model_loaded
            .lock()
            .map_err(|e| Error::Settings(e.to_string()))?;
        if !*loaded {
            let model_path = directories::ProjectDirs::from("io", "PhairDJ", "PhairDJ")
                .map(|d| d.data_local_dir().join("models/htdemucs.safetensors"))
                .unwrap_or_default();

            if !model_path.exists() {
                return Err(Error::Settings(format!(
                    "MLX model not found at {}",
                    model_path.display()
                )));
            }

            // In a full implementation, we'd load the safetensors and instantiate the NN layers here.
            // mlx_rs::nn::load_weights(&model, &model_path)...

            *loaded = true;
        }
        Ok(())
    }
}

impl Default for MlxBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl StemBackend for MlxBackend {
    fn name(&self) -> &'static str {
        "mlx"
    }

    fn is_available(&self) -> bool {
        // HTDemucs graph is not yet ported to MLX Rust.
        // We return false here to force the engine to use the fully functional ONNX backend
        // instead of a stub.
        false
    }

    /// Separate one segment into four stems using HTDemucs on MLX.
    fn infer(&self, _request: InferenceRequest) -> Result<InferenceResult> {
        // The HTDemucs graph is not ported to MLX yet, so no inference runs.
        // The weight check is still performed so the log tells the operator
        // whether the MLX weights are present for the future port.
        #[cfg(all(feature = "mlx", target_os = "macos", target_arch = "aarch64"))]
        if let Err(error) = self.get_or_load_model() {
            tracing::debug!("MLX weights are not ready: {}", error);
        }

        Err(Error::other(format!(
            "MLX inference is not yet implemented for HTDemucs. Use ONNX. ({})",
            self.unavailable_reason()
        )))
    }
}

// ---------------------------------------------------------------------------
// MLX hardware probe (only compiled with the `mlx` feature)
// ---------------------------------------------------------------------------

/// Query the MLX runtime for a usable GPU device.
#[cfg(all(feature = "mlx", target_os = "macos", target_arch = "aarch64"))]
fn metal_device_available() -> bool {
    match mlx_rs::Device::try_default() {
        Ok(device) => matches!(device.get_type(), Ok(mlx_rs::DeviceType::Gpu)),
        Err(error) => {
            tracing::warn!("MLX default device unavailable: {}", error);
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_name_is_mlx() {
        assert_eq!(MlxBackend::new().name(), "mlx");
    }

    #[test]
    fn unavailable_reason_always_explains_why_mlx_is_not_used() {
        let reason = MlxBackend::new().unavailable_reason();
        assert!(!reason.is_empty());
        assert!(reason.starts_with("MLX backend"));
    }

    #[test]
    fn compiled_in_flag_matches_the_cargo_feature() {
        // `MLX_COMPILED_IN` is a compile-time constant, so the check is done
        // in a `const` block: it is verified by the compiler, not at
        // runtime.
        const {
            assert!(
                MLX_COMPILED_IN
                    == cfg!(all(
                        feature = "mlx",
                        target_os = "macos",
                        target_arch = "aarch64"
                    ))
            );
        }
    }

    #[cfg(not(feature = "mlx"))]
    #[test]
    fn without_the_feature_mlx_reports_the_disabled_feature() {
        let reason = MlxBackend::new().unavailable_reason();
        assert!(reason.contains("feature 'mlx' is disabled"));
        assert!(!MlxBackend::new().hardware_available());
    }

    #[test]
    fn onnx_backend_is_the_fallback_whenever_mlx_is_unavailable() {
        // The ONNX backend must always be available so that a build without
        // the `mlx` feature can still separate stems.
        assert!(crate::onnx::OnnxBackend::new().is_available());
    }
}
