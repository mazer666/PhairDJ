#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 mazer666
#
# verify-hardware.sh — the pre-flight and the protocol of the hardware
# acceptance of PhairDJ.
#
# The script runs in this order:
#
#   1. the offline checks that need no hardware at all: the deterministic
#      DSP suites of the engine and the smoke suite of the desktop shell.
#      A failure here means that the hardware test would prove nothing.
#   2. the macOS bundle the DJ really starts: `PhairDJ.app`, its engine
#      and its signature.
#   3. the devices the machine offers: the audio devices and the USB MIDI
#      controllers, so that the operator knows what the run will see.
#   4. the protocol of the acceptance itself, step by step.
#
# The script measures NOTHING on hardware.  Every value of the protocol
# has to be read by a human on a real device and written into the
# acceptance record; until then the criteria stay "not measured"
# (QUALITY.md, section 1).  The script never reports a hardware pass.
#
# The script runs on the macOS default shell (/bin/bash, Bash 3.2), so it
# must not use associative arrays or other Bash 4 only features.
#
# Usage:
#   bash scripts/verify-hardware.sh              # everything
#   bash scripts/verify-hardware.sh --skip-offline
#   bash scripts/verify-hardware.sh --skip-bundle
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

native_build_dir="$repo_root/engines/phairdj-audio/native/build"
engine_dylib="$native_build_dir/libphairdj_audio.dylib"
bundle_dir="$repo_root/target/package/PhairDJ.app"

skip_offline="no"
skip_bundle="no"

for argument in "$@"; do
  case "$argument" in
    --skip-offline) skip_offline="yes" ;;
    --skip-bundle) skip_bundle="yes" ;;
    -h|--help)
      sed -n '/^# Usage:/,/^set -euo/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' | sed '$d'
      exit 0
      ;;
    *)
      printf 'ERROR  unknown option: %s\n' "$argument" >&2
      exit 2
      ;;
  esac
done

# ---------------------------------------------------------------------------
# Output
# ---------------------------------------------------------------------------

log() {
  printf '\n==> %s\n' "$1"
}

note() {
  printf '     %s\n' "$1"
}

warn() {
  printf 'WARN  %s\n' "$1" >&2
}

fail() {
  printf 'ERROR %s\n' "$1" >&2
  exit 1
}

# Run a gate; a gate that fails stops the script, because a hardware test
# on top of a broken offline gate proves nothing.
run_gate() {
  local title="$1"
  shift

  log "$title"
  if ! "$@"; then
    fail "the gate failed: $title"
  fi
}

# ---------------------------------------------------------------------------
# 1. The offline gates
# ---------------------------------------------------------------------------

export PHAIRDJ_AUDIO_LIB_DIR="$native_build_dir"
export DYLD_LIBRARY_PATH="$native_build_dir"

if [[ "$skip_offline" == "no" ]]; then
  if [[ ! -f "$engine_dylib" ]]; then
    command -v cmake >/dev/null 2>&1 || fail "cmake is needed to build the native engine"
    log "building the native audio engine"
    cmake -B "$native_build_dir" "$repo_root/engines/phairdj-audio/native" \
      -DCMAKE_BUILD_TYPE=Release -DPHAIRDJ_FETCH_GTEST=OFF
    cmake --build "$native_build_dir" --parallel 2
  fi

  [[ -f "$engine_dylib" ]] || fail "the engine library is missing: $engine_dylib"

  run_gate "the deterministic DSP suites of the engine" \
    cargo test -p phairdj-audio --test dsp_acceptance -- --test-threads=1

  run_gate "the crossfader curve suite of the engine" \
    cargo test -p phairdj-audio --test m5_xfader_curve -- --test-threads=1

  run_gate "the smoke suite of the desktop shell" \
    cargo test -p phairdj-desktop -- --test-threads=1
else
  log "the offline gates are skipped (--skip-offline)"
fi

# ---------------------------------------------------------------------------
# 2. The bundle the DJ starts
# ---------------------------------------------------------------------------

if [[ "$skip_bundle" == "no" ]]; then
  log "the macOS bundle"

  if [[ ! -d "$bundle_dir" ]]; then
    warn "the bundle is not built: $bundle_dir"
    note "build it with: bash scripts/package-macos.sh"
  else
    executable="$bundle_dir/Contents/MacOS/phairdj"
    bundled_engine="$bundle_dir/Contents/Frameworks/libphairdj_audio.dylib"

    [[ -x "$executable" ]] || fail "the executable of the bundle is missing: $executable"
    [[ -f "$bundled_engine" ]] || fail "the engine of the bundle is missing: $bundled_engine"

    if command -v plutil >/dev/null 2>&1; then
      plutil -lint "$bundle_dir/Contents/Info.plist" >/dev/null \
        || fail "the Info.plist of the bundle is broken"
    fi

    # The signature is what lets macOS start the application at all.
    if ! verify_output="$(codesign --verify --deep --strict --verbose=2 "$bundle_dir" 2>&1)"; then
      printf '%s\n' "$verify_output" >&2
      fail "the signature of the bundle is broken"
    fi
    note "the signature of the bundle is valid"

    # The bundle must not reach into the tree of the build machine.
    if otool -L "$executable" | tail -n +2 | grep -q "$repo_root"; then
      fail "the executable of the bundle still links the tree of the build machine"
    fi
    note "the bundle carries its own engine and its own libraries"
  fi
