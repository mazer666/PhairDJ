// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Async job queue for stem-separation analysis.
///
/// # Design
///
/// The queue is built on top of Tokio.  Each track to be analysed is
/// represented by a job (see `job`).  The queue runs up to
/// `max_parallel_jobs` jobs concurrently; extra jobs wait in a FIFO
/// channel.
///
/// Status changes are published on an `async-broadcast` channel so that any
/// number of UI subscribers can receive live progress without polling.
///
/// # Concurrency limit
///
/// By default (`max_parallel_jobs = 0` in settings), the queue uses
/// `n_performance_cores − 1` so the audio callback always has CPU budget.
/// The user can override this in settings.
///
/// # Module split
///
/// This module owns the public service API and the scheduling policy.  The
/// worker that executes the jobs lives in `worker`, the CPU-bound analysis
/// in `analysis`, the job descriptions in `job` and the status vocabulary
/// in `status`.
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

use async_broadcast::{broadcast, Receiver, Sender};
use phairdj_core::{types::TrackId, Error, Result};
use tokio::sync::Semaphore;
use tracing::{debug, info};

use crate::job::StemJob;
use crate::paths::{stem_cache_root, stem_paths_for, StemPaths};
use crate::worker::run_worker;

// The public types are re-exported here so that the historical paths
// `phairdj_stems::queue::StemStatus` and `phairdj_stems::queue::QueueJob`
// keep working after the split.
pub use crate::job::QueueJob;
pub use crate::status::StemStatus;

// ---------------------------------------------------------------------------
// StemService
// ---------------------------------------------------------------------------

/// Entry point for all stem-separation operations.
///
/// Construct one instance at app start and share it via `Arc`.  The service
/// owns the job queue, the broadcast channel, and the semaphore that limits
/// concurrency.
pub struct StemService {
    /// Shared mutable state.
    inner: Arc<ServiceInner>,
}

/// The mutable internals behind an `Arc`, protected by a `Mutex`.
pub(crate) struct ServiceInner {
    /// Broadcast channel sender — cloned for each new subscriber.
    pub(crate) status_tx: Sender<(TrackId, StemStatus)>,
    /// Track IDs currently pending or running (to enforce idempotency).
    pub(crate) active_tracks: Mutex<HashSet<TrackId>>,
    /// Channel for submitting new jobs to the worker task.
    job_tx: tokio::sync::mpsc::UnboundedSender<StemJob>,
    /// Semaphore to cap the number of running analysis jobs.
    pub(crate) semaphore: Arc<Semaphore>,
    /// Absolute path to the stem cache root directory.
    pub(crate) cache_root: PathBuf,
    /// Absolute path to the model file of the separation.
    ///
    /// The path is read once, when the service is built.  The worker
    /// checks the model there before every separation and never
    /// downloads it.
    pub(crate) model_path: PathBuf,
    /// Sentinel receiver to keep the broadcast channel alive even when no
    /// external subscribers are listening.
    _sentinel_rx: Receiver<(TrackId, StemStatus)>,
}

impl StemService {
    /// Create a new `StemService` and start the background worker.
    ///
    /// `max_parallel_jobs`: maximum concurrent analysis jobs.
    /// Pass `0` to use `num_cpus::get_physical() - 1` (leaving one core
    /// free for audio playback).
    pub async fn new(max_parallel_jobs: Option<usize>) -> Result<Self> {
        let concurrency = compute_concurrency(max_parallel_jobs);
        info!(concurrency, "StemService starting");

        // Set up the broadcast channel for status events.
        // Capacity of 64: if a subscriber falls behind it gets the most
        // recent events and drops stale ones.
        let (status_tx, _status_rx) = broadcast::<(TrackId, StemStatus)>(64);

        // Unbounded channel so enqueue() never blocks the caller.
        let (job_tx, job_rx) = tokio::sync::mpsc::unbounded_channel::<StemJob>();

        let cache_root = stem_cache_root()?;
        let model_path = crate::paths::model_path()?;

        let inner = Arc::new(ServiceInner {
            status_tx: status_tx.clone(),
            _sentinel_rx: _status_rx,
            active_tracks: Mutex::new(HashSet::new()),
            job_tx,
            semaphore: Arc::new(Semaphore::new(concurrency)),
            cache_root,
            model_path,
        });

        // Spawn the long-lived background task that drains the job channel.
        let inner_clone = Arc::clone(&inner);
        tokio::spawn(async move {
            run_worker(inner_clone, job_rx).await;
        });

        Ok(Self { inner })
    }

