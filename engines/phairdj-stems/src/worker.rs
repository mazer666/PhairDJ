// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Background worker of the stem-separation queue.
///
/// # Design
///
/// The worker owns one long-lived Tokio task that drains the job channel.
/// Every job is executed in its own task so that a slow analysis never
/// blocks the queue; the number of concurrently running jobs is limited by
/// a semaphore (see `queue::compute_concurrency`).
use std::sync::Arc;

use phairdj_core::{types::TrackId, Result};
use tracing::{debug, error, info, warn};

use crate::analysis::run_analysis;
use crate::job::StemJob;
use crate::queue::ServiceInner;
use crate::status::StemStatus;

/// Long-lived task that processes jobs from the queue.
///
/// Runs until the `job_rx` channel is closed (i.e. the `StemService` is
/// dropped).
pub(crate) async fn run_worker(
    inner: Arc<ServiceInner>,
    mut job_rx: tokio::sync::mpsc::UnboundedReceiver<StemJob>,
) {
    while let Some(job) = job_rx.recv().await {
        let inner_clone = Arc::clone(&inner);

        // Acquire a permit before spawning so we respect the concurrency limit.
        // `clone_owned` returns a future that waits for a free slot.
        let permit = Arc::clone(&inner.semaphore)
            .acquire_owned()
            .await
            .expect("semaphore never closes");

        tokio::spawn(async move {
            // Permit is held for the duration of the job and released on drop.
            process_job(inner_clone, job).await;
            drop(permit);
        });
    }
    info!("StemService worker exiting — channel closed");
}

/// Process a single analysis job end-to-end.
async fn process_job(inner: Arc<ServiceInner>, job: StemJob) {
    let track_id = job.track_id;

    if let Err(e) = process_job_inner(Arc::clone(&inner), job).await {
        error!(?track_id, error = %e, "job processing failed");
    }

    // Always remove from active set.
    inner.active_tracks.lock().unwrap().remove(&track_id);
}

/// Run one job: model check, download, analysis, status publication.
///
/// The inference backend itself is chosen inside `analysis::run_analysis`:
/// MLX when the optional `mlx` feature is active on Apple Silicon,
/// ONNX Runtime everywhere else.  The ONNX path is fully functional in
/// every build, so a build without the `mlx` feature still separates
/// stems end to end.
async fn process_job_inner(inner: Arc<ServiceInner>, job: StemJob) -> Result<()> {
    let track_id = job.track_id;
    // Check whether the job was cancelled between enqueue and now.
    {
        let active = inner.active_tracks.lock().unwrap();
        if !active.contains(&track_id) {
            debug!(?track_id, "job was cancelled before processing — skipping");
            return Ok(());
        }
    }

    info!(?track_id, source = ?job.source_path, "starting stem analysis");

    // --- 1. Ensure AI model is installed ---------------------------------
    let model_path = match crate::paths::model_path() {
        Ok(p) => p,
        Err(e) => {
            error!(?track_id, error = %e, "cannot determine model path");
            publish(
                &inner,
                track_id,
                StemStatus::Failed {
                    reason: e.to_string(),
                },
            )
            .await;
            return Err(e);
        }
    };

    if !crate::model_download::is_model_installed(&model_path) {
        info!(?track_id, "AI model missing — triggering download");
        publish(
            &inner,
            track_id,
            StemStatus::ModelDownloading { progress: 0.0 },
        )
        .await;

        let inner_for_dl = Arc::clone(&inner);
        let dl_result = crate::model_download::download_model(&model_path, |progress| {
            let inner_for_dl = Arc::clone(&inner_for_dl);
            tokio::spawn(async move {
                publish(
                    &inner_for_dl,
                    track_id,
                    StemStatus::ModelDownloading { progress },
                )
                .await;
            });
        })
        .await;

        if let Err(e) = dl_result {
            error!(?track_id, error = %e, "AI model download failed");
            publish(
                &inner,
                track_id,
                StemStatus::Failed {
                    reason: format!("Model download failed: {}", e),
                },
            )
            .await;
            return Err(e);
        }
    }

    // Notify: running at 0 %.
    publish(&inner, track_id, StemStatus::Running { progress: 0.0 }).await;

    // All heavy work happens in a blocking thread so the async executor
    // is not starved.
    let cache_root = inner.cache_root.clone();
    let inner_for_callback = Arc::clone(&inner);
    let handle = tokio::runtime::Handle::current();

    let result = tokio::task::spawn_blocking(move || {
        run_analysis(track_id, &job.source_path, &cache_root, |progress| {
            // Forward progress to the async broadcaster.
            let inner_for_callback = Arc::clone(&inner_for_callback);
            handle.spawn(async move {
                publish(
                    &inner_for_callback,
                    track_id,
                    StemStatus::Running { progress },
                )
                .await;
            });
        })
    })
    .await;

    match result {
        Ok(Ok(paths)) => {
            info!(?track_id, "stem analysis complete");
            publish(&inner, track_id, StemStatus::Cached { paths }).await;
        }
        Ok(Err(e)) => {
            error!(?track_id, error = %e, "stem analysis failed");
            publish(
                &inner,
                track_id,
                StemStatus::Failed {
                    reason: e.to_string(),
                },
            )
            .await;
        }
        Err(join_err) => {
            error!(?track_id, error = %join_err, "stem analysis task panicked");
            publish(
                &inner,
                track_id,
                StemStatus::Failed {
                    reason: join_err.to_string(),
                },
            )
            .await;
        }
    }

    Ok(())
}

/// Broadcast a status event, ignoring errors if no subscribers are active.
pub(crate) async fn publish(inner: &ServiceInner, track_id: TrackId, status: StemStatus) {
    if let Err(e) = inner.status_tx.broadcast((track_id, status)).await {
        // Only warn — no subscribers is a normal state during tests.
        warn!("status broadcast failed: {e}");
    }
}
