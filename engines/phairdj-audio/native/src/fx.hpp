// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * fx.hpp — Per-deck DJ effects: stereo echo/delay and Schroeder reverb.
 *
 * Two effects sit behind the equaliser and the channel filter of a deck:
 *
 *   - a stereo echo: a delay line per channel with a feedback path, and
 *   - a Schroeder reverb: eight comb filters and four all-pass filters per
 *     channel, in the spirit of Freeverb.
 *
 * Realtime rules (AGENTS.md):
 *   - every buffer is allocated outside `process()`: the echo lines in the
 *     constructor, the reverb lines in `configure()`;
 *   - `process()` never allocates, never locks and never calls the system;
 *   - every continuous parameter is smoothed, so no change clicks.
 *
 * The wet mix of an effect is the amount of the effect that is added to the
 * dry signal.  A wet mix of 0.0 leaves the signal untouched.
 */

#pragma once

#include "dsp.hpp"
#include "engine_defaults.hpp"

#include <algorithm>
#include <atomic>
#include <cstdint>
#include <vector>

namespace phairdj {

/** Number of comb filters per channel of the reverb network. */
inline constexpr int REVERB_COMB_COUNT = 8;

/** Number of all-pass filters per channel of the reverb network. */
inline constexpr int REVERB_ALLPASS_COUNT = 4;

/** Comb filter lengths of the reverb network, tuned at 44.1 kHz. */
inline constexpr int REVERB_COMB_LENGTHS[REVERB_COMB_COUNT] = {
    1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617,
};

/** All-pass filter lengths of the reverb network, tuned at 44.1 kHz. */
inline constexpr int REVERB_ALLPASS_LENGTHS[REVERB_ALLPASS_COUNT] = {556, 441, 341, 225};

/**
 * Extra delay of the right channel, in frames at 44.1 kHz.
 *
 * The offset widens the stereo image of the reverb.
 */
inline constexpr int REVERB_STEREO_SPREAD = 23;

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

/**
 * Comb filter with a damping in its feedback path.
 *
 * The filter is the classic Schroeder comb: the output is fed back with the
 * gain `feedback` after a one-pole low-pass, which darkens the tail.
 */
class CombFilter {
public:
    /** Size the filter.  Only allowed outside the audio callback. */
    void allocate(std::size_t frames) {
        buffer_.assign(frames, 0.0f);
        length_ = frames;
        position_ = 0;
        store_ = 0.0f;
    }

    /** Feedback of the comb (0.0 … 0.95). */
    void set_feedback(float feedback) noexcept { feedback_ = feedback; }

    /** Feedback of the comb. */
    float feedback() const noexcept { return feedback_; }

    /** Clear the stored energy of the filter. */
    void clear() noexcept {
        std::fill(buffer_.begin(), buffer_.end(), 0.0f);
        position_ = 0;
        store_ = 0.0f;
    }

    /** Process one sample and return the tapped output. */
    float process(float input) noexcept {
        const float output = buffer_[position_];

        // One-pole damping: the feedback path loses its high frequencies.
        store_ = output * (1.0f - kDamping) + store_ * kDamping;
        buffer_[position_] = input + store_ * feedback_;

        position_ = (position_ + 1) % length_;
        return output;
    }

private:
    /** Damping of the feedback path (0 = dry, 1 = fully damped). */
    static constexpr float kDamping = 0.4f;

    std::vector<float> buffer_;
    std::size_t length_{0};
    std::size_t position_{0};
    float feedback_{0.7f};
    float store_{0.0f};
};

/**
 * All-pass filter of the Schroeder network.
 *
 * The filter keeps the magnitude of the signal and spreads it in time; it
 * gives the reverb its density.
 */
class AllpassFilter {
public:
    /** Size the filter.  Only allowed outside the audio callback. */
    void allocate(std::size_t frames) {
        buffer_.assign(frames, 0.0f);
        length_ = frames;
        position_ = 0;
    }