    /// Create a new `StemService` with an explicit model path.
    ///
    /// The function exists for the tests: a test needs a model path
    /// that is not the path of the user, so that it can prove that a
    /// separation without a model stops instead of downloading one.
    pub async fn with_model_path(
        max_parallel_jobs: Option<usize>,
        model_path: PathBuf,
    ) -> Result<Self> {
        let concurrency = compute_concurrency(max_parallel_jobs);
        info!(concurrency, "StemService starting");

        let (status_tx, _status_rx) = broadcast::<(TrackId, StemStatus)>(64);
        let (job_tx, job_rx) = tokio::sync::mpsc::unbounded_channel::<StemJob>();

        let cache_root = stem_cache_root()?;

        let inner = Arc::new(ServiceInner {
            status_tx: status_tx.clone(),
            _sentinel_rx: _status_rx,
            active_tracks: Mutex::new(HashSet::new()),
            job_tx,
            semaphore: Arc::new(Semaphore::new(concurrency)),
            cache_root,
            model_path,
        });

        let inner_clone = Arc::clone(&inner);
        tokio::spawn(async move {
            run_worker(inner_clone, job_rx).await;
        });

        Ok(Self { inner })
    }

    /// Submit a track for stem analysis.
    ///
    /// **Idempotent:** if the track is already pending, running, or cached,
    /// this is a no-op (no duplicate job is created).
    ///
    /// If stems are already cached, a `StemStatus::Cached` event is emitted
    /// immediately without queuing a new job.
    pub async fn enqueue(&self, track_id: TrackId, source_path: PathBuf) -> Result<()> {
        // Fast path: stems already on disk.
        let existing = stem_paths_for(&self.inner.cache_root, track_id);
        if existing.all_exist() {
            debug!(?track_id, "stems already cached — skipping enqueue");
            let _ = self
                .inner
                .status_tx
                .broadcast((track_id, StemStatus::Cached { paths: existing }))
                .await;
            return Ok(());
        }

        // Guard against duplicate jobs.
        {
            let mut active = self.inner.active_tracks.lock().unwrap();
            if active.contains(&track_id) {
                debug!(?track_id, "track already in queue — idempotent enqueue");
                return Ok(());
            }
            active.insert(track_id);
        }

        // Notify subscribers that the job is waiting.
        let _ = self
            .inner
            .status_tx
            .broadcast((track_id, StemStatus::Pending))
            .await;

        // Send to the worker.
        self.inner
            .job_tx
            .send(StemJob {
                track_id,
                source_path,
            })
            .map_err(|_| Error::other("stem job channel closed unexpectedly"))?;

        Ok(())
    }

    /// Cancel a pending or running job for `track_id`.
    ///
    /// If the track is already cached or was never queued, this is a no-op.
    /// Running jobs may complete before cancellation takes effect.
    pub async fn cancel(&self, track_id: TrackId) -> Result<()> {
        let mut active = self.inner.active_tracks.lock().unwrap();
        if active.remove(&track_id) {
            debug!(?track_id, "stem job cancelled");
            // The worker checks active_tracks before processing — the job
            // will be silently dropped when it is dequeued.
        }
        Ok(())
    }

    /// Subscribe to status updates.
    ///
    /// Returns a receiver that yields `(TrackId, StemStatus)` pairs every
    /// time any track's status changes.  Multiple subscribers are supported.
    ///
    /// The receiver is inactive (not yet receiving) until you `.await` on it
    /// in a loop.
    pub fn subscribe(&self) -> Receiver<(TrackId, StemStatus)> {
        self.inner.status_tx.new_receiver()
    }

