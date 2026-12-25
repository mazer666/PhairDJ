// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * fx_delay_line.hpp — The circular delay line of the DJ effects.
 *
 * The line is the shared building block of the echo, the flanger and every
 * other effect that reads a signal back from the past.  It lives in its own
 * header because the echo and the modulation effects both need it and
 * because neither of them may depend on the other.
 *
 * Realtime rules (AGENTS.md):
 *   - the capacity is fixed when the line is created; the line never grows
 *     and never shrinks while the audio runs;
 *   - reading and writing allocate nothing, take no lock and call no
 *     system function.
 */

#pragma once

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <vector>

namespace phairdj {

/**
 * Circular delay line with a fixed capacity.
 *
 * The capacity is fixed when the line is created; the line never grows and
 * never shrinks while audio is running.  The write position is a free-running
 * counter, so the line does not need a position of its own.
 */
class DelayLine {
public:
    DelayLine() = default;

    /** Create a line that holds `frames` samples per channel. */
    explicit DelayLine(std::size_t frames) { allocate(frames); }

    DelayLine(const DelayLine&) = delete;
    DelayLine& operator=(const DelayLine&) = delete;

    /** Size the line.  Only allowed outside the audio callback. */
    void allocate(std::size_t frames) {
        samples_.assign(frames, 0.0f);
    }

    /** Number of samples the line holds. */
    std::size_t capacity() const noexcept { return samples_.size(); }

    /** True while the line holds no samples. */
    bool empty() const noexcept { return samples_.empty(); }

    /** Write one sample at the given position. */
    void write(uint64_t position, float value) noexcept {
        samples_[static_cast<std::size_t>(position % samples_.size())] = value;
    }

    /**
     * Read the signal that lies `delay_frames` behind the write position.
     *
     * The read position is interpolated between two samples, so a delay time
     * that changes in small steps does not click.
     */
    float read(uint64_t position, float delay_frames) const noexcept {
        const double index = static_cast<double>(position) -
                             static_cast<double>(delay_frames);
        const double base = std::floor(index);
        const double fraction = index - base;
        const int64_t first = static_cast<int64_t>(base);

        const std::size_t capacity = samples_.size();
        const std::size_t lower =
            static_cast<std::size_t>(static_cast<uint64_t>(first) % capacity);
        const std::size_t upper = (lower + 1) % capacity;

        return static_cast<float>(samples_[lower] * (1.0 - fraction) +
                                  samples_[upper] * fraction);
    }

private:
    std::vector<float> samples_;
};

} // namespace phairdj
