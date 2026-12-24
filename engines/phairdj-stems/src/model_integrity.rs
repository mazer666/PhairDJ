// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integrity check of the separation model.
//!
//! The weights of the separation model are not shipped with the
//! application: they are fetched from a mirror of the upstream project.
//! A file that comes from the network is only useful when it is the
//! file the upstream published.  Every file that is used for inference
//! therefore has to match the SHA-256 digest that upstream records for
//! it (STEM-003).
//!
//! # Where the digest comes from
//!
//! The model is stored in a Git LFS repository on Hugging Face.  The
//! LFS pointer of the file carries the digest of its content:
//!
//! ```text
//! version https://git-lfs.github.com/spec/v1
//! oid sha256:d2b401f322558cd57d67a752ed7be3fa55178a0626011eda8ac7bb74e17280c0
//! size 304321552
//! ```
//!
//! The digest in [`MODEL_SHA256`] is the `oid` of that pointer and
//! [`MODEL_SIZE_BYTES`] is its `size`.  The pointer is read from
//! `https://huggingface.co/smank/htdemucs-onnx/raw/main/htdemucs.onnx`.
//!
//! # What the check does
//!
//! [`verify_model_file`] reads the file in blocks, computes its SHA-256
//! and compares it with the recorded digest.  A file that does not
//! match is refused: it is neither used for inference nor left behind
//! as if it were the model.  The check is done twice: after a download
//! and before every inference that loads the file.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};
use thiserror::Error;

/// The mirror the separation model is fetched from.
///
/// The file is the ONNX export of the HTDemucs model of the upstream
/// project; it is not shipped with the application.
pub const MODEL_URL: &str = "https://huggingface.co/smank/htdemucs-onnx/resolve/main/htdemucs.onnx";

/// The SHA-256 digest of the separation model.
///
/// The digest is the `oid` of the Git LFS pointer of the file upstream;
/// see the module documentation for the pointer.
pub const MODEL_SHA256: &str = "d2b401f322558cd57d67a752ed7be3fa55178a0626011eda8ac7bb74e17280c0";

/// The size of the separation model in bytes.
///
/// The number is the `size` of the Git LFS pointer of the file
/// upstream.  It is a coarse check that rejects a truncated download
/// before the digest is computed.
pub const MODEL_SIZE_BYTES: u64 = 304_321_552;

/// The smallest size a file may have to be read as a model.
///
/// A file below this size is not the model: it is a page of an error
/// or a connection that was cut off.
pub const MIN_MODEL_BYTES: u64 = 1_000_000;

/// The size of the block the digest is computed over.
const READ_BLOCK_BYTES: usize = 64 * 1024;

// ---------------------------------------------------------------------------
// The error of the check
// ---------------------------------------------------------------------------

/// The reasons why a model file is refused.
///
/// The variants are typed on purpose: a caller has to be able to tell a
/// missing file from a damaged one, and both from a failed download.
#[derive(Debug, Error)]
pub enum ModelError {
    /// The model file is not on the disk.
    #[error("the model file is missing: {path}")]
    Missing {
        /// The path of the file that is missing.
        path: String,
    },

    /// The model file is too small to be the model.
    #[error("the model file is too small: {path} holds {actual} bytes")]
    TooSmall {
        /// The path of the file.
        path: String,
        /// The size of the file in bytes.
        actual: u64,
    },

    /// The digest of the model file does not match the recorded one.
    #[error("the SHA-256 of the model does not match: expected {expected}, found {actual}")]
    DigestMismatch {
        /// The digest that was expected.
        expected: String,
        /// The digest that was computed.
        actual: String,
    },

    /// The model file could not be read.
    #[error("the model file could not be read: {reason}")]
    Io {
        /// The reason of the failure.
        reason: String,
    },

    /// The model could not be fetched.
    #[error("the download of the model failed: {reason}")]
    Download {
        /// The reason of the failure.
        reason: String,
    },
}

impl From<ModelError> for phairdj_core::Error {
    /// The error of the check becomes an error of the crate.
    ///
    /// The wording of the variant is kept, so that the reason reaches
    /// the interface: a user has to know whether the model is missing
    /// or damaged.
    fn from(error: ModelError) -> Self {
        phairdj_core::Error::other(error.to_string())
    }
}

// ---------------------------------------------------------------------------
// The check
// ---------------------------------------------------------------------------

/// The SHA-256 digest of a file, as a lower case hexadecimal string.
pub fn sha256_of_file(path: &Path) -> Result<String, ModelError> {
    let file = File::open(path).map_err(|error| ModelError::Io {
        reason: format!("{}: {}", path.display(), error),
    })?;

    let mut reader = BufReader::with_capacity(READ_BLOCK_BYTES, file);
    let mut hasher = Sha256::new();
    let mut block = vec![0u8; READ_BLOCK_BYTES];

    loop {
        let read = reader.read(&mut block).map_err(|error| ModelError::Io {
            reason: format!("{}: {}", path.display(), error),
        })?;

        if read == 0 {
            break;
        }

        hasher.update(&block[..read]);
    }

    Ok(hex(&hasher.finalize()))
}