    /** Feedback of the all-pass filter. */
    void set_feedback(float feedback) noexcept { feedback_ = feedback; }

    /** Clear the stored energy of the filter. */
    void clear() noexcept {
        std::fill(buffer_.begin(), buffer_.end(), 0.0f);
        position_ = 0;
    }

    /** Process one sample and return the filtered output. */
    float process(float input) noexcept {
        const float buffered = buffer_[position_];
        const float output = buffered - input;
        buffer_[position_] = input + buffered * feedback_;
        position_ = (position_ + 1) % length_;
        return output;
    }

private:
    std::vector<float> buffer_;
    std::size_t length_{0};
    std::size_t position_{0};
    float feedback_{0.5f};
};

/**
 * One channel of the Schroeder reverb.
 *
 * Eight comb filters in parallel feed four all-pass filters in series, the
 * layout of the classic Freeverb network.  The comb lengths and the
 * all-pass lengths scale with the sample rate, so the room keeps its
 * character at every rate.
 */
class ReverbNetwork {
public:
    /**
     * Size the network for a sample rate and a channel.
     *
     * The right channel (channel 1) receives the stereo spread, so the two
     * channels are not identical.
     */
    void configure(double sample_rate, int channel) {
        const double scale = sample_rate / kTuningRate;
        const int spread = (channel == 1) ? REVERB_STEREO_SPREAD : 0;

        for (int i = 0; i < REVERB_COMB_COUNT; ++i) {
            const std::size_t length = static_cast<std::size_t>(
                static_cast<double>(REVERB_COMB_LENGTHS[i]) * scale) + spread;
            combs_[i].allocate(length);
        }
        for (int i = 0; i < REVERB_ALLPASS_COUNT; ++i) {
            const std::size_t length = static_cast<std::size_t>(
                static_cast<double>(REVERB_ALLPASS_LENGTHS[i]) * scale) + spread;
            allpasses_[i].allocate(length);
        }
    }

    /** Feedback of the comb filters (the decay of the room). */
    void set_feedback(float feedback) noexcept {
        feedback_ = feedback;
        for (auto& comb : combs_) comb.set_feedback(feedback);
    }

    /** Feedback of the comb filters. */
    float feedback() const noexcept { return feedback_; }

    /** Clear the stored energy of the whole network. */
    void clear() noexcept {
        for (auto& comb : combs_) comb.clear();
        for (auto& allpass : allpasses_) allpass.clear();
    }

    /** Process one sample and return the reverb signal. */
    float process(float input) noexcept {
        // The comb filters are normalised by (1 - feedback), so the network
        // keeps the level of its input whatever the decay is.
        const float norm = 1.0f - feedback_;

        float sum = 0.0f;
        for (auto& comb : combs_) sum += comb.process(input) * norm;

        // Eight parallel combs are averaged again.
        float output = sum * (1.0f / static_cast<float>(REVERB_COMB_COUNT));
        for (auto& allpass : allpasses_) output = allpass.process(output);
        return output;
    }

private:
    /** Sample rate the filter lengths are tuned at. */
    static constexpr double kTuningRate = 44100.0;

    CombFilter combs_[REVERB_COMB_COUNT];
    AllpassFilter allpasses_[REVERB_ALLPASS_COUNT];
    float feedback_{0.6f};
};

/**
 * The DJ effects of one deck: a stereo echo and a stereo reverb.
 *
 * The signal runs through the echo first and through the reverb afterwards,
 * so the tail of the reverb carries the echoes as well.
 *
 * The wet mixes decide how much of each effect is added to the dry signal.
 * While both wet mixes are zero the effect chain takes the fast path: the
 * signal is neither read from the lines nor mixed back.
 */
class DeckFx {
public:
    DeckFx();

