// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// CPU-bound part of the stem-separation pipeline.
///
/// # Design
///
/// The functions in this module do the expensive work: decode the source
/// file, split it into overlapping windows, run inference on every window,
/// stitch the windows back together and write the four stem files.
///
/// They contain no scheduling logic and no async code on purpose — the
/// queue runs them on a blocking thread so the async executor is never
/// starved by the CPU load.
use phairdj_core::{types::TrackId, Error, Result};
use tracing::debug;

use crate::backend::{select_backend, InferenceRequest, PcmBuffer};
use crate::paths::{stem_paths_for, StemPaths};
use crate::stitch::{write_stems_to_disk, Stitcher};

/// The actual CPU-bound work: load PCM, segment, infer, stitch, write.
///
/// This runs on a blocking OS thread (via `spawn_blocking`), so blocking
/// I/O and long computations are safe here.
pub(crate) fn run_analysis<F>(
    track_id: TrackId,
    source_path: &std::path::Path,
    cache_root: &std::path::Path,
    mut on_progress: F,
) -> Result<StemPaths>
where
    F: FnMut(f32),
{
    // --- 1. Select inference backend (MLX or ONNX) -----------------------
    //
    // MLX is only eligible when the `mlx` Cargo feature is enabled and the
    // build targets Apple Silicon.  Otherwise the ONNX backend is used.
    let backend = select_backend();
    debug!(
        backend = backend.name(),
        mlx_compiled_in = crate::mlx::MLX_COMPILED_IN,
        ?track_id,
        "selected inference backend"
    );

    // --- 2. Load PCM from disk -------------------------------------------
    // Uses symphonia to decode the real audio file into memory.
    let audio = load_pcm(source_path)?;
    let channels = audio.channels;
    let sample_rate = audio.sample_rate;
    let total_frames = audio.frame_count();

    // --- 3. Segment into overlapping windows -----------------------------
    //
    // Segment size: match the ONNX model's expected window (approx 7.8 s).
    // The smank model expects exactly 343980 frames.
    let segment_frames = 343_980usize;
    let overlap_frames = sample_rate as usize; // 1 s overlap
    let step_frames = segment_frames - overlap_frames;

    let mut stitcher = Stitcher::new(channels, sample_rate, overlap_frames);
    let mut offset = 0usize;
    let mut segment_count = 0usize;

    // Estimate total segments for progress reporting.
    let total_segments = total_frames.div_ceil(step_frames);

    while offset < total_frames {
        let end = (offset + segment_frames).min(total_frames);
        let s_start = offset * channels as usize;
        let s_end = end * channels as usize;
        let actual_frames = end - offset;
        let mut samples = audio.samples[s_start..s_end].to_vec();
        if samples.len() < segment_frames * channels as usize {
            samples.resize(segment_frames * channels as usize, 0.0);
        }

        let segment_buf = PcmBuffer {
            samples,
            channels,
            sample_rate,
        };

        let result = backend.infer(InferenceRequest { audio: segment_buf })?;
        let mut stems = result.stems;

        // Trim padding from the results if the segment was padded.
        if actual_frames < segment_frames {
            for stem in stems.iter_mut() {
                stem.samples.truncate(actual_frames * channels as usize);
            }
        }

        stitcher.add_segment(stems);

        offset += step_frames;
        segment_count += 1;

        let progress = (segment_count as f32 / total_segments as f32).min(1.0);
        on_progress(progress);

        debug!(
            ?track_id,
            segment = segment_count,
            progress,
            "segment processed"
        );
    }

    // --- 4. Stitch and write to disk -------------------------------------
    let stems = stitcher.finalise();
    let stem_paths = stem_paths_for(cache_root, track_id);
    write_stems_to_disk(stems, &stem_paths)?;

    Ok(stem_paths)
}

/// Load the actual audio file into memory using Symphonia.
fn load_pcm(path: &std::path::Path) -> Result<PcmBuffer> {
    let file = std::fs::File::open(path)
        .map_err(|e| Error::other(format!("Failed to open file: {}", e)))?;
    let mss = symphonia::core::io::MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = symphonia::core::probe::Hint::new();
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        hint.with_extension(ext);
    }

    let meta_opts: symphonia::core::meta::MetadataOptions = Default::default();
    let fmt_opts: symphonia::core::formats::FormatOptions = Default::default();

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &fmt_opts, &meta_opts)
        .map_err(|e| Error::other(format!("Failed to probe format: {}", e)))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| Error::other("No default track"))?;

    let dec_opts: symphonia::core::codecs::DecoderOptions = Default::default();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &dec_opts)
        .map_err(|e| Error::other(format!("Failed to create decoder: {}", e)))?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(2);

    let mut all_samples = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(symphonia::core::errors::Error::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(symphonia::core::errors::Error::IoError(err)) => {
                if err.kind() == std::io::ErrorKind::UnexpectedEof {
                    break;
                }
                return Err(Error::other(format!("IO Error: {}", err)));
            }
            Err(_) => break, // EOF or other error
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let mut sample_buf = symphonia::core::audio::SampleBuffer::<f32>::new(
                    decoded.capacity() as u64,
                    *decoded.spec(),
                );
                sample_buf.copy_interleaved_ref(decoded);
                all_samples.extend_from_slice(sample_buf.samples());
            }
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    Ok(PcmBuffer {
        samples: all_samples,
        channels,
        sample_rate,
    })
}