else
  log "the bundle check is skipped (--skip-bundle)"
fi

# ---------------------------------------------------------------------------
# 3. The devices of the machine
# ---------------------------------------------------------------------------

log "the audio devices of the machine"

if command -v system_profiler >/dev/null 2>&1; then
  system_profiler SPAudioDataType 2>/dev/null | sed -n '1,80p' | sed 's/^/     /' \
    || note "no audio device was reported"
else
  note "system_profiler is not available on this machine"
fi

log "the USB MIDI controllers of the machine"

if command -v system_profiler >/dev/null 2>&1; then
  controllers="$(system_profiler SPUSBDataType 2>/dev/null \
    | grep -i -E 'ddj|denon|alpha|pioneer|numark|akai|midi|controller|keypad' \
    | sed 's/^/     /' || true)"
  if [[ -n "$controllers" ]]; then
    printf '%s\n' "$controllers"
  else
    note "no USB MIDI controller was reported"
  fi
else
  note "system_profiler is not available on this machine"
fi

log "the diagnostics of PhairDJ"

diagnostics_dump="$(find "$HOME/Library/Caches" "$HOME/.cache" -maxdepth 4 \
  -type f -name 'phairdj-diagnostics-*.txt' 2>/dev/null | head -n 1 || true)"

if [[ -n "$diagnostics_dump" ]]; then
  note "the last diagnostics dump: $diagnostics_dump"
else
  note "no diagnostics dump was found yet"
  note "the running application writes one: Diagnostics panel -> Export"
  note "the dump names the devices the engine really opened"
fi

# ---------------------------------------------------------------------------
# 4. The protocol of the acceptance
#
# Nothing below is measured by this script.  Every step has to be walked
# through by a human on the real device, and the value has to be written
# into the acceptance record (docs/acceptance, section 9).
# ---------------------------------------------------------------------------

log "the protocol of the hardware acceptance"

cat <<'PROTOCOL'
  Nothing below has been measured.  The script cannot open a controller
  and cannot hear a loopback; every value has to be read by a human and
  written into the acceptance record.

  A. The controller (DDJ-FLX4, MIDI-007)
     A1  Connect the controller over USB and open PhairDJ.  The MIDI
         monitor of the diagnostics panel must show the device.
     A2  Move all 38 continuous controls once: per deck the fader, the
         trim, the filter, the three bands of the equaliser, the mix of
         the effect rack, the jog bend, the wet mix of the flanger and of
         the phaser, their rate, their depth and their feedback, the
         feedback of the echo, the decay of the reverb (18 per deck),
         plus the crossfader and the cue mix of the mixer.
         Record: the control that did not follow, if there is one.
     A3  Soft takeover: move a control in the interface, then move the
         physical fader.  The value must not jump, the badge must show
         the control that waits for its takeover, and the takeover must
         end when the hardware crosses the value of the software.
         Record: the control whose takeover misbehaved, if there is one.
     A4  The keys: play, cue, sync, hot cue pads, beat jump, beat roll,
         slip mode, key lock, vinyl brake, effect slot cycle.
         Record: the key that did not act.

  B. The loopback latency (AUDIO-004)
     B1  Route the output of the machine into an input and play a click
         or an impulse; record the input.
     B2  Measure the delay between the click in the output and the click
         in the recording.
     Record: the measured round trip in ms, the buffer size and the
     sample rate of the run.  The value is compared with the budget of
     the acceptance record, not with a wish.

  C. The vinyl brake (DECK-005)
     C1  Load a track on a deck and engage the brake while it plays.
     Record: the length of the ramp in ms, the point where the deck
     stops and the tempo that is left behind.

  D. The cue bus (AUDIO-009)
     D1  Cue a deck and listen through the headphones: the cued deck must
         be audible, the other one must not, and the cue mix must blend
         between the cued decks and the master output.
     D2  Start the preview of a track from the library and stop it from
         the engine: the preview must end by itself and the interface
         must follow.
     Record: what the headphones carried and what did not.

  Every line "Record:" above is empty until a human fills it in.  A line
  that stays empty means the criterion stays "not measured".
PROTOCOL

# ---------------------------------------------------------------------------
# 5. The summary
# ---------------------------------------------------------------------------

log "the summary"

if [[ "$skip_offline" == "no" ]]; then
  note "the offline gates passed"
else
  note "the offline gates were skipped"
fi

if [[ -d "$bundle_dir" ]]; then
  note "the bundle was checked: $bundle_dir"
else
  note "the bundle was not built: $bundle_dir"
fi

note "the hardware acceptance is NOT MEASURED"
note "no latency, no takeover, no brake and no cue bus was verified by this script"
note "the criteria of the acceptance record stay pending until a human fills them in"

printf '\n'