    /**
     * Prepare the effects for a stream.
     *
     * @param sample_rate   Output sample rate in Hz.
     * @param smoothing_ms  Ramp time of every continuous parameter.
     *
     * The method sizes the reverb network and therefore allocates; it must
     * not be called from the audio callback.
     */
    void configure(double sample_rate, double smoothing_ms) noexcept;

    /** Change the ramp time of every continuous parameter. */
    void set_smoothing_ms(double smoothing_ms) noexcept;

    // ------------------------------------------------------------------
    // Control API  (control thread; realtime-safe)
    // ------------------------------------------------------------------

    /** Set the wet mix of the echo (0.0 … 1.0). */
    void set_echo_wet(float wet) noexcept;

    /** Set the feedback of the echo (0.0 … 0.9). */
    void set_echo_feedback(float feedback) noexcept;

    /** Set the delay time of the echo in milliseconds (20 … 1500). */
    void set_echo_delay_ms(float delay_ms) noexcept;

    /** Set the wet mix of the reverb (0.0 … 1.0). */
    void set_reverb_wet(float wet) noexcept;

    /** Set the decay of the reverb (0.0 … 0.95). */
    void set_reverb_decay(float decay) noexcept;

    // ------------------------------------------------------------------
    // Queries  (control thread)
    // ------------------------------------------------------------------

    /** Wet mix of the echo. */
    float echo_wet() const noexcept;

    /** Feedback of the echo. */
    float echo_feedback() const noexcept;

    /** Delay time of the echo in milliseconds. */
    float echo_delay_ms() const noexcept;

    /** Wet mix of the reverb. */
    float reverb_wet() const noexcept;

    /** Decay of the reverb. */
    float reverb_decay() const noexcept;

    /** True while both effects are silent and the fast path is active. */
    bool is_bypassed() const noexcept;

    // ------------------------------------------------------------------
    // Audio callback API
    // ------------------------------------------------------------------

    /**
     * Process `frames` interleaved stereo frames in place.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void process(float* interleaved, uint32_t frames) noexcept;

private:
    /** True while the echo contributes to the output. */
    bool echo_active() const noexcept;

    /** True while the reverb contributes to the output. */
    bool reverb_active() const noexcept;

    // --- targets, written by the control thread ------------------------
    std::atomic<float>  echo_wet_target_{defaults::FX_ECHO_WET_DEFAULT};
    std::atomic<float>  echo_feedback_target_{defaults::FX_ECHO_FEEDBACK_DEFAULT};
    std::atomic<double> echo_delay_target_ms_{defaults::FX_ECHO_DELAY_DEFAULT_MS};
    std::atomic<float>  reverb_wet_target_{defaults::FX_REVERB_WET_DEFAULT};
    std::atomic<float>  reverb_decay_target_{defaults::FX_REVERB_DECAY_DEFAULT};

    // --- realtime state, only touched by the audio callback ------------
    std::atomic<double> sample_rate_{44100.0};
    std::atomic<float>  smoothing_coef_{0.002f};

    float smoothed_echo_wet_{defaults::FX_ECHO_WET_DEFAULT};
    float smoothed_echo_feedback_{defaults::FX_ECHO_FEEDBACK_DEFAULT};
    double smoothed_echo_delay_ms_{defaults::FX_ECHO_DELAY_DEFAULT_MS};
    float smoothed_reverb_wet_{defaults::FX_REVERB_WET_DEFAULT};
    float smoothed_reverb_decay_{defaults::FX_REVERB_DECAY_DEFAULT};

    // The echo lines always follow the dry signal, so the effect is primed
    // and never replays a stale tail.
    DelayLine echo_line_left_;
    DelayLine echo_line_right_;
    uint64_t write_position_{0};

    // The reverb is only fed while it contributes to the output; its state
    // is cleared when the effect is armed again.
    ReverbNetwork reverb_left_;
    ReverbNetwork reverb_right_;
    bool reverb_armed_{false};
};

} // namespace phairdj
