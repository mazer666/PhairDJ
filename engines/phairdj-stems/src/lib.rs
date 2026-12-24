// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// phairdj-stems — HTDemucs-based stem separation for PhairDJ.
///
/// # Overview
///
/// This crate splits audio tracks into four stems:
///   - **vocals** — lead vocals and backing vocals
///   - **drums**  — kick, snare, hi-hats, cymbals
///   - **bass**   — bass guitar and sub-bass
///   - **other**  — everything else (guitars, synths, strings, …)
///
/// Processing happens in the background so playback is never interrupted.
/// Results are cached on disk.  The same track is never analysed twice.
///
/// # Quick start
///
/// ```rust,no_run
/// use phairdj_stems::{StemService, StemStatus};
/// use phairdj_core::types::TrackId;
///
/// # #[tokio::main]
/// # async fn main() {
/// let service = StemService::new(None).await.unwrap();
/// let track   = TrackId::new();
/// service.enqueue(track, "/path/to/track.flac".into()).await.unwrap();
///
/// let mut rx = service.subscribe();
/// while let Ok((tid, status)) = rx.recv().await {
///     if tid == track {
///         match status {
///             StemStatus::Cached { paths } => {
///                 println!("vocals at {:?}", paths.vocals);
///                 break;
///             }
///             StemStatus::Failed { reason } => {
///                 eprintln!("error: {reason}");
///                 break;
///             }
///             _ => {}
///         }
///     }
/// }
/// # }
/// ```
///
/// # Module layout
///
/// | Module    | Responsibility                                           |
/// |-----------|----------------------------------------------------------|
/// | `backend` | `StemBackend` trait that both MLX and ONNX implement     |
/// | `mlx`     | Apple Silicon / MLX implementation (macOS only)          |
/// | `onnx`    | ONNX Runtime fallback (all platforms)                    |
/// | `queue`   | Async job scheduler with concurrency throttling          |
/// | `stitch`  | Overlap-add segment stitching + FLAC writing             |
/// | `paths`   | Cache directory layout helpers                           |
/// | `model_integrity` | SHA-256 check of the model weights                |
/// | `model_download`   | Download of the model weights, verified            |
///
/// # The model weights
///
/// The weights are not shipped with the application.  A separation
/// never downloads them: the download is an explicit action of the
/// user, it needs about 290 MB, and the file is only used when its
/// SHA-256 digest matches the digest that upstream records
/// ([`model_integrity::MODEL_SHA256`]).  A separation that finds no
/// model — or a model with a wrong digest — stops with a message that
/// names the reason.
///
/// The queue is split into a public part and internal helpers:
///
/// | Module     | Responsibility                                          |
/// |------------|---------------------------------------------------------|
/// | `job`      | Job descriptions handed to the queue                    |
/// | `status`   | Status vocabulary published to the subscribers          |
/// | `worker`   | Background worker that executes queued jobs             |
/// | `analysis` | CPU-bound decode / infer / stitch pipeline              |
///
/// # Cargo features
///
/// | Feature | Default | Effect                                                        |
/// |---------|---------|--------------------------------------------------------------|
/// | `mlx`   | off     | Compiles the Apple Silicon MLX backend.  Requires Xcode's    |
/// |         |         | optional MetalToolchain to build the vendored `mlx-sys`.     |
///
/// Without the `mlx` feature the crate builds and runs everywhere with
/// the ONNX Runtime backend, which provides the complete separation
/// functionality.  The MLX backend stays present but reports itself as
/// unavailable.
pub mod backend;
pub mod mlx;
pub mod model_download;
pub mod model_integrity;
pub mod onnx;
pub mod paths;
pub mod queue;
pub mod stitch;

// Internal modules — not part of the public API.
mod analysis;
mod job;
mod status;
mod worker;

// Re-export the main entry points so callers only need to import from
// `phairdj_stems` directly.
pub use paths::StemPaths;
pub use queue::{QueueJob, StemService, StemStatus};
