// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * key_detect.cpp — Chroma profile and Krumhansl-Schmuckler key estimation.
 *
 * The estimator turns the audio into a chroma profile — the energy of the
 * twelve pitch classes — and correlates that profile with the 24 reference
 * key profiles.  The steps are:
 *
 *   1. Downmix to mono.  The key of a track does not depend on the stereo
 *      image, and a mono signal keeps the analysis cheap.
 *   2. Analyse the signal in overlapping frames of 32768 samples with a
 *      Hann window, and take the magnitude spectrum of every frame.
 *   3. Locate the spectral peaks and assign every peak to the pitch class
 *      of its fundamental (harmonic matching).  Without that step the
 *      harmonics of a note would spread its energy over foreign pitch
 *      classes — the third harmonic of a C, for instance, would land on G.
 *   4. Sum the magnitudes per pitch class.  A frame whose spectrum holds no
 *      pitch contributes nothing.
 *   5. Correlate the averaged chroma profile with every rotation of the
 *      major and the minor reference profile.  The best correlation names
 *      the key.
 *
 * The estimator is deterministic: the same file always yields the same key.
 */

#include "key_detect.hpp"

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <vector>

namespace phairdj {
namespace {

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/** Length of one analysis frame in samples (0.74 s at 44.1 kHz). */
constexpr std::size_t FRAME_SIZE = 32768;

/** Distance between two analysis frames in samples. */
constexpr std::size_t FRAME_HOP = FRAME_SIZE / 2;

/** Lowest MIDI note of the analysis range (65.4 Hz). */
constexpr int LOWEST_MIDI_NOTE = 36;

/** Highest MIDI note of the analysis range (1975.5 Hz). */
constexpr int HIGHEST_MIDI_NOTE = 95;

/** Reference pitch of the MIDI note numbering. */
constexpr double REFERENCE_FREQUENCY = 440.0;
constexpr int    REFERENCE_MIDI_NOTE = 69;

/** Two peaks belong together when they lie within 2.5 % of each other. */
constexpr double PEAK_MATCH_TOLERANCE = 0.025;

/** A peak supports a stronger peak from 25 % of its magnitude on. */
constexpr double SUPPORT_RATIO = 0.25;

/** Peaks below this share of the strongest peak of a frame are ignored. */
constexpr double PEAK_THRESHOLD_RATIO = 0.05;

/** A key estimate counts as reliable from this correlation on. */
constexpr double MIN_RELIABLE_CORRELATION = 0.30;

/** Ratio of the circumference to the diameter of a circle. */
constexpr double PI = 3.14159265358979323846;

/**
 * The two reference key profiles of the Krumhansl-Schmuckler estimator.
 *
 * Both arrays start at the tonic and run upwards over the twelve pitch
 * classes; the last five entries hold the upper octave.  The major weights
 * are the probe-tone ratings of Krumhansl and Kessler (1982), the minor
 * weights the matching ratings of the widely used "Krumhansl" profile pair.
 */
constexpr double MAJOR_PROFILE[12] = {
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88
};

constexpr double MINOR_PROFILE[12] = {
    5.79, 2.69, 3.34, 5.38, 3.52, 3.48, 2.88, 4.33, 2.98, 5.38, 3.68, 4.38
};

/** Frequency of a MIDI note. */
double midi_to_frequency(int midi) {
    return REFERENCE_FREQUENCY *
           std::pow(2.0, (static_cast<double>(midi) - REFERENCE_MIDI_NOTE) / 12.0);
}

/** Pitch class of a frequency (0 = C, 4 = E), rounded to the nearest semitone. */
int pitch_class_of(double frequency) {
    const double midi = REFERENCE_MIDI_NOTE +
                        12.0 * std::log2(frequency / REFERENCE_FREQUENCY);
    const long rounded = std::lround(midi);
    return static_cast<int>(((rounded % 12) + 12) % 12);
}

// ---------------------------------------------------------------------------
// Fast Fourier transform
// ---------------------------------------------------------------------------

/**
 * In-place radix-2 FFT with precomputed twiddle factors.
 *
 * The transform is only used offline; the allocation happens once per
 * estimation and the tables are reused for every frame.
 */
class Fft {
public:
    explicit Fft(std::size_t size)
        : size_(size),
          real_(size, 0.0),
          imaginary_(size, 0.0),
          cosine_(size / 2, 1.0),
          sine_(size / 2, 0.0),
          reversed_(size, 0) {
        std::size_t bits = 0;
        while ((std::size_t{1} << bits) < size_) ++bits;
        for (std::size_t i = 0; i < size_; ++i) {
            std::size_t reversed = 0;
            for (std::size_t bit = 0; bit < bits; ++bit) {
                if (i & (std::size_t{1} << bit)) {
                    reversed |= std::size_t{1} << (bits - 1 - bit);
                }
            }
            reversed_[i] = reversed;
        }
        for (std::size_t k = 0; k < size_ / 2; ++k) {
            const double angle = -2.0 * PI * static_cast<double>(k) /
                                 static_cast<double>(size_);
            cosine_[k] = std::cos(angle);
            sine_[k] = std::sin(angle);
        }
    }

