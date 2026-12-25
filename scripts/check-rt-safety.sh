#!/usr/bin/env bash
# check-rt-safety.sh — static real-time safety audit of the audio callback.
#
# The audio callback of the native engine runs under a real-time deadline.
# Inside it there may be no allocation, no lock, no blocking wait and no
# file system access: every one of those primitives can block for an
# unbounded time and turns into an audible dropout.
#
# The rules are written down in the headers of the engine, but nothing kept
# them honest.  A single `new` in the wrong function only shows up as a
# glitch under load — on a machine that is not the build machine.  This
# script therefore reads the sources of the realtime paths and reports every
# forbidden primitive that appears inside a function that runs in the
# callback.
#
# The audit is deliberately scope-limited: it inspects the bodies of the
# named functions, not the whole file.  The control thread of the same file
# is allowed to lock, to allocate and to write files — that is exactly what
# it is there for.
#
# The script runs on the macOS default shell (/bin/bash, Bash 3.2), so it
# must not use associative arrays or other Bash 4 only features.
set -uo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

native_src="engines/phairdj-audio/native/src"

failures=0

fail() {
  printf 'FAIL  %s\n' "$1" >&2
  failures=$((failures + 1))
}

ok() {
  printf 'ok    %s\n' "$1"
}

# ---------------------------------------------------------------------------
# The functions that run inside the audio callback
# ---------------------------------------------------------------------------
# Every entry is "file|label|signature".  The signature is an extended
# regular expression that has to match the line on which the function
# starts; the audit follows the braces from there to the end of the body.
#
# The list covers the entry points of the callback, the mixer chain, the
# deck chain, the DJ effects, the sampler, the recorder and the cue bus.
# The class names differ from the domain names: the limiter of the mixer is
# `PeakLimiter` and the DJ effects of a deck are `DeckFx`.
rt_functions=(
  "portaudio_backend.cpp|PortAudioBackend::on_callback|^int PortAudioBackend::on_callback\("
  "portaudio_backend.cpp|PortAudioCueBackend::on_callback|^int PortAudioCueBackend::on_callback\("
  "mixer.cpp|Mixer::process_block|^void Mixer::process_block\("
  "mixer.cpp|Mixer::process_cue_block|^void Mixer::process_cue_block\("
  "mixer.cpp|Mixer::render_block|^void Mixer::render_block\("
  "mixer.cpp|Mixer::push_cue_block|^void Mixer::push_cue_block\("
  "mixer.cpp|Mixer::pop_cue_block|^std::size_t Mixer::pop_cue_block\("
  "deck.cpp|Deck::mix_into|^uint32_t Deck::mix_into\("
  "deck.cpp|Deck::mix_into_key_locked|^uint32_t Deck::mix_into_key_locked\("
  "deck.cpp|Deck::advance_position|^void Deck::advance_position\("
  "deck_slip.cpp|Deck::update_slip|^void Deck::update_slip\("
  "deck_slip.cpp|Deck::drop_stale_material|^void Deck::drop_stale_material\("
  "deck_chain.cpp|DeckChain::process|^void DeckChain::process\("
  "limiter.cpp|PeakLimiter::process|^void PeakLimiter::process\("
  "fx.cpp|DeckFx::process|^void DeckFx::process\("
  "sampler.cpp|Sampler::mix_into|^void Sampler::mix_into\("
  "recorder.cpp|Recorder::push|^void Recorder::push\("
  "recorder.cpp|CaptureRing::push|^std::size_t CaptureRing::push\("
)

# ---------------------------------------------------------------------------
# The forbidden primitives
# ---------------------------------------------------------------------------
# Every entry is "label|pattern".  The pattern is an extended regular
# expression; it is applied to the source of a function body with the
# comments and the string literals blanked out, so a word that only appears
# in a comment does not trigger a finding.
#
# The patterns are written so that a longer identifier does not match by
# accident: `snprintf` is listed on its own, because a plain `printf` does
# not match inside it.
forbidden_primitives=(
  "heap allocation|\b(malloc|calloc|realloc)\b"
  "heap allocation|\bnew\b"
  "heap allocation|\bdelete\b"
  "locking|std::[a-z_]*mutex"
  "locking|std::(lock_guard|unique_lock|scoped_lock)"
  "locking|condition_variable"
  "locking|notify_(one|all)"
  "blocking wait|std::this_thread::sleep"
  "file system access|\b(fopen|freopen|fclose|fread|fwrite|fputs|fputc|fgetc)\b"
  "console output|\b(printf|sprintf|vprintf|vsprintf)\b"
  "console output|\b(snprintf|vsnprintf)\b"
)