    /// Wait synchronously (async) until `track_id` is cached or fails.
    ///
    /// Useful in tests and CLI tools.  Not recommended for the UI — use
    /// `subscribe()` instead.
    pub async fn wait(&self, track_id: TrackId) -> Result<StemPaths> {
        let mut rx = self.subscribe();

        // 1. Check if already cached on disk.
        let paths = stem_paths_for(&self.inner.cache_root, track_id);
        if paths.all_exist() {
            return Ok(paths);
        }

        // 2. Check if the track is actually in the queue.
        // If it's not active and not on disk (checked above), it must have
        // already failed (or was never enqueued).
        {
            let active = self.inner.active_tracks.lock().unwrap();
            if !active.contains(&track_id) {
                return Err(Error::other("Analysis failed or was never started"));
            }
        }

        loop {
            match rx.recv().await {
                Ok((tid, StemStatus::Cached { paths })) if tid == track_id => {
                    return Ok(paths);
                }
                Ok((tid, StemStatus::Failed { reason })) if tid == track_id => {
                    return Err(Error::other(reason));
                }
                Ok(_) => {
                    // Different track or non-terminal status — keep waiting.
                }
                Err(async_broadcast::RecvError::Closed) => {
                    return Err(Error::other("status channel closed"));
                }
                Err(async_broadcast::RecvError::Overflowed(_)) => {
                    // We missed some events; check disk again.
                    if paths.all_exist() {
                        return Ok(paths);
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Synchronous API — used by the non-async application start-up path.
    // -----------------------------------------------------------------------

    /// Create a `StemService` synchronously without requiring a Tokio
    /// runtime at the call site.
    ///
    /// The background worker is spawned on `tokio::runtime::Handle::current()`
    /// which is available during application start-up.
    ///
    /// `settings` is used for `max_parallel_jobs`.
    /// `cache_root` is the directory where stems are persisted.
    pub fn start(settings: phairdj_core::StemsSettings, cache_root: PathBuf) -> Self {
        let concurrency = compute_concurrency(if settings.max_parallel_jobs == 0 {
            None
        } else {
            Some(settings.max_parallel_jobs as usize)
        });
        info!(concurrency, "StemService starting (sync)");

        let (status_tx, _status_rx) = broadcast::<(TrackId, StemStatus)>(64);

        let (job_tx, job_rx) = tokio::sync::mpsc::unbounded_channel::<StemJob>();

        let inner = Arc::new(ServiceInner {
            status_tx,
            _sentinel_rx: _status_rx,
            active_tracks: Mutex::new(HashSet::new()),
            job_tx,
            semaphore: Arc::new(Semaphore::new(concurrency)),
            cache_root,
            model_path: crate::paths::model_path().unwrap_or_else(|_| PathBuf::from("model")),
        });

        let inner_clone = Arc::clone(&inner);
        tokio::spawn(async move {
            run_worker(inner_clone, job_rx).await;
        });

        Self { inner }
    }

    /// Submit a job synchronously.
    ///
    /// This is a non-blocking send on the internal unbounded channel.
    /// If stems are already cached for this track, this is a no-op.
    pub fn submit(&self, job: QueueJob) -> Result<()> {
        // Fast path: already cached.
        let existing = stem_paths_for(&self.inner.cache_root, job.track);
        if existing.all_exist() {
            debug!(?job.track, "stems already cached — skipping submit");
            return Ok(());
        }

        // Guard against duplicates and register for the worker.
        {
            let mut active = self.inner.active_tracks.lock().unwrap();
            if active.contains(&job.track) {
                return Ok(());
            }
            active.insert(job.track);
        }

        self.inner
            .job_tx
            .send(StemJob {
                track_id: job.track,
                source_path: job.path,
            })
            .map_err(|_| Error::other("stem job channel closed"))?;

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Concurrency calculation
// ---------------------------------------------------------------------------

/// Compute the effective number of parallel analysis jobs.
///
/// `0` in settings means "n_performance_cores − 1, minimum 1".
fn compute_concurrency(setting: Option<usize>) -> usize {
    match setting {
        Some(n) if n > 0 => n,
        _ => {
            // Leave at least one core free for the audio callback.
            num_cpus::get_physical().saturating_sub(1).max(1)
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Create a short WAV file for testing.
    fn create_test_wav(path: &std::path::Path) {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).expect("create WAV");
        // 15.8 seconds of silence (700000 * 2 channels = 1400000 samples)
        for _ in 0..1_400_000 {
            writer.write_sample(0i16).expect("write sample");
        }
        writer.finalize().expect("finalize WAV");
    }

    #[tokio::test]
    async fn a_separation_without_the_model_stops_instead_of_downloading_it() {
        let tmp = tempfile::tempdir().expect("tmpdir");
        let wav_path = tmp.path().join("test.wav");
        create_test_wav(&wav_path);

        // The model of this service is a file that is not there: the
        // service has to stop with an error and must not fetch
        // anything (STEM-002 criterion 4, SEC-002).
        let model_path = tmp.path().join("models").join("htdemucs.onnx");
        let service = StemService::with_model_path(Some(1), model_path.clone())
            .await
            .expect("StemService::with_model_path");

        let track = TrackId::new();
        service.enqueue(track, wav_path).await.expect("enqueue");

        let result = tokio::time::timeout(std::time::Duration::from_secs(30), service.wait(track))
            .await
            .unwrap_or_else(|_| Err(Error::other("Timed out waiting for stem analysis in test")));

        let message = match result {
            Ok(_) => panic!("the separation must not run without the model"),
            Err(error) => error.to_string(),
        };

        assert!(
            message.contains("model"),
            "the error names the model: {message}"
        );
        assert!(
            message.contains("Download"),
            "the error tells the user where the model comes from: {message}"
        );
        assert!(
            !model_path.exists(),
            "the separation did not download the model: {:?}",
            model_path
        );
        assert!(
            !model_path.with_file_name("htdemucs.onnx.part").exists(),
            "the separation did not leave a temporary file behind"
        );
    }

    #[tokio::test]
    async fn enqueue_is_idempotent_for_cached_tracks() {
        let tmp = tempfile::tempdir().expect("tmpdir");
        let wav_path = tmp.path().join("test.wav");
        create_test_wav(&wav_path);

        let service = StemService::new(Some(1)).await.expect("StemService::new");
        let track = TrackId::new();
        let cached = stem_paths_for(&service.inner.cache_root, track);
        std::fs::create_dir_all(cached.vocals.parent().expect("stems dir"))
            .expect("create stems dir");
        std::fs::write(&cached.vocals, []).expect("vocals");
        std::fs::write(&cached.drums, []).expect("drums");
        std::fs::write(&cached.bass, []).expect("bass");
        std::fs::write(&cached.other, []).expect("other");

        // Cached tracks should skip queueing entirely and remain idempotent.
        service
            .enqueue(track, wav_path.clone())
            .await
            .expect("enqueue 1");
        service.enqueue(track, wav_path).await.expect("enqueue 2");
        assert!(cached.all_exist(), "cached files should remain available");
    }

    #[tokio::test]
    async fn cancel_removes_a_queued_track_from_the_active_set() {
        let tmp = tempfile::tempdir().expect("tmpdir");
        let wav_path = tmp.path().join("test.wav");
        create_test_wav(&wav_path);

        let service = StemService::new(Some(1)).await.expect("StemService::new");
        let track = TrackId::new();
        service.enqueue(track, wav_path).await.expect("enqueue");

        service.cancel(track).await.expect("cancel");
        assert!(
            !service.inner.active_tracks.lock().unwrap().contains(&track),
            "cancelled track must not stay in the active set"
        );

        // Cancelling an unknown track is a no-op and must not fail.
        service
            .cancel(TrackId::new())
            .await
            .expect("cancel unknown");
    }

    #[tokio::test]
    async fn wait_reports_an_error_for_a_track_that_was_never_queued() {
        let service = StemService::new(Some(1)).await.expect("StemService::new");
        let err = service
            .wait(TrackId::new())
            .await
            .expect_err("wait must fail for an unknown track");
        assert!(
            err.to_string().contains("never started"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn submit_accepts_a_job_and_registers_the_track() {
        let tmp = tempfile::tempdir().expect("tmpdir");
        let service = StemService::start(
            phairdj_core::StemsSettings::default(),
            tmp.path().join("stems"),
        );
        let track = TrackId::new();
        service
            .submit(QueueJob {
                track,
                path: tmp.path().join("track.wav"),
            })
            .expect("submit");
        assert!(
            service.inner.active_tracks.lock().unwrap().contains(&track),
            "submitted track must be registered as active"
        );
    }

    #[test]
    fn compute_concurrency_with_zero_uses_cores() {
        // Must be at least 1 even on single-core machines.
        assert!(compute_concurrency(None) >= 1);
    }

    #[test]
    fn compute_concurrency_respects_explicit_value() {
        assert_eq!(compute_concurrency(Some(3)), 3);
    }
}