    /**
     * Transform `input` and write the magnitudes of the first half of the
     * spectrum into `magnitudes`.
     */
    void magnitudes(const std::vector<double>& input,
                    std::vector<double>& magnitudes) {
        for (std::size_t i = 0; i < size_; ++i) {
            real_[reversed_[i]] = input[i];
            imaginary_[reversed_[i]] = 0.0;
        }

        for (std::size_t length = 2; length <= size_; length <<= 1) {
            const std::size_t half = length / 2;
            const std::size_t step = size_ / length;
            for (std::size_t start = 0; start < size_; start += length) {
                for (std::size_t k = 0; k < half; ++k) {
                    const double wr = cosine_[k * step];
                    const double wi = sine_[k * step];
                    const std::size_t lower = start + k;
                    const std::size_t upper = lower + half;
                    const double tr = real_[upper] * wr - imaginary_[upper] * wi;
                    const double ti = real_[upper] * wi + imaginary_[upper] * wr;
                    real_[upper] = real_[lower] - tr;
                    imaginary_[upper] = imaginary_[lower] - ti;
                    real_[lower] += tr;
                    imaginary_[lower] += ti;
                }
            }
        }

        magnitudes.resize(size_ / 2);
        const double scale = 2.0 / static_cast<double>(size_);
        for (std::size_t k = 0; k < size_ / 2; ++k) {
            magnitudes[k] = std::sqrt(real_[k] * real_[k] +
                                      imaginary_[k] * imaginary_[k]) * scale;
        }
    }

private:
    std::size_t size_;
    std::vector<double> real_;
    std::vector<double> imaginary_;
    std::vector<double> cosine_;
    std::vector<double> sine_;
    std::vector<std::size_t> reversed_;
};

// ---------------------------------------------------------------------------
// Spectral peaks
// ---------------------------------------------------------------------------

/** A spectral peak of one analysis frame. */
struct Peak {
    double frequency;
    double magnitude;
};

/**
 * Locate the spectral peaks of one frame.
 *
 * A peak is a local maximum over its neighbourhood that reaches a share of
 * the strongest peak of the frame.  Its frequency is refined by parabolic
 * interpolation, which matters for the low notes: one bin of the transform
 * covers more than a semitone at the bottom of the analysis range.
 */
std::vector<Peak> find_peaks(const std::vector<double>& magnitudes,
                              uint32_t sample_rate) {
    std::vector<Peak> peaks;
    if (magnitudes.size() < 5) return peaks;

    double strongest = 0.0;
    for (const double magnitude : magnitudes) {
        strongest = std::max(strongest, magnitude);
    }
    if (strongest <= 0.0) return peaks;
    const double threshold = strongest * PEAK_THRESHOLD_RATIO;

    const double bin_width = static_cast<double>(sample_rate) /
                             static_cast<double>(2 * (magnitudes.size() - 1));
    const double lowest = midi_to_frequency(LOWEST_MIDI_NOTE);
    const double highest = midi_to_frequency(HIGHEST_MIDI_NOTE);

    for (std::size_t k = 2; k + 2 < magnitudes.size(); ++k) {
        const double magnitude = magnitudes[k];
        if (magnitude <= threshold) continue;
        if (magnitudes[k - 1] > magnitude || magnitudes[k - 2] > magnitude ||
            magnitudes[k + 1] > magnitude || magnitudes[k + 2] > magnitude) {
            continue;
        }

        const double left = magnitudes[k - 1];
        const double center = magnitudes[k];
        const double right = magnitudes[k + 1];
        const double curvature = left - 2.0 * center + right;
        double shift = 0.0;
        if (curvature != 0.0) {
            shift = std::clamp(0.5 * (left - right) / curvature, -0.5, 0.5);
        }

        const double frequency = (static_cast<double>(k) + shift) * bin_width;
        if (frequency < lowest || frequency > highest) continue;
        peaks.push_back(Peak{frequency, magnitude});
    }
    return peaks;
}

/**
 * True when the spectrum holds a peak near `frequency` that is strong
 * enough to be the harmonic support of a peak of `magnitude`.
 */
bool has_support(const std::vector<Peak>& peaks, double frequency, double magnitude) {
    const double needed = magnitude * SUPPORT_RATIO;
    const double lower = frequency * (1.0 - PEAK_MATCH_TOLERANCE);
    const double upper = frequency * (1.0 + PEAK_MATCH_TOLERANCE);
    for (const Peak& peak : peaks) {
        if (peak.frequency < lower) continue;
        if (peak.frequency > upper) break;   // the peaks are sorted
        if (peak.magnitude >= needed) return true;
    }
    return false;
}

/**
 * Frequency of the fundamental that produced `peak`.
 *
 * The candidates are the peak itself and the notes a third and a half
 * below it.  The lowest candidate the spectrum supports wins: a peak whose
 * energy is explained by a lower fundamental belongs to that fundamental.
 */
double fundamental_of(const std::vector<Peak>& peaks, const Peak& peak) {
    const double lowest = midi_to_frequency(LOWEST_MIDI_NOTE);
    for (const int divisor : {3, 2}) {
        const double candidate = peak.frequency / static_cast<double>(divisor);
        if (candidate < lowest) continue;
        if (has_support(peaks, candidate, peak.magnitude)) return candidate;
    }
    return peak.frequency;
}

// ---------------------------------------------------------------------------
// Chroma profile
// ---------------------------------------------------------------------------

/** Pearson correlation of two twelve-element vectors. */
double correlation(const double* a, const double* b) {
    double mean_a = 0.0;
    double mean_b = 0.0;
    for (int i = 0; i < 12; ++i) {
        mean_a += a[i];
        mean_b += b[i];
    }
    mean_a /= 12.0;
    mean_b /= 12.0;

    double covariance = 0.0;
    double variance_a = 0.0;
    double variance_b = 0.0;
    for (int i = 0; i < 12; ++i) {
        const double da = a[i] - mean_a;
        const double db = b[i] - mean_b;
        covariance += da * db;
        variance_a += da * da;
        variance_b += db * db;
    }
    if (variance_a <= 0.0 || variance_b <= 0.0) return 0.0;
    return covariance / std::sqrt(variance_a * variance_b);
}

} // namespace

// ---------------------------------------------------------------------------
// Public interface
// ---------------------------------------------------------------------------

std::string key_name(int pitch_class, bool minor) {
    static const char* const MAJOR_NAMES[12] = {
        "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"
    };
    static const char* const MINOR_NAMES[12] = {
        "Cm", "C#m", "Dm", "Ebm", "Em", "Fm", "F#m", "Gm", "G#m", "Am", "Bbm", "Bm"
    };
    const int index = ((pitch_class % 12) + 12) % 12;
    return minor ? MINOR_NAMES[index] : MAJOR_NAMES[index];
}

KeyEstimate estimate_key(const float* samples,
                          uint64_t     frame_count,
                          uint32_t     sample_rate) {
    KeyEstimate estimate{};
    estimate.key = key_name(0, false);

    if (!samples || frame_count == 0 || sample_rate == 0) return estimate;

    // Downmix to mono.
    std::vector<double> mono(frame_count);
    for (uint64_t i = 0; i < frame_count; ++i) {
        mono[i] = 0.5 * (static_cast<double>(samples[i * 2]) +
                         static_cast<double>(samples[i * 2 + 1]));
    }

    // Hann window of one analysis frame.
    std::vector<double> window(FRAME_SIZE);
    for (std::size_t i = 0; i < FRAME_SIZE; ++i) {
        window[i] = 0.5 - 0.5 * std::cos(2.0 * PI * static_cast<double>(i) /
                                         static_cast<double>(FRAME_SIZE - 1));
    }

    const std::size_t frames = (mono.size() >= FRAME_SIZE)
        ? 1 + (mono.size() - FRAME_SIZE) / FRAME_HOP
        : 1;   // a short signal is analysed in one zero-padded frame

    Fft fft(FRAME_SIZE);
    std::vector<double> frame(FRAME_SIZE);
    std::vector<double> magnitudes;
    double chroma[12] = {};

    for (std::size_t index = 0; index < frames; ++index) {
        const std::size_t start = index * FRAME_HOP;
        for (std::size_t i = 0; i < FRAME_SIZE; ++i) {
            const std::size_t source = start + i;
            frame[i] = (source < mono.size() ? mono[source] : 0.0) * window[i];
        }
        fft.magnitudes(frame, magnitudes);

        const std::vector<Peak> peaks = find_peaks(magnitudes, sample_rate);
        double frame_chroma[12] = {};
        for (const Peak& peak : peaks) {
            const double fundamental = fundamental_of(peaks, peak);
            frame_chroma[pitch_class_of(fundamental)] += peak.magnitude;
        }

        // Every frame counts the same, no matter how loud it is.
        double energy = 0.0;
        for (int i = 0; i < 12; ++i) energy += frame_chroma[i];
        if (energy <= 0.0) continue;
        for (int i = 0; i < 12; ++i) chroma[i] += frame_chroma[i] / energy;
    }

    double energy = 0.0;
    for (int i = 0; i < 12; ++i) energy += chroma[i];
    if (energy <= 0.0) return estimate;   // the audio carries no pitch

    for (int i = 0; i < 12; ++i) {
        estimate.chroma.energy[i] = chroma[i] / energy;
    }

    double best_correlation = -1.0;
    int best_pitch_class = 0;
    bool best_minor = false;

    for (int tonic = 0; tonic < 12; ++tonic) {
        for (int mode = 0; mode < 2; ++mode) {
            const double* profile = (mode == 0) ? MAJOR_PROFILE : MINOR_PROFILE;
            double rotated[12];
            for (int i = 0; i < 12; ++i) {
                rotated[i] = profile[(i - tonic + 12) % 12];
            }
            const double value = correlation(estimate.chroma.energy, rotated);
            if (value > best_correlation) {
                best_correlation = value;
                best_pitch_class = tonic;
                best_minor = (mode == 1);
            }
        }
    }

    estimate.key = key_name(best_pitch_class, best_minor);
    estimate.correlation = best_correlation;
    estimate.reliable = best_correlation >= MIN_RELIABLE_CORRELATION;
    return estimate;
}

} // namespace phairdj