/// The SHA-256 digest of a file, compared with the expected one.
///
/// The comparison ignores the case and the surrounding blanks of the
/// expected digest, so that a digest copied from a text file is
/// accepted.
pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), ModelError> {
    let actual = sha256_of_file(path)?;

    if !actual.eq_ignore_ascii_case(expected.trim()) {
        return Err(ModelError::DigestMismatch {
            expected: expected.trim().to_lowercase(),
            actual,
        });
    }

    Ok(())
}

/// The check of the model file that is used for inference.
///
/// The file has to exist, has to be of a plausible size and has to
/// match the recorded digest.  A file that fails the check is never
/// used for inference.
pub fn verify_model_file(path: &Path) -> Result<(), ModelError> {
    if !path.exists() {
        return Err(ModelError::Missing {
            path: path.display().to_string(),
        });
    }

    let size = std::fs::metadata(path)
        .map_err(|error| ModelError::Io {
            reason: format!("{}: {}", path.display(), error),
        })?
        .len();

    if size < MIN_MODEL_BYTES {
        return Err(ModelError::TooSmall {
            path: path.display().to_string(),
            actual: size,
        });
    }

    verify_sha256(path, MODEL_SHA256)
}

/// True when the file at the path is the model.
///
/// The function answers the question of the interface: is the model
/// installed and does it match its digest?  A file that is there but
/// damaged is not installed, because it cannot be used.
pub fn model_is_verified(path: &Path) -> bool {
    verify_model_file(path).is_ok()
}

/// The hexadecimal text of a digest.
fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);

    for byte in bytes {
        use std::fmt::Write;
        // The write into a string cannot fail.
        let _ = write!(text, "{byte:02x}");
    }

    text
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The digest of a text, computed by the module itself.
    fn digest_of(text: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(text.as_bytes());
        hex(&hasher.finalize())
    }

    #[test]
    fn the_digest_of_a_file_matches_the_digest_of_its_content() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("model.bin");
        std::fs::write(&path, b"the model").expect("the file is written");

        assert_eq!(
            sha256_of_file(&path).expect("the digest"),
            digest_of("the model")
        );
    }

    #[test]
    fn the_digest_of_an_empty_file_is_the_well_known_one() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("empty.bin");
        std::fs::write(&path, b"").expect("the file is written");

        assert_eq!(
            sha256_of_file(&path).expect("the digest"),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn a_matching_digest_is_accepted() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("model.bin");
        std::fs::write(&path, b"the model").expect("the file is written");

        let expected = digest_of("the model");
        assert!(verify_sha256(&path, &expected).is_ok());
    }

    #[test]
    fn a_changed_byte_is_refused() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("model.bin");
        std::fs::write(&path, b"the model").expect("the file is written");

        let expected = digest_of("the model");
        std::fs::write(&path, b"the modfl").expect("the file is changed");

        let error = verify_sha256(&path, &expected).expect_err("the change is seen");
        assert!(
            matches!(error, ModelError::DigestMismatch { .. }),
            "the error names the digest: {error}"
        );
    }

    #[test]
    fn a_missing_file_is_refused() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("missing.bin");

        let error = verify_sha256(&path, MODEL_SHA256).expect_err("the file is missing");
        assert!(
            matches!(error, ModelError::Io { .. }),
            "the error names the file: {error}"
        );
    }

    #[test]
    fn a_file_that_is_too_small_is_refused_before_the_digest_is_computed() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("model.bin");
        std::fs::write(&path, b"not the model").expect("the file is written");

        let error = verify_model_file(&path).expect_err("the file is too small");
        assert!(
            matches!(error, ModelError::TooSmall { .. }),
            "the error names the size: {error}"
        );
    }

    #[test]
    fn a_missing_model_is_refused() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("missing.bin");

        let error = verify_model_file(&path).expect_err("the model is missing");
        assert!(
            matches!(error, ModelError::Missing { .. }),
            "the error names the missing file: {error}"
        );
    }

    #[test]
    fn the_recorded_digest_has_the_shape_of_a_sha256() {
        assert_eq!(MODEL_SHA256.len(), 64);
        assert!(
            MODEL_SHA256.chars().all(|c| c.is_ascii_hexdigit()),
            "the digest is hexadecimal: {MODEL_SHA256}"
        );
        const { assert!(MODEL_SIZE_BYTES > MIN_MODEL_BYTES) };
    }
}
