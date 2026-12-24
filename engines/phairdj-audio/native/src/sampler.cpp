// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * sampler.cpp — Performance sampler: implementation.
 *
 * The control thread decodes the file of a pad and publishes the decoded
 * audio through an atomic pointer.  The audio callback reads that pointer,
 * plays the sample and mixes it into the master bus.
 */

#include "sampler.hpp"

#include "decoder.hpp"
#include "engine_defaults.hpp"

#include <algorithm>
#include <cstring>

namespace phairdj {

namespace {

/** Frames read per decoder call while a sample is decoded. */
constexpr uint32_t DECODE_CHUNK_FRAMES = 4096;

} // namespace

Sampler::Sampler(uint32_t sample_rate)
    : sample_rate_(sample_rate > 0 ? sample_rate : 44100) {}

// ---------------------------------------------------------------------------
// Control thread
// ---------------------------------------------------------------------------

bool Sampler::load(int slot, const std::string& path) {
    if (slot < 0 || slot >= static_cast<int>(defaults::SAMPLER_SLOT_COUNT)) {
        return false;
    }

    // The file is decoded completely: a pad holds a short sample, and a
    // decoded sample can be played again without touching the disk.
    auto decoder = Decoder::open(path, sample_rate_);
    if (!decoder) return false;

    auto data = std::make_unique<SampleData>();
    const uint64_t expected = decoder->info().total_frames;
    data->samples.reserve(static_cast<std::size_t>(expected) * 2);

    std::vector<float> chunk(DECODE_CHUNK_FRAMES * 2);
    while (true) {
        uint32_t got = 0;
        const auto result = decoder->read_frames(chunk.data(), DECODE_CHUNK_FRAMES, got);
        if (got > 0) {
            data->samples.insert(data->samples.end(), chunk.begin(),
                                 chunk.begin() + static_cast<std::ptrdiff_t>(got) * 2);
        }
        if (result != DecodeResult::Ok || got == 0) break;
    }

    data->frames = data->samples.size() / 2;
    if (data->frames == 0) return false;

    Pad& pad = pads_[slot];
    std::lock_guard<std::mutex> lock(control_mutex_);

    const uint64_t generation = pad.generation.load(std::memory_order_relaxed) + 1;

    // The previous buffer of the pad is retired: it may still be read by a
    // block of the audio callback that is running right now.
    if (current_[slot]) {
        retired_[slot].push_back(
            RetiredSample{std::move(current_[slot]), generation - 1});
    }

    current_[slot] = std::move(data);

    // The generation grows before the pointer, so the callback that reads
    // the generation sees the buffer that belongs to it.
    pad.generation.store(generation, std::memory_order_release);
    pad.data.store(current_[slot].get(), std::memory_order_release);

    pad.position.store(0, std::memory_order_relaxed);
    pad.playing.store(false, std::memory_order_relaxed);

    collect_retired(pad, slot);
    return true;
}

bool Sampler::trigger(int slot) {
    if (slot < 0 || slot >= static_cast<int>(defaults::SAMPLER_SLOT_COUNT)) {
        return false;
    }
    Pad& pad = pads_[slot];
    if (!pad.data.load(std::memory_order_acquire)) return false;

    pad.position.store(0, std::memory_order_relaxed);
    pad.playing.store(true, std::memory_order_relaxed);
    return true;
}

void Sampler::stop(int slot) {
    if (slot < 0 || slot >= static_cast<int>(defaults::SAMPLER_SLOT_COUNT)) {
        return;
    }
    pads_[slot].playing.store(false, std::memory_order_relaxed);
}

void Sampler::set_gain(int slot, float gain) {
    if (slot < 0 || slot >= static_cast<int>(defaults::SAMPLER_SLOT_COUNT)) {
        return;
    }
    const float clamped = std::clamp(gain, defaults::SAMPLER_GAIN_MIN,
                                     defaults::SAMPLER_GAIN_MAX);
    pads_[slot].gain.store(clamped, std::memory_order_relaxed);
}

void Sampler::set_loop(int slot, bool enabled) {
    if (slot < 0 || slot >= static_cast<int>(defaults::SAMPLER_SLOT_COUNT)) {
        return;
    }
    pads_[slot].loop.store(enabled, std::memory_order_relaxed);
}

bool Sampler::is_playing(int slot) const {
    if (slot < 0 || slot >= static_cast<int>(defaults::SAMPLER_SLOT_COUNT)) {
        return false;
    }
    return pads_[slot].playing.load(std::memory_order_relaxed);
}

bool Sampler::is_loaded(int slot) const {
    if (slot < 0 || slot >= static_cast<int>(defaults::SAMPLER_SLOT_COUNT)) {
        return false;
    }
    return pads_[slot].data.load(std::memory_order_acquire) != nullptr;
}

void Sampler::collect_retired(Pad& pad, int slot) {
    const uint64_t reached = pad.callback_generation.load(std::memory_order_acquire);

    auto& list = retired_[slot];
    auto keep = list.begin();
    for (auto it = list.begin(); it != list.end(); ++it) {
        // The callback has moved past this generation: the buffer is not
        // read any more and may be freed.
        if (reached > it->generation) {
            it->data.reset();
            continue;
        }
        *keep++ = std::move(*it);
    }
    list.erase(keep, list.end());
}

// ---------------------------------------------------------------------------
// Audio callback
// ---------------------------------------------------------------------------

void Sampler::mix_into(float* out, uint32_t frames) noexcept {
    if (out == nullptr || frames == 0) return;

    for (std::size_t slot = 0; slot < pads_.size(); ++slot) {
        Pad& pad = pads_[slot];

        // The generation is read before the pointer: a buffer that belongs
        // to an older generation is never adopted.
        const uint64_t generation = pad.generation.load(std::memory_order_acquire);
        const SampleData* data = pad.data.load(std::memory_order_acquire);

        if (data != nullptr && data->frames > 0 &&
            pad.playing.load(std::memory_order_relaxed)) {
            const float gain = pad.gain.load(std::memory_order_relaxed);
            const bool loop = pad.loop.load(std::memory_order_relaxed);
            const uint64_t total = data->frames;
            uint64_t position = pad.position.load(std::memory_order_relaxed);

            for (uint32_t frame = 0; frame < frames; ++frame) {
                if (position >= total) {
                    if (!loop) {
                        // The sample is over: the pad stops here.
                        pad.playing.store(false, std::memory_order_relaxed);
                        break;
                    }
                    position = 0;
                }
                const float* pair = &data->samples[position * 2];
                out[frame * 2]     += pair[0] * gain;
                out[frame * 2 + 1] += pair[1] * gain;
                ++position;
            }
            pad.position.store(position, std::memory_order_relaxed);
        }

        // The quiesce point: the callback has finished the block with this
        // generation, so a buffer of an older generation may be freed.
        pad.callback_generation.store(generation, std::memory_order_release);
    }
}

} // namespace phairdj
