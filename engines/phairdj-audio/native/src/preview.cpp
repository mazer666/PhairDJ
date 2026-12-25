// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * preview.cpp — Library preview: implementation.
 *
 * The control thread decodes the beginning of the file and publishes the
 * decoded audio through an atomic pointer.  The audio callback reads that
 * pointer, plays the preview and mixes it into the cue bus.
 */

#include "preview.hpp"

#include "decoder.hpp"
#include "engine_defaults.hpp"

#include <algorithm>
#include <cstddef>

namespace phairdj {

namespace {

/** Frames read per decoder call while a preview is decoded. */
constexpr uint32_t DECODE_CHUNK_FRAMES = 4096;

} // namespace

PreviewPlayer::PreviewPlayer(uint32_t sample_rate)
    : sample_rate(sample_rate > 0 ? sample_rate : 44100) {}

// ---------------------------------------------------------------------------
// Control thread
// ---------------------------------------------------------------------------

bool PreviewPlayer::start(const std::string& path) {
    auto decoder = Decoder::open(path, sample_rate);
    if (!decoder) return false;

    // Only the beginning of the track is decoded: a preview is an audition,
    // and a whole track would cost far more memory than the audition needs.
    const uint64_t max_frames =
        static_cast<uint64_t>(defaults::PREVIEW_MAX_SECONDS *
                              static_cast<float>(sample_rate));

    auto buffer = std::make_unique<PreviewData>();
    std::vector<float> chunk(DECODE_CHUNK_FRAMES * 2);
    uint64_t frames = 0;

    while (frames < max_frames) {
        const uint32_t wanted = static_cast<uint32_t>(
            std::min<uint64_t>(DECODE_CHUNK_FRAMES, max_frames - frames));

        uint32_t got = 0;
        const auto result = decoder->read_frames(chunk.data(), wanted, got);
        if (got > 0) {
            buffer->samples.insert(buffer->samples.end(), chunk.begin(),
                                   chunk.begin() + static_cast<std::ptrdiff_t>(got) * 2);
            frames += got;
        }
        if (result != DecodeResult::Ok || got == 0) break;
    }

    buffer->frames = buffer->samples.size() / 2;
    if (buffer->frames == 0) return false;

    std::lock_guard<std::mutex> lock(control_mutex);

    const uint64_t new_generation = generation.load(std::memory_order_relaxed) + 1;

    // The previous buffer is retired: it may still be read by a block of the
    // audio callback that is running right now.
    if (current) {
        retired.push_back(RetiredPreview{std::move(current), new_generation - 1});
    }

    current = std::move(buffer);

    // The generation grows before the pointer, so the callback that reads
    // the generation sees the buffer that belongs to it.
    generation.store(new_generation, std::memory_order_release);
    data.store(current.get(), std::memory_order_release);

    position.store(0, std::memory_order_relaxed);
    playing.store(true, std::memory_order_relaxed);

    collect_retired();
    return true;
}

void PreviewPlayer::stop() {
    playing.store(false, std::memory_order_relaxed);
    position.store(0, std::memory_order_relaxed);
}

bool PreviewPlayer::is_previewing() const {
    return playing.load(std::memory_order_relaxed);
}

void PreviewPlayer::collect_retired() {
    const uint64_t reached = callback_generation.load(std::memory_order_acquire);

    auto keep = retired.begin();
    for (auto it = retired.begin(); it != retired.end(); ++it) {
        // The callback has moved past this generation: the buffer is not
        // read any more and may be freed.
        if (reached > it->generation) {
            it->data.reset();
            continue;
        }
        *keep++ = std::move(*it);
    }
    retired.erase(keep, retired.end());
}

// ---------------------------------------------------------------------------
// Audio callback
// ---------------------------------------------------------------------------

void PreviewPlayer::mix_into(float* out, uint32_t frames) noexcept {
    if (out == nullptr || frames == 0) return;

    // The generation is read before the pointer: a buffer that belongs to an
    // older generation is never adopted.
    const uint64_t current_generation = generation.load(std::memory_order_acquire);
    const PreviewData* preview = data.load(std::memory_order_acquire);

    if (preview != nullptr && preview->frames > 0 &&
        playing.load(std::memory_order_relaxed)) {
        const uint64_t total = preview->frames;
        uint64_t pos = position.load(std::memory_order_relaxed);

        for (uint32_t frame = 0; frame < frames; ++frame) {
            if (pos >= total) {
                // The preview is over: the cue bus falls silent here.
                playing.store(false, std::memory_order_relaxed);
                break;
            }
            const float* pair = &preview->samples[pos * 2];
            out[frame * 2]     += pair[0];
            out[frame * 2 + 1] += pair[1];
            ++pos;
        }
        position.store(pos, std::memory_order_relaxed);
    }

    // The quiesce point: the callback has finished the block with this
    // generation, so a buffer of an older generation may be freed.
    callback_generation.store(current_generation, std::memory_order_release);
}

} // namespace phairdj
