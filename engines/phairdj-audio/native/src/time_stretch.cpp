// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * time_stretch.cpp — Real-time safe stereo time-stretcher (WSOLA).
 *
 * The implementation follows the description in `time_stretch.hpp`.  Every
 * buffer is a plain vector that is allocated once; `push()` and `process()`
 * only write into them.
 */

#include "time_stretch.hpp"

#include <algorithm>
#include <cmath>

namespace phairdj {

namespace {

/** Ratio range the engine accepts for the tempo. */
constexpr float RATIO_MIN = 0.5f;
constexpr float RATIO_MAX = 2.0f;

/** Smallest value that is treated as "no signal" in the correlation. */
constexpr double CORRELATION_EPSILON = 1e-12;

} // namespace

// ---------------------------------------------------------------------------
// Construction and configuration
// ---------------------------------------------------------------------------

TimeStretch::TimeStretch()
    : window_(GRAIN_FRAMES, 0.0f)
    , input_(static_cast<std::size_t>(INPUT_CAPACITY) * 2, 0.0f)
    , ola_(static_cast<std::size_t>(OLA_CAPACITY) * 2, 0.0f) {
    // Periodic Hann window.  Two of these at a hop of half the window
    // length sum to exactly 1.0, so the overlap-add rebuilds the signal
    // without an amplitude ripple.
    const double two_pi_over_grain = 2.0 * 3.14159265358979323846 /
                                     static_cast<double>(GRAIN_FRAMES);
    for (uint32_t i = 0; i < GRAIN_FRAMES; ++i) {
        window_[i] = static_cast<float>(
            0.5 * (1.0 - std::cos(two_pi_over_grain * static_cast<double>(i))));
    }
}

void TimeStretch::set_ratio(float ratio) noexcept {
    if (!std::isfinite(ratio)) return;
    const float clamped = std::clamp(ratio, RATIO_MIN, RATIO_MAX);
    ratio_ = clamped;
    // The analysis hop is the number of source frames one output frame
    // needs.  A ratio of 1.25 therefore reads a quarter more source than
    // it emits — the tempo changes, the windowing keeps the pitch.
    const double hop = std::round(static_cast<double>(clamped) *
                                  static_cast<double>(SYNTH_HOP));
    analysis_hop_ = static_cast<uint32_t>(std::max(1.0, hop));
}

void TimeStretch::reset() noexcept {
    // The overlap-add buffer accumulates, so it has to be cleared; the
    // source buffer does not (its positions are absolute).
    std::fill(ola_.begin(), ola_.end(), 0.0f);
    input_end_    = 0;
    discard_pos_  = 0;
    analysis_pos_ = 0;
    grain_count_  = 0;
    emit_pos_     = 0;
    prev_source_  = 0;
    has_prev_     = false;
}

// ---------------------------------------------------------------------------
// Source buffer
// ---------------------------------------------------------------------------

uint32_t TimeStretch::free_input_frames() const noexcept {
    const uint64_t used = input_end_ - discard_pos_;
    if (used >= INPUT_CAPACITY) return 0;
    return static_cast<uint32_t>(INPUT_CAPACITY - used);
}

uint64_t TimeStretch::input_target() const noexcept {
    // The first grain starts at the very beginning of the source and needs
    // exactly one grain of material.  Every later grain is searched in a
    // window around its nominal position, so the source must reach that
    // window plus one grain.
    if (grain_count_ == 0) return GRAIN_FRAMES;
    return analysis_pos_ + SEARCH_RADIUS + GRAIN_FRAMES;
}

uint32_t TimeStretch::missing_input() const noexcept {
    const uint64_t target = input_target();
    if (input_end_ >= target) return 0;
    const uint64_t missing = target - input_end_;
    return static_cast<uint32_t>(std::min<uint64_t>(missing, 0xFFFFFFFFu));
}

uint32_t TimeStretch::push(const float* frames, uint32_t frame_count) noexcept {
    if (frames == nullptr || frame_count == 0) return 0;

    const uint32_t space = free_input_frames();
    const uint32_t count = std::min(frame_count, space);
    for (uint32_t i = 0; i < count; ++i) {
        const float* src = frames + static_cast<std::size_t>(i) * 2;
        float* dst = &input_[static_cast<std::size_t>((input_end_ + i) % INPUT_CAPACITY) * 2];
        dst[0] = src[0];
        dst[1] = src[1];
    }
    input_end_ += count;
    return count;
}

// ---------------------------------------------------------------------------
// Grain placement
// ---------------------------------------------------------------------------

int32_t TimeStretch::search_offset(uint64_t nominal) const noexcept {
    if (!has_prev_) return 0;

    // The reference is the natural continuation of the previous grain: the
    // second half of its source region.  The candidate is the first half
    // of the source region of the new grain.  The offset whose candidate
    // best matches the reference keeps the overlap smooth.
    const uint64_t reference = static_cast<uint64_t>(prev_source_) + SYNTH_HOP;

    int32_t best_offset = 0;
    double best_score = -2.0;

    for (int32_t delta = -static_cast<int32_t>(SEARCH_RADIUS);
         delta <= static_cast<int32_t>(SEARCH_RADIUS); ++delta) {
        const int64_t candidate = static_cast<int64_t>(nominal) + delta;
        if (candidate < 0) continue;

        double numerator = 0.0;
        double candidate_energy = 0.0;
        double reference_energy = 0.0;

        for (uint32_t i = 0; i < SYNTH_HOP; ++i) {
            const float* c = source_frame(static_cast<uint64_t>(candidate) + i);
            const float* r = source_frame(reference + i);
            numerator        += static_cast<double>(c[0]) * r[0]
                              + static_cast<double>(c[1]) * r[1];
            candidate_energy += static_cast<double>(c[0]) * c[0]
                              + static_cast<double>(c[1]) * c[1];
            reference_energy += static_cast<double>(r[0]) * r[0]
                              + static_cast<double>(r[1]) * r[1];
        }

        const double denominator =
            std::sqrt(candidate_energy * reference_energy);
        const double score = (denominator > CORRELATION_EPSILON)
                                 ? numerator / denominator
                                 : 0.0;
        if (score > best_score) {
            best_score = score;
            best_offset = delta;
        }
    }

    return best_offset;
}

void TimeStretch::add_grain(int64_t source_start) noexcept {
    const uint64_t synthesis = grain_count_ * SYNTH_HOP;
    for (uint32_t i = 0; i < GRAIN_FRAMES; ++i) {
        const float* frame = source_frame(static_cast<uint64_t>(source_start) + i);
        const float  gain  = window_[i];
        float* target = &ola_[static_cast<std::size_t>((synthesis + i) % OLA_CAPACITY) * 2];
        target[0] += frame[0] * gain;
        target[1] += frame[1] * gain;
    }
}

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

uint32_t TimeStretch::emit(float* out, uint32_t offset, uint32_t count) noexcept {
    for (uint32_t i = 0; i < count; ++i) {
        const uint64_t index = emit_pos_ + i;
        float* source = &ola_[static_cast<std::size_t>(index % OLA_CAPACITY) * 2];
        out[(static_cast<std::size_t>(offset) + i) * 2]     = source[0];
        out[(static_cast<std::size_t>(offset) + i) * 2 + 1] = source[1];
        // The region is final; clear it so the next grain starts from zero.
        source[0] = 0.0f;
        source[1] = 0.0f;
    }
    emit_pos_ += count;
    return count;
}

uint32_t TimeStretch::process(float* out, uint32_t out_frames) noexcept {
    if (out == nullptr || out_frames == 0) return 0;

    uint32_t produced = 0;

    for (;;) {
        // Hand over the frames that are complete.
        const uint64_t complete = grain_count_ * SYNTH_HOP;
        if (emit_pos_ < complete) {
            const uint64_t available = complete - emit_pos_;
            const uint32_t count = static_cast<uint32_t>(
                std::min<uint64_t>(out_frames - produced, available));
            emit(out, produced, count);
            produced += count;
            if (produced >= out_frames) break;
        }

        // A new grain may only be placed when the output buffer has room
        // for it and the source holds enough material.
        const uint64_t pending = complete - emit_pos_;
        if (pending + SYNTH_HOP > MAX_PENDING_FRAMES) break;
        if (input_end_ < input_target()) break;

        int64_t source = static_cast<int64_t>(analysis_pos_);
        if (has_prev_) {
            source += search_offset(analysis_pos_);
        }

        add_grain(source);
        prev_source_  = source;
        has_prev_     = true;
        ++grain_count_;
        analysis_pos_ += analysis_hop_;

        // Source frames before the next grain are not needed any more: the
        // search of the next grain starts at `analysis_pos_ - SEARCH_RADIUS`
        // and the reference reaches from the previous grain onwards.
        const int64_t keep_reference = prev_source_ + static_cast<int64_t>(SYNTH_HOP);
        const int64_t keep_search = static_cast<int64_t>(analysis_pos_) -
                                    static_cast<int64_t>(SEARCH_RADIUS);
        int64_t keep = std::min(keep_reference, keep_search);
        if (keep < 0) keep = 0;
        if (static_cast<uint64_t>(keep) > discard_pos_) {
            discard_pos_ = static_cast<uint64_t>(keep);
        }
    }

    return produced;
}

} // namespace phairdj
