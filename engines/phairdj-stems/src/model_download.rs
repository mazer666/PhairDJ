// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Download of the AI model files.
//!
//! HTDemucs ONNX models are large (about 290 MB) and are not shipped in
//! the binary.  This module fetches them from a reliable mirror
//! (Hugging Face) and verifies their integrity before they are used:
//!
//!   * the download is written to a temporary file next to its
//!     destination, never to the model itself;
//!   * the SHA-256 digest of the temporary file is compared with the
//!     digest that upstream records ([`crate::model_integrity::MODEL_SHA256`]);
//!   * only a file that matches the digest is moved into place;
//!   * a file that does not match is deleted, and the model that was
//!     there before is left untouched.
//!
//! # The download needs the consent of the user
//!
//! The download is a network access of about 290 MB.  It is never
//! started by a separation run: the user asks for it explicitly, for
//! example with the button of the settings panel of the application
//! (SEC-002, STEM-002 criterion 4).

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use tracing::info;

use crate::model_integrity::{ModelError, MODEL_SHA256, MODEL_URL};

/// Download the HTDemucs ONNX model to the given path with progress reporting.
///
/// The file is written to a temporary file first and is only moved to
/// `dest_path` when its SHA-256 digest matches `expected_sha256`.  A
/// download that fails the check leaves the destination untouched and
/// removes the temporary file.
///
/// The function is the only place in the project that fetches the
/// weights; it is called by an explicit action of the user.
pub async fn download_model<F>(
    dest_path: &Path,
    expected_sha256: &str,
    mut on_progress: F,
) -> Result<(), ModelError>
where
    F: FnMut(f32) + Send,
{
    info!(?dest_path, "Starting model download from {}", MODEL_URL);

    // Create the destination directory if needed.
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| ModelError::Io {
            reason: format!("{}: {}", parent.display(), error),
        })?;
    }

    let temporary_path = temporary_path_for(dest_path);

    // A temporary file of an earlier, interrupted download is of no use.
    let _ = std::fs::remove_file(&temporary_path);

    let client = reqwest::Client::new();
    let response = client
        .get(MODEL_URL)
        .send()
        .await
        .map_err(|error| ModelError::Download {
            reason: error.to_string(),
        })?;

    let total_size = response
        .content_length()
        .ok_or_else(|| ModelError::Download {
            reason: "the server did not name the size of the file".to_string(),
        })?;

    let mut file = File::create(&temporary_path).map_err(|error| ModelError::Io {
        reason: format!("{}: {}", temporary_path.display(), error),
    })?;

    let mut downloaded: u64 = 0;
    let mut stream = response.bytes_stream();

    while let Some(item) = stream.next().await {
        let chunk = item.map_err(|error| ModelError::Download {
            reason: error.to_string(),
        })?;

        file.write_all(&chunk).map_err(|error| ModelError::Io {
            reason: format!("{}: {}", temporary_path.display(), error),
        })?;

        downloaded += chunk.len() as u64;

        let progress = (downloaded as f32 / total_size as f32).min(1.0);
        on_progress(progress);
    }

    drop(file);

    // The digest of the file is computed on a blocking thread: the
    // hashing of 290 MB must not block the executor of the caller.
    let temporary = temporary_path.clone();
    let destination = dest_path.to_path_buf();
    let digest = expected_sha256.to_string();

    tokio::task::spawn_blocking(move || install_verified_file(&temporary, &destination, &digest))
        .await
        .map_err(|error| ModelError::Io {
            reason: format!("the check of the model was interrupted: {error}"),
        })??;

    info!(?dest_path, "Model download complete and verified");
    Ok(())
}