# ---------------------------------------------------------------------------
# The extractor
# ---------------------------------------------------------------------------
# The extractor prints the body of the function that starts at the given
# line, with the comments and the string literals replaced by spaces.  The
# line count is preserved, so every finding can be reported with the line
# number of the original file.
#
# Blanking the comments is what makes the audit precise: a comment that
# explains why a function must not allocate does not allocate, and the word
# "lock" in a comment about a lock-free handshake is not a lock.
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

cat > "$tmp_dir/extract-body.awk" <<'AWK_EOF'
# extract-body.awk — print the body of the C++ function that starts at the
# given line, with comments and string literals blanked out.
#
# usage: awk -v start=NN -f extract-body.awk FILE
#
# The blanking keeps the line count of the original file, so a finding can
# be reported with the line number of the source it came from.

BEGIN {
    in_block = 0
    in_string = 0
    in_char = 0
    depth = 0
    started = 0
    closed = 0
}

# Replace the comments and the literals of a line by spaces.
function blank(line,   out, i, n, c, d) {
    out = ""
    n = length(line)
    i = 1
    while (i <= n) {
        c = substr(line, i, 1)
        d = substr(line, i + 1, 1)

        if (in_block) {
            if (c == "*" && d == "/") {
                in_block = 0
                out = out "  "
                i += 2
                continue
            }
            out = out " "
            i++
            continue
        }
        if (in_string) {
            if (c == "\\") {
                out = out "  "
                i += 2
                continue
            }
            if (c == "\"") {
                in_string = 0
                out = out "\""
                i++
                continue
            }
            out = out " "
            i++
            continue
        }
        if (in_char) {
            if (c == "\\") {
                out = out "  "
                i += 2
                continue
            }
            if (c == "'") {
                in_char = 0
                out = out "'"
                i++
                continue
            }
            out = out " "
            i++
            continue
        }
        if (c == "/" && d == "/") break
        if (c == "/" && d == "*") {
            in_block = 1
            out = out "  "
            i += 2
            continue
        }
        if (c == "\"") {
            in_string = 1
            out = out "\""
            i++
            continue
        }
        if (c == "'") {
            in_char = 1
            out = out "'"
            i++
            continue
        }
        out = out c
        i++
    }
    return out
}

NR < start { next }

{
    line = blank($0)

    # The signature may span several lines; the body starts at the first
    # opening brace.
    if (!started) {
        if (index(line, "{") == 0) next
        started = 1
    }

    opens = line
    closes = line
    open_count = gsub(/\{/, "", opens)
    close_count = gsub(/\}/, "", closes)
    depth += open_count - close_count

    print NR ":" line

    if (depth <= 0) {
        closed = 1
        exit
    }
}

END {
    if (!closed) {
        print "UNTERMINATED" > "/dev/stderr"
    }
}
AWK_EOF

# ---------------------------------------------------------------------------
# The audit
# ---------------------------------------------------------------------------
audited=0

for spec in "${rt_functions[@]}"; do
    file="${spec%%|*}"
    rest="${spec#*|}"
    label="${rest%%|*}"
    signature="${rest#*|}"

    path="$native_src/$file"
    if [[ ! -f "$path" ]]; then
        fail "$file does not exist — the realtime audit cannot run"
        continue
    fi

    starts="$(grep -n -E "$signature" "$path" | cut -d: -f1)"
    if [[ -z "$starts" ]]; then
        fail "$label was not found in $file — the realtime audit is incomplete"
        continue
    fi

    for start in $starts; do
        body="$tmp_dir/body.txt"
        err="$tmp_dir/body.err"
        awk -v start="$start" -f "$tmp_dir/extract-body.awk" "$path" > "$body" 2> "$err"

        if grep -q 'UNTERMINATED' "$err"; then
            fail "$label in $file could not be delimited — the body has no closing brace"
            continue
        fi

        if [[ ! -s "$body" ]]; then
            fail "$label in $file has an empty body — the realtime audit is incomplete"
            continue
        fi

        audited=$((audited + 1))

        for primitive in "${forbidden_primitives[@]}"; do
            kind="${primitive%%|*}"
            pattern="${primitive#*|}"

            # The body already carries the line number of the source file as
            # its prefix, so the search must not add a second one.
            hits="$(grep -E "$pattern" "$body" || true)"
            [[ -n "$hits" ]] || continue

            while IFS= read -r hit; do
                [[ -n "$hit" ]] || continue
                line_number="${hit%%:*}"
                matched="$(printf '%s\n' "$hit" | grep -o -E "$pattern" | head -1)"
                fail "$file:$line_number: $kind inside the realtime function $label: $matched"
            done <<< "$hits"
        done
    done
done

if [[ "$audited" -eq 0 ]]; then
    fail "no realtime function was audited — the gate would pass without checking anything"
fi

if [[ "$failures" -gt 0 ]]; then
    printf '\n%s realtime safety finding(s).\n' "$failures" >&2
    exit 1
fi

printf 'ok    %s realtime function(s) audited — no forbidden primitive found\n' "$audited"