/// Verify a downloaded file and move it to its destination.
///
/// The digest decides: a file that does not match the expected digest
/// is deleted and the destination is left untouched.  A file that
/// matches takes the place of the model.
pub fn install_verified_file(
    temporary_path: &Path,
    dest_path: &Path,
    expected_sha256: &str,
) -> Result<(), ModelError> {
    // The digest decides: a file that does not match is not the model.
    // The temporary file is removed and the model that was there
    // before stays where it is.
    if let Err(error) = crate::model_integrity::verify_sha256(temporary_path, expected_sha256) {
        let _ = std::fs::remove_file(temporary_path);
        return Err(error);
    }

    // The verified file takes the place of the model.  A file that was
    // there before is removed first, so that the move works on every
    // operating system.
    if dest_path.exists() {
        std::fs::remove_file(dest_path).map_err(|error| ModelError::Io {
            reason: format!("{}: {}", dest_path.display(), error),
        })?;
    }

    std::fs::rename(temporary_path, dest_path).map_err(|error| ModelError::Io {
        reason: format!(
            "{} -> {}: {}",
            temporary_path.display(),
            dest_path.display(),
            error
        ),
    })?;

    Ok(())
}

/// Download the separation model with the digest that upstream records.
///
/// The digest is the one of [`MODEL_SHA256`].
pub async fn download_model_to<F>(dest_path: &Path, on_progress: F) -> Result<(), ModelError>
where
    F: FnMut(f32) + Send,
{
    download_model(dest_path, MODEL_SHA256, on_progress).await
}

/// The temporary file a download is written to.
///
/// The file sits next to the model, so that the move into place does
/// not cross a file system boundary.
fn temporary_path_for(dest_path: &Path) -> PathBuf {
    let name = dest_path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "model".to_string());

    dest_path.with_file_name(format!("{name}.part"))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_temporary_file_sits_next_to_the_model() {
        let path = Path::new("/models/htdemucs.onnx");
        assert_eq!(
            temporary_path_for(path),
            PathBuf::from("/models/htdemucs.onnx.part")
        );
    }

    #[test]
    fn a_tampered_download_does_not_produce_a_model_file() {
        let directory = tempfile::tempdir().expect("tempdir");
        let model_path = directory.path().join("htdemucs.onnx");
        let temporary_path = temporary_path_for(&model_path);

        // The file that arrives is not the file that was expected.
        std::fs::write(&temporary_path, b"not the model").expect("the file is written");

        // The digest of the content that was expected.
        let other = directory.path().join("expected.bin");
        std::fs::write(&other, b"the model").expect("the file is written");
        let expected = crate::model_integrity::sha256_of_file(&other).expect("digest");

        let outcome = install_verified_file(&temporary_path, &model_path, &expected);

        assert!(
            outcome.is_err(),
            "the tampered file is refused: {outcome:?}"
        );
        assert!(
            !model_path.exists(),
            "no model file is produced: {:?}",
            model_path
        );
        assert!(
            !temporary_path.exists(),
            "the tampered file is deleted: {:?}",
            temporary_path
        );
    }

    #[test]
    fn a_verified_download_becomes_the_model_file() {
        let directory = tempfile::tempdir().expect("tempdir");
        let model_path = directory.path().join("htdemucs.onnx");
        let temporary_path = temporary_path_for(&model_path);

        std::fs::write(&temporary_path, b"the model").expect("the file is written");
        let expected = crate::model_integrity::sha256_of_file(&temporary_path).expect("digest");

        install_verified_file(&temporary_path, &model_path, &expected)
            .expect("the file is installed");

        assert!(model_path.exists(), "the model is in place");
        assert!(!temporary_path.exists(), "the temporary file is gone");
        assert_eq!(
            std::fs::read(&model_path).expect("the model is read"),
            b"the model"
        );
    }

    #[test]
    fn a_failed_check_leaves_the_model_that_was_there_untouched() {
        let directory = tempfile::tempdir().expect("tempdir");
        let model_path = directory.path().join("htdemucs.onnx");
        let temporary_path = temporary_path_for(&model_path);

        // A model that was verified before is on the disk.
        std::fs::write(&model_path, b"the model").expect("the file is written");
        let expected = crate::model_integrity::sha256_of_file(&model_path).expect("digest");

        // The new download is damaged.
        std::fs::write(&temporary_path, b"the modfl").expect("the file is written");

        let outcome = install_verified_file(&temporary_path, &model_path, &expected);

        assert!(outcome.is_err(), "the damaged file is refused");
        assert_eq!(
            std::fs::read(&model_path).expect("the model is read"),
            b"the model",
            "the model that was there before is untouched"
        );
    }
}
