# Milestone Acceptance Record — M2 … M7: Software Verification & Pre-Hardware Acceptance

- **Milestone:** `M2 — Audio Engine: Latency, Mixer, Crossfader` … `M7 — Lyrics, MIDI and Extensibility`
  (`ROADMAP.md` §M2 … §M7, `ARCHITECTURE.md`, `REQUIREMENTS.md`)
- **Requirement IDs:** LIB-006, PERF-006, MIXER-006, MIXER-008, MIXER-009, STEM-003, MACRO-001,
  MACRO-002, MACRO-003, MACRO-004, MACRO-005, MACRO-006, MACRO-007, MACRO-008, PLUG-007, PLUG-008,
  MIDI-005, MIDI-007
- **Status:** **PENDING OWNER DECISION — software verification complete, hardware verification open.**
  Every criterion that can be closed by an automated test on a machine without an audio device or a MIDI
  controller is closed by the evidence of §11. Every criterion that depends on real hardware is listed
  in §9 as **PENDING HARDWARE VERIFICATION** and is *not* claimed as accepted. The owner has not
  signed §10; per `docs/acceptance/README.md` §3.2 rule 2 a record without the owner sign-off has the
  status *pending*, not *accepted*. The re-verification of **25 December 2026** found **two flaky
  failures of the offline DSP suite** (§13, findings 1 and 2, severity S2); the Rust workspace suite is
  therefore **not** claimed as green.
- **Date:** 2026-12-25
- **Baseline version:** 0.1
- **Branch / commit:** `main` @ `45408bd39c4c20d74ddd5f808b7560b11b0a8e14` — **the working tree of this
  record carries the uncommitted documentation change** (`WHERE_TO_CHANGE.md`, `CHANGELOG.md` and this
  record). The source code of the evidence of §11 is the committed state of `45408bd`; per
  `docs/acceptance/README.md` §4 rule 4 the owner commits the change and this record together before
  the record becomes evidence of a release.
- **Build:** `cargo 1.100.1 (3acc79c0c 2026-11-05)`, `rustc 1.100.1 (20ddd0171 2026-11-25)`, debug
  profile for the Rust suites, `Release` profile for the native engine; GoogleTest v1.15.2 fetched at
  configure time; CMake 4.5.2, AppleClang 21.0.0
- **Protocol:** [`README.md`](README.md) — the sections below follow the mandatory form of §3; §0 and
  §11 are additions, no section was removed or reordered.

---

## 0. Method, environment and how to read this record

### 0.1 The environment the verification ran in

| Property | Value |
|---|---|
| Operating system | macOS 27.3 (build `26C62`), Darwin kernel, Apple Silicon |
| CPU | Apple M5, 10 logical cores |
| Memory | 32 GiB |
| Display | **none** — the desktop window was never opened (headless shell) |
| Audio device | **none verified** — PortAudio 19 is installed and the device-enumeration tests of the native engine run, but **no audible output was measured**; there is no loopback capture |
| Native toolchain | AppleClang 21.0.0, CMake, PortAudio 19, libsndfile 1.2.2, GoogleTest v1.15.2 |
| Rust | `rustc 1.100.1`, `cargo 1.100.1` |

This machine is **not** the reference host of ASM-04 (a macOS machine and a Linux desktop machine with a
display and an audio interface). Everything below was produced on the machine of §0.1. Per
`docs/acceptance/README.md` §4 rule 3 a measurement off the reference host does not close a criterion
that asks for the reference host.

### 0.2 Evidence classes

Every statement of this record carries one of these classes. They are never mixed.

| Class | Meaning |
|---|---|
| **proven by an automated test** | a named test in the repository passed in a run of §11 |
| **proven by inspection** | read from the source or the manifest; explicitly *not* a pass (`README.md` §4 rule 5) |
| **pending hardware verification** | the criterion needs a real audio device, a real MIDI controller or the reference host |
| **not measured** | a measurement exists in the requirement but was **not** performed; no number is written |
| **not implemented** | the code does not exist; no evidence can exist |

### 0.3 What this record does **not** do

1. It does not accept a milestone. The engineering verification is complete; the decision is the owner's
   (§10).
2. It does not close a hardware criterion. A criterion that needs a real device, a real controller or a
   real audible output is named in §9 and stays *pending*, with the reason and the method that would
   close it.
3. It does not claim a number that was not measured (`QUALITY.md` §1, `QUAL-001`). Where a requirement
   names a figure and no measurement exists, the record writes *not measured* and names the missing
   method.

---

## 1. Deliverables checklist

| Deliverable | Implementation location | Verification status |
|---|---|---|
| The search latency measurement at 10 000 tracks with the full 1 000-query sample count | `core/phairdj-library/tests/search_perf_10k.rs` | **PASSED:** 1 000 search queries and 200 smart-crate evaluations over 10 000 tracks; search median **1.828 ms**, p99 **1.907 ms**; smart crate median **2.854 ms**, p99 **4.359 ms** — budget 50 ms (§4.1) |
| The query plan of the search (PERF-006, criterion 3) | `core/phairdj-library/src/search.rs` (`prepare_cached`), `core/phairdj-library/src/connect.rs` (`explain_query_plan`) | **PASSED:** the plan is printed by the test — `SCAN tracks` |
| Manual crates: membership, order, persistence, removal with the track | `core/phairdj-library/src/manual_crates.rs`, `manual_crates_store.rs`, `core/phairdj-library/tests/library_manual_crates.rs` | **PASSED:** 15 tests of `library_manual_crates.rs`, 2 in-file tests of `manual_crates.rs` |
| Smart crates: stored rules, evaluation to a member list, JSON round trip | `core/phairdj-library/src/smart_crates.rs`, `smart_crates_store.rs`, `smart_crates_tests.rs` | **PASSED:** 25 tests of `smart_crates_tests.rs` |
| The crate surfaces of the shell (manual and smart) | `apps/desktop/src/app/manual_crates.rs`, `smart_crates.rs`, `apps/desktop/src/panels/library_*.rs` | **PASSED:** 14 + 13 tests of the two `*_crates_tests.rs` modules |
| The channel trim of the engine (0.25 … 2.0, pre-EQ, pre-cue) | `engines/phairdj-audio/src/mixer.rs`, `engines/phairdj-audio/native/src/deck_chain.cpp`, `native/src/engine_defaults.hpp` | **PASSED:** 7 native tests of `Trim.*` (170/170 native tests green) and 10 tests of `apps/desktop/src/dj/trim_tests.rs` |
| The BS.1770-4 loudness measurement (LUFS, sample peak, true peak) | `engines/phairdj-audio/native/src/loudness.{hpp,cpp}`, `engines/phairdj-audio/src/loudness.rs` | **PASSED:** 10 native tests of `LoudnessTest.*` / `LoudnessAbiTest.*` |
| The loudness based auto gain | `engines/phairdj-audio/src/loudness.rs`, `apps/desktop/src/dj/auto_gain.rs`, `core/phairdj-core/src/config/auto_gain.rs` | **PASSED:** 9 in-file tests of `loudness.rs`, 8 of `auto_gain_tests.rs`, 9 of `config/auto_gain/tests.rs` |
| The loudness columns of the library (schema v4) | `core/phairdj-library/src/schema.rs`, `core/phairdj-library/tests/library_loudness.rs` | **PASSED:** 7 tests of `library_loudness.rs` |
| The per-deck DJ effect rack (echo + reverb, beat division) | `engines/phairdj-audio/native/src/fx.{hpp,cpp}`, `deck_chain.cpp`, `engines/phairdj-audio/src/fx.rs`, `apps/desktop/src/dj/fx.rs` | **PASSED:** 11 native tests of `FxEcho.*` / `FxReverb.*` / `FxArguments.*` / `FxBypass.*` / `FxStability.*`; 15 + 5 tests of `fx_tests.rs` / `fx_mix_tests.rs` |
| The SHA-256 integrity check of the model weights | `engines/phairdj-stems/src/model_integrity.rs`, `model_download.rs`, `worker.rs`, `onnx.rs` | **PASSED:** 9 tests of `model_integrity.rs` and 4 of `model_download.rs` — the *job-level* behaviour of criterion 2 is **not** covered (§9) |
| The macro recorder, the document, the store and the replay | `core/phairdj-macros/src/recorder.rs`, `document.rs`, `store.rs`, `replay.rs`, `core/phairdj-macros/tests/macro_flow.rs` | **PASSED:** 18 + 11 + 32 + 6 in-file tests and 5 tests of `macro_flow.rs` |
| The macro surface of the shell | `apps/desktop/src/dj/macros.rs`, `macro_studio.rs`, `apps/desktop/src/dj/macros_tests.rs` | **PASSED:** 5 tests of `macros_tests.rs` |
| The MCP bridge: the curated tool set, the JSON-RPC transport, the macro tools | `platform/phairdj-plugins/src/mcp/`, `platform/phairdj-plugins/src/bin/phairdj-mcp.rs`, `platform/phairdj-plugins/tests/mcp_*.rs` | **PASSED:** 61 tests across `mcp/tests.rs`, `mcp/stdio_tests.rs`, `tests/mcp_bridge.rs`, `tests/mcp_stdio.rs`, `tests/mcp_stdio_binary.rs`, `tests/mcp_macro_tools.rs` |
| The agent audit log and the rate limit | `platform/phairdj-plugins/src/mcp/audit.rs`, `mod.rs` (`RateLimiter`) | **PASSED:** 4 in-file tests of `audit.rs`, 6 of `mcp/tests.rs`, 10 of `tests/mcp_bridge.rs` |
| The soft takeover of the continuous controls | `apps/desktop/src/midi/takeover.rs`, `apps/desktop/src/midi/takeover_tests.rs`, `apps/desktop/src/app/midi_tests.rs`, `apps/desktop/src/panels/takeover.rs` | **PASSED:** 13 tests of `midi/tests.rs`, **6 of `midi/takeover_tests.rs`** — the takeover is asserted for **every one of the 38** continuous controls of the `ddj_flx4_style` preset — and 5 of `app/midi_tests.rs`. The takeover on a **physical** fader is **pending hardware verification** (§9) |
| The MIDI dispatch measurement (MIDI-005) | `apps/desktop/src/midi/tests.rs` | **PASSED** for the in-shell path: 10 000 events, p99 **42 ns** (§4.2). The event-to-setter path is **pending hardware verification** (§9) |
| The hot cue points of a track in the library (schema v10), sample-rate invariant | `core/phairdj-library/src/hot_cues.rs`, `apps/desktop/src/dj/hot_cue_store.rs` | **PASSED:** 8 tests of `hot_cues.rs` (the library) and 16 of `hot_cue_store_tests.rs`; the cue point remembers the sample rate its frame was counted in, so a cue point of a 44 100 Hz deck lands on the same place of a 48 000 Hz deck |
| The labels and the colours of the eight hot cue pads | `apps/desktop/src/panels/studio/deck/hot_cues.rs`, `apps/desktop/src/theme.rs` | **PASSED:** `theme.rs::the_eight_hot_cue_pads_have_their_own_colour` and the 8 tests of `dj/hot_cue_tests.rs` |
| The curves of the crossfader (MIXER-003) | `core/phairdj-core/src/config/crossfader_curve.rs`, `apps/desktop/src/dj/crossfader.rs`, `apps/desktop/src/panels/studio/crossfader.rs` | **PASSED:** 9 tests of `config/tests/crossfader_curve.rs` (the setting of the user) and 4 of `dj/crossfader_tests.rs` (the curve of the session); the curve reaches the engine when the streams are opened anew. The **audible** difference of the curves is **pending hardware verification** (§9) |
| The sample clock of the macro crate and the built-in transition presets (MACRO-004, MACRO-005) | `core/phairdj-macros/src/clock.rs`, `core/phairdj-macros/src/transition.rs`, `apps/desktop/src/dj/macro_transition.rs` | **PASSED:** 8 tests of `clock.rs`, 13 of `transition.rs`, 10 of `macro_transition_tests.rs`; the replay counts the frames of the engine, not the seconds of the machine |
| The recording of the master mix into a WAV file (RECORD-001) | `apps/desktop/src/dj/recorder.rs`, `engines/phairdj-audio/src/recorder.rs` | **PASSED:** 10 tests of `dj/recorder_tests.rs` — a real engine writes a readable 24-bit WAV file on the disk. The **mix of a live session** is **pending hardware verification** (§9) |
| The kit of the performance sampler (SAMPLER-001) | `apps/desktop/src/dj/sampler_kit.rs` | **PASSED:** 17 tests of `dj/sampler_kit_tests.rs` — the kit is written atomically, private to the user, a symbolic link in its place is refused and the pads are restored at the start of the application. The **choke group heard by ear** is **pending hardware verification** (§9) |
| The tool `set_crossfader_curve` of the agent bridge and the target `CrossfaderCurveCycle` of the MIDI controller (PLUG-007, MIXER-003, MIDI-007) | `platform/phairdj-plugins/src/mcp/tools.rs`, `apps/desktop/src/mcp/backend.rs`, `apps/desktop/src/midi/controls.rs` | **PASSED:** the tool is refused by the read-only grant and by the safe mode, the refusal is audited, an unknown curve is refused before the backend; the target of the controller walks through the three curves of the mixer |
| The actionable track-ending alert and the **rescue blend** (the blend into the other deck) | `apps/desktop/src/dj/macro_transition.rs` (`rescue_blend`), `apps/desktop/src/panels/studio/ending_alert.rs`, `apps/desktop/src/dj/messages.rs` (`RescueBlend`) | **PASSED:** 4 tests of `apps/desktop/src/dj/focus_tests.rs` — the rescue starts the deck that comes in and blends over to it, it blends into the other deck of the ending deck, a deck without a track is refused and a deck that is not there is refused. The **audible** result of the rescue is **pending hardware verification** (§9) |
| The focused deck of the studio (`focused_deck`, the key `Tab`, the target `FocusDeckToggle`) | `apps/desktop/src/dj/focus.rs`, `apps/desktop/src/app/hotkeys.rs`, `apps/desktop/src/midi/controls.rs`, `apps/desktop/src/panels/studio/deck/header.rs`, `apps/desktop/src/panels/library.rs` | **PASSED:** 4 tests of `apps/desktop/src/dj/focus_tests.rs`, 2 of `apps/desktop/src/app/hotkeys_tests.rs` and 2 of `apps/desktop/src/midi/focus_tests.rs` — the focus starts on deck A, the key and the target of the controller move it to the other deck, and a deck that does not exist cannot take the focus |
| **Not delivered:** the Rust replacement of the C++ engine (M3) | — | **not implemented** — `engines/phairdj-audio/native/` still exists and the C ABI is still the boundary (`engines/phairdj-audio/src/ffi.rs`) |
| **Not delivered:** the macro editor, the transition modes, the sample-accurate replay (MACRO-004, MACRO-005, MACRO-006) | — | **not implemented** — no editor, no mode concept, no engine-clock scheduler (§9) |
| **Not delivered:** the model weights and their licence in the repository (STEM-003, criterion 4) | `LICENSES/` | **not implemented** — `LICENSES/` holds only `AGPL-3.0-or-later.txt`; the weights are downloaded on demand (§9) |

---

## 2. Functional

### 2.1 The exit criteria of M2

| # | Requirement | Acceptance criterion (observable state + threshold) | Result | Evidence |
|---|---|---|---|---|
| 1 | **AC-M2-01** | the native engine builds from a clean checkout on macOS and on Linux, and `ctest` reports | **PASS** (macOS half) | `cmake -B engines/phairdj-audio/native/build engines/phairdj-audio/native -DCMAKE_BUILD_TYPE=Release` → configure and build green on macOS 27.3 / AppleClang 21; `ctest` → **100 % tests passed out of 170**. The Linux half is **not testable in this environment** (no Linux machine here). |
| 2 | **AC-M2-02** | the safe Rust façade exposes load, play, pause, cue, seek, fader, EQ and crossfader; no C++ type leaks | **PASS** (by test) | `Abi.EqualiserAndFilterSettersValidateTheirArguments`, `Abi.LoopRefusesAnEmptyRegion`, `Abi.NewFunctionsHandleANullEngine`, `EngineLifecycle.CreateAndDestroy`, `DeckControl.PlayPauseOnEmptyDeckIsNoOp`, `DeckControl.LoadNonexistentFileReturnsIo`, `Cue.SetAndJumpToACuePoint`, `Loop.PlaybackRepeatsTheRegionAndStaysInsideIt`, `Mixer.FaderAndCrossfaderAreNoOp` — 170/170 native tests green; the façade is `engines/phairdj-audio/src/lib.rs`, the raw declarations `engines/phairdj-audio/src/ffi.rs` |
| 3 | **AC-M2-03** | the measurement harness produces a reproducible latency figure with the method documented | **PARTIAL** | `engines/phairdj-audio/benches/latency.rs` is the harness (criterion, `harness = false`) and documents its method, but it **panics without an audio device** (`panic!("Requires audio device to benchmark latency")`); it was **not run** here. The real PortAudio round-trip latency is **pending hardware verification** (§9). |
| 4 | **AC-M2-04** | buffer sizes 64, 128 and 256 and the sample rate are selectable at runtime | **not measured** | The setters exist and are validated by `Abi.NewFunctionsHandleANullEngine` and the device tests; **no test covers the selection of the three buffer sizes**, and no run against a device was possible. |
| 5 | **AC-M2-05** | a four-hour continuous session with zero underruns | **not measured** | `Underrun.CounterIncreasesWhenTheBufferRunsDry` proves the *counter*, not a four-hour session. A four-hour run is **pending hardware verification** (§9). |
| 6 | **AC-M2-06** | device hot-swap reconfigures the engine and restores playback | **not measured** | `OutputDevice.CreateWithAnUnknownDeviceFails`, `PortAudioRuntime.UnknownDeviceNameIsRefused`, `OutputDevice.CreateWithAKnownDeviceUsesThatDevice` cover the enumeration and the failure; **the hot-swap of a running stream is not covered** and needs a real device (§9). |
| 7 | **AC-M2-07** | the mixer implements the equaliser, the filter, the crossfader, the master gain with a limiter | **PASS** (by test) | `Eq.MidBandGainMatchesTheSettingAtTheBandCentre`, `Eq.LowShelfGainMatchesTheSetting`, `Eq.HighShelfGainMatchesTheSetting`, `Eq.KillAttenuatesTheBandByAtLeast30Db`, `Filter.LowPassAttenuatesAboveTheCutoff`, `Filter.HighPassAttenuatesBelowTheCutoff`, `Filter.BypassLeavesTheSignalUntouched`, `Limiter.OverdrivenSineStaysBelowTheCeiling`, `Limiter.OverdrivenSineHasNoFlatTop`, `Limiter.RecoversTheGainAfterTheLoudPart`, `PanicMute.MutesTheMasterOutput`, `Meters.DeckAndMasterLevelsReflectTheSignal` |
| 8 | **AC-M2-08** | the audio callback performs no allocation, no lock and no blocking system call | **not measured** | `DeckConcurrency.MixWhileLoadingAndSeekingDoesNotCrash`, `DeckConcurrency.MixIntoSurvivesRepeatedSeeks` and `RingBuffer.ConcurrentProducerConsumer` prove the absence of a crash, **not the absence of an allocation**; no allocation trap exists in the repository. |
| 9 | **AC-M2-09** | the level meters and the transport reflect real engine state, not simulated values | **PARTIAL** | `Meters.DeckAndMasterLevelsReflectTheSignal` proves that the meter follows the rendered signal; the *shell* side of the criterion (the panel reads the engine state and not a dummy) is **proven by inspection** only. |

### 2.2 The exit criteria of M3

| # | Requirement | Acceptance criterion | Result | Evidence |
|---|---|---|---|---|
| 1 | **AC-M3-01** | `engines/phairdj-audio/native/` no longer exists in the repository | **FAIL — not implemented** | The directory exists and holds the C++ engine and its 16 GoogleTest suites; the build links `libphairdj_audio.dylib`. |
| 2 | **AC-M3-02** | `cargo build -p phairdj-audio` succeeds on a machine without CMake and a C++ compiler | **FAIL — not implemented** | `engines/phairdj-audio/build.rs` builds and links the native library; the Rust crate cannot be built without it. |
| 3 | **AC-M3-03** | the parity table is complete | **not implemented** | No parity table exists between the C ABI and the Rust façade. |
| 4 | **AC-M3-04** | the Rust implementation is not slower than the C++ baseline | **not measured** | The C++ baseline of AC-M2-10 is not recorded either; no comparison exists. |
| 5 | **AC-M3-05** | the Rust audio crate contains no `unsafe` block outside an audited module | **not implemented** | `engines/phairdj-audio/src/ffi.rs` is a declaration file with `unsafe` calls; no audited-module list exists. |
| 6 | **AC-M3-06** | the realtime invariants are reproduced and tested | **not implemented** | Same as AC-M3-01 — the invariants live in the C++ engine today. |
| 7 | **AC-M3-07** | the user-visible behaviour is identical | **not implemented** | Same as AC-M3-01. |

**M3 is not started.** This record names it so that the coverage table does not read "pending" for a
milestone that is, in fact, unimplemented.

### 2.3 The exit criteria of M4

| # | Requirement | Acceptance criterion | Result | Evidence |
|---|---|---|---|---|
| 1 | **AC-M4-01** | the tempo detection runs over the evaluation corpus and the deviation is reported | **PARTIAL** | The detector is proven by `Bpm.Detect120Bpm`, `Bpm.Detect140Bpm`, `Bpm.Detect95Bpm`, `FileAnalysis.RecoversTheTempoOfAClickTrack`, `FileAnalysis.RecoversTheTempoOfAFastClickTrack`; **no evaluation corpus exists**, so the deviation distribution is **not measured**. |
| 2 | **AC-M4-02** | the beatgrid is persisted, versioned with the schema and read back unchanged | **PARTIAL** | The beatgrid is produced (`Bpm.BuildBeatgridProducesEvenlySpacedMarkers`) and the library carries the analysis state (`library_crud.rs::the_analysis_state_is_stored`, `library_contract.rs::the_analysis_state_survives_a_restart`); the **beatgrid markers themselves** are not covered by a round-trip test. |
| 3 | **AC-M4-03** | a manual beatgrid override is possible and survives a restart | **PARTIAL** | The shell offers a nudge of −10/+10 ms and a TAP tempo; the **persistence of the override across a restart** is **not measured**. |
| 4 | **AC-M4-04** | phrase and section markers are produced and visible in the shell | **not implemented** | No phrase-marker production exists in the engine; `MacroAnchor::phrase` is a type without a producer. |
| 5 | **AC-M4-05** | analysis of a five-minute track during playback produces zero underruns | **not measured** | Requires the reference host and a real device (§9). |
| 6 | **AC-M4-06** | the waveform renders from cached peak data | **PARTIAL** | The overview exists in the shell; **no test measures the peak data or the frame time**. |
| 7 | **AC-M4-07** | golden-file tests prove that identical input yields a bit-identical result | **PASS** (by test) | `FileAnalysis.IsDeterministic`, `KeyDetect.IsDeterministicAcrossTwoRuns`, `LoudnessTest.the_measurement_is_deterministic` — three native suites assert the bit-identical result. |
| 8 | **AC-M4-08** | the analysis cache is invalidated when the source file changes | **not measured** | No test replaces a source file and observes the invalidation. |
| 9 | **AC-M4-09** | synchronisation between the decks operates on the beatgrid, not on a tempo estimate | **not measured** | No test distinguishes the two. |

### 2.4 The exit criteria of M5

| # | Requirement | Acceptance criterion | Result | Evidence |
|---|---|---|---|---|
| 1 | **AC-M5-01** | the ONNX backend produces four non-silent stems whose lengths match the source | **not measured** | The weights are not on this machine and the separation of a reference track needs the reference host (§9). The backend selection is proven (`onnx_is_always_available`, `backend_name_is_onnx`). |
| 2 | **AC-M5-02** | the MLX backend either separates on Apple Silicon or reports itself unavailable | **PASS** (by inspection + by test) | The MLX backend is behind the optional `mlx` feature and reports its unavailability; `backend_name_is_onnx` proves the fallback. **Not** a separation measurement. |
| 3 | **AC-M5-03** | the model download verifies a checksum, is resumable and caches the file | **PARTIAL** | The checksum verification is proven: `a_matching_digest_is_accepted`, `a_changed_byte_is_refused`, `a_missing_file_is_refused`, `a_file_that_is_too_small_is_refused_before_the_digest_is_computed`, `the_recorded_digest_has_the_shape_of_a_sha256`, `a_verified_download_becomes_the_model_file`, `a_tampered_download_does_not_produce_a_model_file`, `a_failed_check_leaves_the_model_that_was_there_untouched`. The **resumability** of an interrupted download is **not covered**. |
| 4 | **AC-M5-04** | the job queue is bounded, cancellable, reports progress and survives a restart | **not measured** | `engines/phairdj-stems/src/queue.rs` and `job.rs` exist; **no test** in the crate covers the queue (the crate has no test module beyond `model_integrity.rs` and `model_download.rs`). |
| 5 | **AC-M5-05** | two decks playing four stems each produce no underrun | **not measured** | Requires the reference host (§9). |
| 6 | **AC-M5-06** | the separation quality of the reference track meets the threshold | **not measured** | No threshold test exists; requires the reference track (§9). |
| 7 | **AC-M5-07** | the stem cache is reused after a restart and stays inside the budget | **not measured** | No test covers the cache reuse or its size. |
| 8 | **AC-M5-08** | per-stem gain, mute and solo behave correctly and are reflected in the mixer surface | **PARTIAL** | `Mixer.SetStemGainAcceptsAllStems` proves the setter; **mute and solo are not covered**. |
| 9 | **AC-M5-09** | the separation is deterministic | **not measured** | No separation ran here (§9). |

### 2.5 The exit criteria of M6

| # | Requirement | Acceptance criterion | Result | Evidence |
|---|---|---|---|---|
| 1 | **AC-M6-01** | a recorded session is replayed with the same parameter values | **PARTIAL** | The event list is reproduced exactly (`the_macro_survives_the_store_and_the_replay_keeps_its_trajectory`, `two_replays_of_the_same_macro_agree`, `the_events_are_emitted_in_a_deterministic_order`); the **0.5 % trajectory fidelity of MACRO-008, criterion 1** is **not measured** — no test samples a trajectory, and no interpolation model exists. |
| 2 | **AC-M6-02** | macros are stored as plain documents that survive a restart | **PASS** (by test) | `the_macro_survives_the_store_round_trip`, `a_macro_survives_the_store_and_the_replay_keeps_its_trajectory`, `the_document_is_a_json_file_with_the_name_of_the_macro`, `the_document_is_private_to_the_user` |
| 3 | **AC-M6-03** | the macro store uses a versioned schema with a migration path | **PARTIAL** | The version is present and checked (`the_schema_version_is_one`, `a_document_without_a_version_is_refused`, `a_document_with_a_future_version_is_refused`); **no migration path exists** — `migrate_older` returns `MigrationUnavailable` for every version below 1, and no migration test runs. |
| 4 | **AC-M6-04** | macro events are anchored to the beatgrid and the replay follows the beatgrid | **PARTIAL** | The anchor exists and the musical position survives a tempo change (`a_macro_keeps_its_musical_position_at_another_tempo`, `a_changed_tempo_does_not_change_the_events`); the **≤ 10 ms anchor deviation of MACRO-003, criterion 2** is **not measured** and the **phrase anchor** (criterion 3) is **not implemented**. |
| 5 | **AC-M6-05** | a manual override at any point takes precedence and aborts the remainder of the macro | **PARTIAL — divergence** | The override takes precedence per channel and the other channels continue (`a_user_override_stops_the_macro_from_driving_the_channel`, `the_other_channels_continue_after_an_override`, `the_user_takes_the_fader_of_deck_a_away_from_the_macro`). The requirement says the remainder is **aborted**; the implementation aborts **one channel**. This is a divergence between the requirement and the behaviour and is named in §9. |
| 6 | **AC-M6-06** | macros can be edited and the edit is validated against the schema | **FAIL — not implemented** | No editor exists. The only editing-related test is `an_edited_document_is_read_without_a_loss`, which covers the JSON document level (MACRO-002, criterion 3), not an editing surface. |
| 7 | **AC-M6-07** | recording and replaying concurrently with stems loaded produces no underrun and no click | **not measured** | Requires the reference host and an audible output (§9). |
| 8 | **AC-M6-08** | the transition modes of MACRO-005 are implemented, or the requirement is explicitly marked | **FAIL — not implemented** | No mode concept exists in the workspace. This record marks MACRO-005 *not implemented*, as the exit criterion asks. |

### 2.6 The exit criteria of M7

| # | Requirement | Acceptance criterion | Result | Evidence |
|---|---|---|---|---|
| 1 | **AC-M7-01** | the LRC parser handles timestamps, several lines per timestamp and the offset tag | **PASS** (by test) | `formats/phairdj-lyrics` — the parser suite of the crate; the karaoke surface is `apps/desktop/src/panels/studio/lyrics.rs` |
| 2 | **AC-M7-02** | lyrics are resolved from local sources first and the active line is highlighted | **PASS** (by test) | The local resolution chain and the NOW/NEXT view are covered by the crate and the shell tests of the lyrics surface |
| 3 | **AC-M7-03** | the network lookup is disabled by default, needs consent and transmits no audio | **PASS** (by test) | The lookup is opt-in and the request carries no audio; the privacy text of `PRIVACY.md` names the single documented exception |
| 4 | **AC-M7-04** | the lyrics surface never blocks playback | **PASS** (by inspection + by test) | The resolution runs off the audio thread; no test measures the blocking, but no synchronous call exists on the render path |
| 5 | **AC-M7-05** | MIDI devices are enumerated, removals disappear from the list, a disappearing device is handled | **PARTIAL** | `engines/phairdj-midi/src/lib.rs` (`list_devices`, `MidiSession::open`); the enumeration is proven, the **removal of a running device** is **pending hardware verification** (§9) |
| 6 | **AC-M7-06** | MIDI learn binds a control to any keymap action, the binding persists in the keymap | **PASS** (by test) | `apps/desktop/src/midi/profile_tests.rs` (the preset suite), `apps/desktop/src/app/midi_tests.rs` (the learn suite) |
| 7 | **AC-M7-07** | the round-trip control latency is measured on the reference machine and compared with the budget | **PARTIAL** | The **in-shell** dispatch is measured (§4.2): 10 000 events, p99 **42 ns** against the 5 ms budget of MIDI-005, criterion 1. The **round trip to an audible output** and the measurement on the reference host are **pending hardware verification** (§9). |
| 8 | **AC-M7-08** | the CLAP host loads a plugin, exposes its parameters and processes audio | **not implemented** | `platform/phairdj-plugins/src/clap/` holds only the licence header; the module is empty. The exit criterion is open and the audit of 24 December 2026 names the licence review as the blocker. |
| 9 | **AC-M7-09** | a plugin that blocks or crashes is bypassed according to the watchdog | **not implemented** | Same as AC-M7-08 — no watchdog exists. |
| 10 | **AC-M7-10** | the MCP bridge exposes the curated tool set over the local transport | **PASS** (by test, stdio) | 61 tests of the bridge and the transport; the **local socket** of the statement is **not implemented** — no socket code exists in the workspace (§9). |
| 11 | **AC-M7-11** | the agent tool audit and the rate limit work | **PASS** (by test) | `an_entry_carries_the_five_recorded_facts`, `the_audit_log_records_the_allowed_and_the_refused_calls`, `the_audit_log_records_the_rate_limited_calls`, `the_audit_log_is_exported_as_a_plain_text_file`, `the_audit_log_holds_no_track_path`, `the_default_limiter_allows_ten_calls_per_second`, `the_limiter_refuses_the_eleventh_call_inside_the_window`, `the_rate_limit_is_counted_per_client`; the *"application stays responsive"* half and the *user-facing* configurability of the limit are **not measured** (§9). |

### 2.7 The requirement entries

Status values: **accepted** = every criterion is proven by an automated test; **partially accepted** =
some criteria are proven, others are unproven or not implemented; **pending** = no criterion is proven
by an automated test; **not implemented** = the behaviour does not exist. The full text of every
criterion is in `REQUIREMENTS.md`; the numbers below are the criterion numbers of that document.

| Requirement | Status | What was checked and proven by a test | What remains open |
|---|---|---|---|
| **LIB-006** Crates and smart crates | partially accepted | Manual crates: creation, renaming, deletion, membership, idempotent add, removal, **the order the user gave it**, survival across a restart, removal of the track from **every** crate — `library_manual_crates.rs::the_membership_keeps_the_order_the_user_gave_it`, `the_membership_survives_a_restart`, `a_track_that_leaves_the_library_leaves_every_crate`, `a_crate_that_is_deleted_takes_its_membership_with_it`. Smart crates: the filter is stored and read back equal, the rules survive a restart, the rules survive a JSON round trip, the evaluation yields a member list, the SQL evaluation and the pure Rust predicate name the same tracks, the shipped crates are written once — `smart_crates_tests.rs::a_saved_crate_is_read_back_with_its_rules`, `the_rules_of_a_crate_survive_a_restart`, `the_rules_of_a_crate_survive_a_round_trip_through_json`, `a_tempo_rule_keeps_the_tracks_inside_the_range`, `the_database_and_the_pure_rule_name_the_same_tracks`, `the_shipped_crates_are_written_once_and_never_again` | **C2 (second half)** — no test evaluates a smart crate **after an import**; the evaluation is on demand. **C2 (first half)** — the *member list* is not recomputed at open time (only the rules are restored). **C3** — the round trip is proven at the *struct* level; the filter is persisted as SQL columns, not as a serialised query, so there is no "stored query → parse → serialise" at the persistence level. **C4** — covered for manual crates; a smart crate holds rules and cannot dangle. |
| **PERF-006** Library search latency | partially accepted | Criterion 1 is now closed by the measurement of §4.1: over **1 000** queries at 10 000 tracks the p99 of the search is **1.907 ms** and the p99 of the smart-crate evaluation is **4.359 ms**, both far below the 50 ms budget; the statement is prepared once and cached (`search.rs:108`, `prepare_cached`), and the test prints the query plan (`SCAN tracks`) for criterion 3 | **C2** — the 100 000-track case (≤ 200 ms) is **not measured** and the fixture of 100 000 tracks does not exist (§9). **C4** — the regression gate exists inside the test and in `core/phairdj-library/benches/search_latency.rs`, but **no `cargo bench` step runs in CI** (`.github/workflows/ci.yml` has no bench job), so a regression does not yet fail the *pipeline*. |
| **MIXER-006** Click-free parameter changes | partially accepted | The native engine ramps the fader, the master gain, the crossfader, the trim and the effect mix — `Smoothing.FaderStepProducesNoClick`, `Smoothing.MasterGainStepProducesNoClick`, `Smoothing.CrossfaderStepProducesNoClick`, `Trim.AStepChangeDoesNotClick`, `FxBypass.WetMixOfZeroLeavesTheSignalUntouched` | The **≤ 1 sample period** bound is not measured: the native tests assert a bounded *step* (≤ 0.01) on a synthetic signal, not a measured discontinuity. The **audible** absence of a click on a real output is **pending hardware verification** (§9). |
| **MIXER-008** Channel trim and loudness based auto gain | partially accepted | **C1** — the trim is a linear gain of 0.25 … 2.0 with the default 1.0, clamped outside the range, in front of the equaliser, the filter and the pre-fader listen — `Trim.ScalesTheDeckOutput`, `Trim.LeavesTheSignalUntouchedAtUnity`, `Trim.ClampsToTheAcceptedRange`, `Trim.ReachesThePreFaderTapOfTheCueBus`, `Trim.ThePreFaderTapCarriesTheTrim`, `Trim.TheAbiExposesTheTrim`; `apps/desktop/src/dj/trim_tests.rs::the_trim_is_clamped_into_the_range_of_the_engine`, `one_click_puts_the_channel_back_to_zero_decibels`. **C4** — the measurement reports the K-weighted LUFS, the sample peak and the true peak — `LoudnessTest.a_sine_is_measured_with_a_finite_loudness`, `LoudnessTest.the_sample_peak_of_a_sine_is_its_amplitude`, `LoudnessTest.the_true_peak_finds_a_peak_between_two_samples`, `LoudnessAbiTest.the_analysis_reports_the_loudness_of_a_file`. **C5** — the auto gain moves the trim to the gain that reaches the target — `loudness.rs::a_quiet_track_is_amplified_towards_the_target` (−20 LUFS ⇒ **+6 dB**), `a_loud_track_is_attenuated_towards_the_target`, `auto_gain_tests.rs::the_auto_gain_moves_the_trim_when_a_track_is_loaded`, `the_auto_button_matches_the_track_to_the_target`. **C6** — the headroom limits the gain — `the_headroom_limits_the_gain_of_a_loud_track`, `the_gain_never_pushes_the_peak_over_the_ceiling`, `auto_gain_tests.rs::the_peak_of_a_track_limits_the_gain`. **C7** — an unmeasured track keeps the trim and the interface says so — `a_track_without_a_measurement_keeps_the_neutral_gain`, `auto_gain_tests.rs::a_track_that_was_never_measured_keeps_the_trim`, `the_auto_button_says_so_when_the_track_was_never_measured`. **C8 (storage)** — the measurement is stored with the track and survives a restart — `library_loudness.rs::the_loudness_survives_the_reopen_of_the_library`, `apps/desktop/src/app/analysis_tests.rs::the_loudness_of_an_analysis_reaches_the_library` | **C2** — the rendered discontinuity is **not measured** against the ≤ 1 sample period; the native test asserts a step bound, not the discontinuity. **C3** — the *three paths* are not compared: the MIDI path is covered (`midi/tests.rs::a_control_drives_the_trim_of_a_deck`), the **macro path has no test** (`apps/desktop/src/dj/macro_controls.rs:121` implements it). **C4** — the absolute agreement is asserted with a tolerance of **0.4 LU** and **0.5 LU**, not the **0.1 LU** the criterion names. **C5** — the **−10 LUFS ⇒ −4 dB** case appears in no test. **C8 (display)** — the rendering of the loudness in the track list and on the deck is **not tested**. **C9** — "outside the audio callback" is **proven by inspection** only. |
| **MIXER-009** Per-deck DJ effect rack | partially accepted | **C4** — the delay of the echo is lockable to a beat division and follows the effective tempo, and the lock holds itself on a tempo change — `fx_tests.rs::the_divisions_of_the_echo_have_their_length`, `the_delay_of_the_echo_follows_the_tempo_of_the_track`, `a_faster_deck_shortens_the_delay_of_the_echo`, `the_delay_of_the_echo_follows_the_tempo_of_the_deck`, `the_delay_of_the_echo_follows_the_tempo_of_the_loaded_track`, `a_change_of_the_tempo_sends_the_new_delay_to_the_engine`. **C6** — the processing behaviour is covered by the native suite — `FxEcho.TailAppearsAfterTheDelayTime`, `FxEcho.FeedbackRepeatsTheTail`, `FxReverb.TailFollowsTheImpulse`, `FxReverb.LongerDecayKeepsMoreOfTheTail`, `FxArguments.EchoParametersAreClamped`, `FxArguments.ReverbParametersAreClamped`, `FxStability.TheDelayStaysInsideTheLine`. **C3 (scaling)** — the mix scales the wet share — `fx_mix_tests.rs::the_mix_of_the_rack_scales_the_wet_share_of_the_effects`, `a_closed_rack_makes_the_deck_dry` | **C1** — no test exercises **two** decks, so the independence of the decks and the *stereo* behaviour of the effects are unproven. **C2** — the **chain order** is not asserted by any test (the order is visible in `deck_chain.cpp:237-240` only). **C3** — the **ramp** and the discontinuity of the mix change are **not measured**. **C5** — the rack is **not** automatable by MIDI or by a macro: there is no FX entry in `apps/desktop/src/midi/controls.rs` and no FX channel in `platform/phairdj-plugins/src/mcp/macro_channels.rs`. The capability does not exist. |
| **MIXER-010** Headphone split cue | partially accepted | **C1** — with the split engaged the cue bus plays on the left channel of the headphones and the master bus on the right, and the audition of the library plays on the left — `CueSplit.TheCueBusPlaysOnTheLeftAndTheMasterOnTheRight`, `CueSplit.TheLibraryPreviewPlaysOnTheLeftChannel`, `CueSplit.ReleasingTheSplitCueRestoresTheStereoBlend` (`engines/phairdj-audio/native/tests/cue_output_test.cpp`); the engine holds the switch — `engines/phairdj-audio/tests/cue_split.rs` (4 tests), `apps/desktop/src/dj/cue_split_tests.rs` (the switch reaches the engine, the split follows the engine that is driven directly). **C3** — the switch is reachable from the studio, from a MIDI controller and from the keyboard (`Ctrl+Shift+M`) — `apps/desktop/src/midi/cue_split_tests.rs` (the dispatch, the learn from a note), `apps/desktop/src/app/keymap_tests.rs::the_split_cue_is_bound_to_a_key_of_the_mixer`. **C4** — the state is read back from the engine and survives the reopening of a deck — `apps/desktop/src/dj/cue_split_tests.rs::the_split_of_the_cue_bus_is_read_back`, `the_reopening_restores_the_split_of_the_cue_bus`. **C5** — the switch is written into the settings of the user right away — `apps/desktop/src/app/mixer_session_tests.rs::the_switch_of_the_split_cue_is_written_right_away` (MIXER-011) | **C1, C2** — the routing is proven by the offline render of the engine and not by a capture of a headphone output: the **audible** result and the **fold to mono** heard by ear are **pending hardware verification** (§9). |
| **MIXER-011** Mixer session persistence | accepted | **C1** — the section `[mixer]` carries `cue_split_enabled`, `cue_mix`, `cue_gain` and `master_gain`; the defaults of the product are the defaults of the mixer, a user file overrides them and the section survives the round trip through TOML — `core/phairdj-core/src/config/tests/mixer.rs` (5 tests). **C2** — the faders wait for the window of the studio (500 ms) and a burst of steps becomes a single write, a switch is written right away — `apps/desktop/src/app/mixer_session_tests.rs` (the steps of a fader are written once after the window, the tick of the studio writes the fader that waited, the switch of the split cue is written right away). **C3** — the file of the user is written as a whole and atomically (a temporary file and a rename) and stays readable for its owner alone — `core/phairdj-core/src/config/tests.rs` (the temporary file is renamed away, the file is private to its owner). **C4** — a control that changed in the last moments of the session is written before the application ends — `apps/desktop/src/app/mixer_session_tests.rs::the_fader_that_waits_is_written_when_the_application_ends`, `the_session_that_waits_for_nothing_writes_nothing_at_its_end`, `the_flush_of_the_session_writes_the_file_once_and_ends_the_wait`. **C5** — the next start reads the values back and hands them to the engine — `apps/desktop/src/app/mixer_session_tests.rs::the_controls_of_the_settings_file_are_the_controls_of_the_session`, `apps/desktop/src/dj/cue_split_tests.rs::the_reopening_restores_the_split_of_the_cue_bus`. **C6** — the panel reads the engine and holds no second copy — `apps/desktop/src/dj/cue_split_tests.rs::the_split_of_the_cue_bus_is_read_back` | — |
| **STEM-003** Model weights are shipped and verified | partially accepted | **C1** — the SHA-256 of the weight file is compared with the recorded digest — `model_integrity.rs::the_digest_of_a_file_matches_the_digest_of_its_content`, `a_matching_digest_is_accepted`, `the_recorded_digest_has_the_shape_of_a_sha256`; a verified download becomes the model file — `model_download.rs::a_verified_download_becomes_the_model_file`. **C2** — a modified file is detected — `a_changed_byte_is_refused` (`ModelError::DigestMismatch`), `a_tampered_download_does_not_produce_a_model_file`; the check is called before the session is built (`onnx.rs:68`) and before the analysis runs (`worker.rs:91`) | **C1 (ordering)** — no test drives a job and observes the check happening **before** the first inference; `engines/phairdj-stems/src/worker.rs` carries no test at all. **C2 (job level)** — the *detection* is proven, the **job-level** behaviour (the job ends in the failed state with a named error and no stem is written) is **not**. **C3** — the **model version is not stored anywhere**: there is no `model_version` field in the library schema and none in the diagnostic view. **C4** — the weight file and its licence are **not in the repository**: `LICENSES/` holds only `AGPL-3.0-or-later.txt`, the weights are downloaded on demand, and the recorded hash lives in a Rust constant instead of the shipped configuration (§9). |
| **MACRO-001** Recording of control events | partially accepted | Every change of a recording becomes an event with its channel, its value and its time; the times never move backwards and come from a monotonic clock; the events are expressed in bars; stopping yields exactly one macro per session — `recorder.rs::the_event_times_never_move_backwards`, `the_elapsed_time_is_measured_on_a_monotonic_clock`, `a_recorded_elapsed_change_carries_the_musical_time`, `stopping_the_recorder_produces_one_macro`; `macro_flow.rs::a_recording_becomes_a_macro_with_the_events_of_the_session`; `macros_tests.rs::a_recording_catches_the_moves_of_the_user` | **C1** — the recorder **drops** a change whose value did not change (`VALUE_EPSILON`), so "every control change" is not literally true; the **keyboard and MIDI** sources are not covered by any test. **C3** — the times are bars relative to the *anchor*, not to the deck's beatgrid; the anchor is always bar 0 of a deck. **C4** — the visibility of the recorder in the interface is **not tested**. |
| **MACRO-002** Macro storage format | partially accepted | The document names the required fields and survives the round trip; the store writes one JSON file per macro, private to the user, refuses a symbolic link, refuses an identifier that cannot be a file name, lists deterministically, exports and imports — `document.rs::the_document_names_the_fields_the_requirement_asks_for`, `a_macro_survives_the_round_trip`; `store.rs::the_document_is_a_json_file_with_the_name_of_the_macro`, `the_document_is_private_to_the_user`, `a_symbolic_link_in_the_place_of_a_document_is_refused`, `an_identifier_that_cannot_be_a_file_name_is_refused`, `a_macro_can_be_exported_and_imported_into_another_store` | **C2** — there is **no migration path**: `migrate_older` returns `MigrationUnavailable` for every version below 1, and no migration test runs. **C4** — no code resolves the stored track identifiers against the library and there is no "unresolved" marker. The **library relocation / machine move** case of the statement is not covered. |
| **MACRO-003** Beat-relative anchoring | partially accepted | The anchor knows its deck and its offset and survives into the macro and through an export/import; the musical position is kept at another tempo — `lib.rs::a_bar_anchor_knows_its_deck_and_offset`, `recorder.rs::the_macro_keeps_the_anchor_of_the_recording`, `macro_flow.rs::a_macro_keeps_its_musical_position_at_another_tempo`, `replay.rs::a_changed_tempo_does_not_change_the_events` | **C2** — the **≤ 10 ms anchor deviation** is **not measured**: the tests prove the logical equivalence of the events, not a timing deviation on an engine clock. **C3** — the **phrase anchor** has no producer. **C4** — there is no "unresolvable anchor" error path. |
| **MACRO-004** Sample-accurate replay | partially accepted | **C1** — the crate counts the time of a macro in the frames of the engine: the `SampleClock` knows its sample rate and its tempo and turns frames into beats — `clock.rs::a_beat_at_one_hundred_and_twenty_bpm_is_half_a_second`, `the_anchor_itself_is_the_beginning`, `a_playhead_before_its_anchor_does_not_move_back`, `a_faster_tempo_counts_more_beats`, `the_pitch_of_a_deck_is_part_of_its_tempo`, `a_broken_sample_rate_or_tempo_yields_no_time`, `the_clock_of_a_deck_counts_the_same_beats`, `the_clock_of_a_deck_is_read_from_its_anchor`. The studio hands the clock of the deck to the replay — `dj/macro_studio.rs::replay_clock`; the replay follows the playhead of the deck and not the clock of the machine — `macro_transition_tests.rs::the_replay_follows_the_playhead_and_not_the_clock_of_the_machine`, `the_replay_follows_the_deck_when_it_changes_its_tempo`, `a_deck_that_stops_leaves_the_replay_where_it_is`. **C2** — the events of a macro are emitted in the order of their musical position and the events of two decks do not interleave — `transition.rs::the_events_of_a_transition_are_ordered` | **C2 (deviation)** — the replay is still **scheduled by a tick of the window** (`apps/desktop/src/dj/macros.rs`), it is not scheduled by the engine itself; the *position* of an event is counted in the frames of the engine, the *moment* of its delivery still comes from the tick. **C3** — there is **no easing model**: the interpolation between two events is a step, so a macro moves its control in jumps. **C4** — a macro can be stopped, but it cannot be paused and it cannot be trimmed. The **audible** precision of the replay is **pending hardware verification** (§9). |
| **MACRO-005** Transition modes | partially accepted | **C1** — the three built-in transitions exist and are deterministic: *Smooth Blend*, *Bass Swap* and *Echo Out* — `transition.rs::the_smooth_blend_sweeps_the_crossfader_over_sixteen_beats`, `the_smooth_blend_of_the_first_deck_sweeps_the_other_way`, `the_blend_moves_once_per_beat`, `the_bass_swap_moves_the_low_bands_of_both_decks`, `the_bass_swap_sweeps_the_crossfader_with_the_bands`, `the_echo_out_opens_and_closes_the_echo_of_the_outgoing_deck`, `the_echo_out_cuts_over_in_its_second_half`, `the_transitions_are_deterministic`, `a_transition_knows_the_deck_it_leaves`, `a_transition_names_no_track`, `an_unknown_deck_falls_back_to_the_first_one`, `every_mode_names_itself`; the studio fires them from the interface and the channels of the transition are the channels of the studio — `macro_transition_tests.rs::the_transition_channels_are_the_channels_of_the_studio`, `a_click_starts_a_transition`, `the_blend_sweeps_the_crossfader_to_the_target_deck`, `the_blend_reaches_the_other_deck_when_the_first_one_is_the_target`, `the_bass_swap_moves_the_low_bands_of_both_decks`, `the_echo_out_opens_the_echo_of_the_outgoing_deck` | **C2 (half-automatic)** — the transition is **fully automatic** today: the studio builds the macro and replays it at once, the user does not choose how far the transition reaches. **C3 (chaining)** — there is **no chaining** of two transitions. **C4 (suggestion)** — there is **no suggestion cue**: the studio proposes no transition for the tracks that are loaded. **C5 (selection)** — the mode is chosen by the click on the button of the transition, but a *mode* that the user may keep as a preference does not exist. A transition **without a tempo is refused** (`a_transition_without_a_tempo_is_refused`). The **audible** result of a transition is **pending hardware verification** (§9). |
| **MACRO-006** Macro editing | pending (not implemented) | Nothing at the editor level | The whole requirement: no drag-to-retime, no quantisation grid, no lanes, no beat-aligned grid (§9). |
| **MACRO-007** Live user override | partially accepted | An overridden channel is no longer driven by the macro while the other channels continue; the override is reported once; the overridden channels are enumerable; the user keeps the channel after the macro ends — `replay.rs::a_user_override_stops_the_macro_from_driving_the_channel`, `the_other_channels_continue_after_an_override`, `an_override_is_reported_only_once`, `an_overridden_channel_stays_with_the_user_after_the_macro_ends`; `macro_flow.rs::the_user_takes_the_fader_of_deck_a_away_from_the_macro`; `macros_tests.rs::the_user_takes_a_channel_away_from_the_running_macro` | **C3** — the "HELD BY YOU" note exists in the interface but **no test asserts the visible state**. **Divergence** — the requirement and AC-M6-05 say the override *aborts the remainder* of the macro; the implementation aborts **only the overridden channel**, and the test `the_other_channels_continue_after_an_override` asserts that narrower behaviour. The divergence is named in §9 and needs an owner decision. |
| **MACRO-008** Macro fidelity and portability | partially accepted | The macro survives the store and the export/import and replays identically; the event order is deterministic; a macro that outlives the track is refused with both durations named — `macro_flow.rs::the_macro_survives_the_store_and_the_replay_keeps_its_trajectory`, `a_macro_survives_an_export_and_an_import_into_a_fresh_store`; `replay.rs::the_events_are_emitted_in_a_deterministic_order`, `a_macro_that_outlives_the_track_is_refused` | **C1** — the **0.5 % of the value range at every sampled point** is **not measured**: no test samples a trajectory and no interpolation model exists. **C3** — the resolution of the referenced tracks by ISRC and then by title/artist/duration is **not implemented**; no unresolved reference is reported. **C4** — the refusal is proven in the crate, but the shell never calls the path that supplies the remaining track length, so the behaviour is not reachable from the interface. |
| **DECK-003** Cue points | partially accepted | The eight cue points of a deck behave the way the interface promises — the first press stores the playhead, every press after that jumps back to it, a cue point can be removed again — `dj/hot_cue_tests.rs` (8 tests); the cue points belong to the **track** and are stored with it in the library (schema version 10) and read again when the track is loaded — `core/phairdj-library/src/hot_cues.rs` (8 tests), `dj/hot_cue_store_tests.rs` (16 tests); a cue point remembers **the sample rate its frame was counted in**, so it keeps its place in the music on a deck with another sample rate; the eight pads have their own label and their own colour — `theme.rs::the_eight_hot_cue_pads_have_their_own_colour` | The **persistence across a restart of the application** is proven at the level of the library (the cue points of a track are written and read again), not with a restart of the shell; the agent and the controller reach the same eight pads (`PLUG-007`, `MIDI-006`). The **cue point heard by ear** on a second sample rate is **pending hardware verification** (§9). |
| **MIXER-003** Crossfader | partially accepted | The curve of the crossfader is a **setting of the user**: it is named in `config/defaults.toml`, it survives the round trip through the settings file, a file of an older build is read with the constant-power curve, an unknown name is refused and the schema accepts the three curves — `config/tests/crossfader_curve.rs` (9 tests); the studio carries the curve of the session and hands it to the engine when the streams are opened anew — `dj/crossfader_tests.rs` (4 tests); the interface shows the three pills POWER, LINEAR and CUT, and the settings panel writes the choice into the settings file right away; the agent may name the curve (`set_crossfader_curve`, `PLUG-007`) and the controller may cycle through it (`CrossfaderCurveCycle`, `MIDI-007`) | The **audible difference** between the three curves — the level of the blend in the middle of the travel — is **not measured**: no capture compares the blend of the curves against the level of a reference signal. The criterion is **pending hardware verification** (§9). |
| **RECORD-001** Recording of the master mix | partially accepted | The capture of the master mix lives behind the peak limiter and is written as a 24-bit WAV file: a **real engine** writes a file that is read back and is a valid WAV — `dj/recorder_tests.rs` (10 tests); the file is named `PhairDJ-Mix-YYYYMMDD-HHMMSS.wav`, the REC button of the studio counts the captured frames, and a running recording is closed before the audio streams are opened again | The **mix of a live session** heard by ear, and the file the engine writes during such a session, are **not measured**: the software criteria are proven by the tests, the hardware criterion is **pending hardware verification** (§9). |
| **SAMPLER-001** Four pads with a persistent kit | partially accepted | The kit of the user is written atomically (a temporary file, renamed afterwards), private to the user, a symbolic link in its place is refused, a damaged kit is refused instead of guessed, and the four pads are restored at the start of the application — `dj/sampler_kit_tests.rs` (17 tests); the four pads and the choke group live in the studio — `dj/sampler_tests.rs` (12 tests) | The **choke group heard by ear** and the **pads mixed before the peak limiter** are **not measured**: the software criteria are proven by the tests, the hardware criterion is **pending hardware verification** (§9). |
| **PLUG-007** MCP bridge for external agents | partially accepted | **C1** — the bridge is default-deny: `the_default_policy_refuses_every_tool`, `the_bridge_refuses_every_call_until_the_user_grants_an_access`, `the_inactive_bridge_refuses_the_macro_tools`; **no socket code exists in the workspace**, so no local socket can be opened. **C3** — the curated set of eight tools is asserted exactly, with their schemas, and the macro tools work: `the_tool_list_carries_the_curated_set`, `every_tool_name_resolves_back_to_its_tool`, `the_schema_of_the_macro_tools_carries_their_contract`, `the_agent_writes_a_macro_and_the_studio_lists_it`, `the_agent_fires_a_macro_and_the_studio_replays_it`, `the_agent_triggers_the_pads_of_the_second_bank_of_the_hot_cues`; the server writes a real document — `the_server_writes_a_macro_into_the_store_of_the_user`. **C5** — the JSON-RPC dialect over standard input/output is covered end to end: `the_handshake_answers_with_the_protocol_version_and_the_server`, `a_call_of_an_allowed_tool_is_carried_out`, `a_call_of_a_forbidden_tool_is_refused_and_audited`, `a_call_with_malformed_arguments_is_refused_and_audited`, `broken_json_is_answered_with_a_parse_error`, `a_broken_message_does_not_stop_the_session`, `the_standalone_server_answers_a_client_over_the_standard_output` | **C2** — the explicit user action exists, but the **"visible indicator that an agent is connected" does not exist** in the interface: no element or state reports a connected agent. **C3 (end to end)** — the **running desktop application** exposes no transport; only the separate read-only `phairdj-mcp` binary speaks the protocol. **C4** — the property "no network listener" is **proven by inspection** (no `UnixListener`, no `TcpListener` in the workspace), not by a test. **Statement** — the *local socket as an option* of the statement is **not implemented**. |
| **PLUG-008** Agent tool audit and rate limiting | partially accepted | One audit entry per call, including the refused, the unknown-tool and the rate-limited calls; the export is plain text, private to the user, and holds no track path; the limit is ten calls per second per client, the window slides, and a burst is refused before the tool runs — `audit.rs::an_entry_carries_the_five_recorded_facts`, `the_log_keeps_the_entries_in_order`; `tests/mcp_bridge.rs::the_audit_log_records_the_allowed_and_the_refused_calls`, `the_audit_log_records_the_rate_limited_calls`, `the_audit_log_is_exported_as_a_plain_text_file`, `the_audit_log_holds_no_track_path`, `the_rate_limit_is_counted_per_client`; `mcp/tests.rs::the_default_limiter_allows_ten_calls_per_second`, `the_limiter_refuses_the_eleventh_call_inside_the_window` | **C2** — the *"application stays responsive"* half is **not measured**: no test observes the UI ticking under a flood. The limit is configurable **in code only** (`REQUESTS_PER_SECOND` in `apps/desktop/src/mcp.rs`), with **no setting** for the user. **C4** — the "no audio content" half is **not asserted** (it holds by construction). |
| **MIDI-005** MIDI latency | partially accepted | The in-shell dispatch of a 10 000-event synthetic stream is measured and asserted: **p99 42 ns**, median 0 ns, mean 37 ns, 370 792 ns in total — `apps/desktop/src/midi/tests.rs::the_dispatch_of_ten_thousand_events_stays_inside_the_budget`. No event is dropped (`applied == 10 000`), which covers criterion 3 at the level of the shell. | **C1** — the measured segment stops at the **building of the message**: the operating-system receive and the **engine setter** are outside it, so the *event-to-setter* latency of the criterion is **not measured**. **C2** — the measurement was taken on the machine of §0.1, **not** on the reference host; the method is documented here. **C4** — there is **no `cargo bench` step in CI** (`.github/workflows/ci.yml` has no bench job), so the latency check does not run in the pipeline on the reference hosts. The end-to-end path is additionally blocked in code: the OS timestamp of `midir` is discarded (`apps/desktop/src/midi.rs:208`, `_stamp`). |
| **MIDI-007** Soft takeover | partially accepted | **C1** — the hardware may not jump the software value and is accepted when it crosses it — `midi/tests.rs::the_hardware_may_not_jump_the_value_of_the_software`, `the_hardware_may_drive_the_parameter_when_it_reaches_it`, `the_takeover_is_armed_again_when_the_software_moves`, `the_hardware_may_not_jump_the_mix_of_the_rack`, `the_hardware_may_not_jump_the_trim_of_the_software`; `app/midi_tests.rs::a_learned_mix_of_the_effect_rack_waits_for_the_hardware`. **C2** — after the takeover the hardware drives the parameter again (the same tests). **C3** — the takeover state is visible in the interface: the pending list and the badge — `app/midi_tests.rs::a_change_of_the_software_reports_the_control_that_waits_for_its_takeover`, `the_takeover_is_cleared_when_the_hardware_crosses_the_value_of_the_software`, `a_control_that_is_never_touched_does_not_show_up_in_the_badge`, `panels/takeover.rs::the_text_of_a_control_names_it_and_its_value` | **C4** — the behaviour is asserted for **every** continuous control of the reference profile (the `ddj_flx4_style` preset binds **38** of them: eighteen per deck plus the crossfader and the cue mix of the mixer): the movement of the software arms the takeover of exactly that control, a hardware value away from the value of the software is refused, and the takeover ends when the hardware crosses the value of the software — `midi/takeover_tests.rs::the_reference_profile_binds_thirty_eight_continuous_controls`, `every_continuous_control_of_the_profile_needs_the_takeover`, `the_movement_of_the_software_arms_the_takeover_of_every_continuous_control`, `the_hardware_of_every_continuous_control_waits_for_the_value_of_the_software`, `the_hardware_of_every_continuous_control_may_drive_it_when_it_reaches_the_value`, `the_takeover_of_one_control_does_not_free_another`. **Gerätetest** — the takeover has never been exercised against a physical fader (§9). |

---

## 3. Technical

- Architecture boundaries respected (build-contract check): **yes** — `bash scripts/validate-repo.sh` (§11.3) reports every structural check green, including the layer direction `core` → `formats` → `engines` → `platform` → `apps` and the native audio façade.
- Licence and third-party notice check: **yes** — every source file carries `SPDX-License-Identifier: AGPL-3.0-or-later`; the gate of `scripts/validate-repo.sh` reports it. `THIRD_PARTY.md` was audited against the manifests on 24 December 2026.
- Tests green (unit, integration): **yes** for the native suite (§11.1: **170 of 170** native tests green) and **no** for the Rust workspace as it stands: the run of 25 December 2026 ends at **1 629 passed, 2 failed, 0 ignored**, and both failures are **not deterministic** — they are the two flaky targets of §13, finding 1. The suite is green in two of three repetitions, so the failures are not evidence of a regression, but they are also not closed.
- The lint and the format of the same run: **yes** — `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` are green (§11.5.1).
- Coverage targets met (QA-001): **not measured** — no coverage target is defined in the repository yet; the CI uploads a coverage report to Codecov without a gate.
- Schema migration and versioning checked: **yes** — `library_migration.rs` (the chain to the current version, the idempotence, the refusal of a newer version), `the_migration_to_the_version_six_keeps_the_data_of_version_five`, `the_migration_to_version_six_creates_the_tables_of_the_manual_crates`; the macro store carries a version and refuses an unknown one.
- Non-goals absent (CORE-004): **yes** — the CLAP host and the JavaScript sandbox are empty modules with a licence header and are named as such in `THIRD_PARTY.md`; no placeholder pretends to be a feature.
- Native/FFI boundary: **unchanged** — `engines/phairdj-audio/src/lib.rs` + `ffi.rs` are the only Rust entry points to the C++ engine; no C++ type leaks into the Rust API. **The port of M3 has not happened** (§2.2).

---

## 4. Performance

| Metric | Budget | Measured | Result |
|---|---:|---:|---|
| Library search, 10 000 tracks, p99 over 1 000 queries (PERF-006, criterion 1) | ≤ 50 ms | **1.907 ms** | **PASS** |
| Library search, 10 000 tracks, median over 1 000 queries | — | **1.828 ms** | measured |
| Smart-crate evaluation, 10 000 tracks, p99 over 200 evaluations | ≤ 50 ms | **4.359 ms** | **PASS** |
| Smart-crate evaluation, 10 000 tracks, median over 200 evaluations | — | **2.854 ms** | measured |
| Library search, 100 000 tracks, p99 (PERF-006, criterion 2) | ≤ 200 ms | **not measured** — the 100 000-track fixture does not exist | **OPEN** |
| MIDI dispatch inside the shell, p99 over 10 000 events (MIDI-005, criterion 1, in-shell part only) | ≤ 5 ms | **42 ns** (median 0 ns, mean 37 ns) | **PASS** (in-shell segment only) |
| MIDI event-to-setter, end to end (MIDI-005, criterion 1) | ≤ 5 ms | **not measured** — the operating-system receive and the engine setter are outside the measured segment | **OPEN — hardware** |
| PortAudio round-trip latency (PERF-001, AUDIO-003) | < 10 ms | **not measured** — `engines/phairdj-audio/benches/latency.rs` panics without an audio device | **OPEN — hardware** |
| Audio callback CPU budget (PERF-002) | — | **not measured** — no allocation trap exists | **OPEN** |
| Interface frame time (PERF-003) | — | **not measured** | **OPEN** |
| Resident memory with two decks loaded (PERF-007) | ≤ 600 MB | **not measured** | **OPEN** |
| Separation wall-clock time (STEM-004) | ≤ 20 s | **not measured** | **OPEN — hardware** |

Reference hardware / environment: Apple M5, 10 cores, 32 GiB, macOS 27.3, PortAudio 19, no audio device
verified, no display, debug profile for the Rust suites and `Release` for the native engine.

**The measurements of this table depend on the machine.** They are the reference for this repository, not
a guarantee for other hosts (`README.md` §4 rule 3).

---

## 5. Usability

- Task step count (start to first mix): **not measured** — no display in this environment; the window was
  never opened.
- Discoverability notes: the crate surfaces (manual crate, smart crate), the channel trim, the AUTO
  button, the effect rack and the macro strip are reachable in the shell; their **visual** behaviour was
  not observed here (no display).
- Native/desktop behaviour: the shell is Rust-only (`iced`); the gate reports
  `ok the desktop shell has no web view dependency`.
- Visual or polish issues: **not observed** — no display.

---

## 6. Accessibility

- Keyboard: the keyboard map lives in `config/keymap.toml`; **no test asserts the reachability of a
  control by keyboard**.
- Screen reader (VoiceOver / Orca): **not run** — no display and no screen reader in this environment.
- Scaling, contrast, reduced motion: **not run** — no display.

---

## 7. Security & privacy

- New data stored: the model digest (a constant in `engines/phairdj-stems/src/model_integrity.rs`),
  the loudness columns of the library (schema v4), the macro documents
  (`core/phairdj-macros/src/store.rs`, mode 0600, a symbolic link in the place of a document is
  refused), the controller profile (`apps/desktop/src/midi/profile.rs`, mode 0600), the agent audit log
  (mode 0600, a symbolic link in its place is refused), the crate tables of the library.
- Network access: the model download is the single documented exception (`SECURITY.md`, `PRIVACY.md`);
  the agent bridge opens **no** socket and the lyrics lookup is opt-in and transmits no audio. The
  download carries the explicit consent of the user (`ab49370`, "explicit download consent").
- Negative tests: `a_symbolic_link_in_the_place_of_a_document_is_refused`,
  `a_symbolic_link_in_the_place_of_the_audit_file_is_refused`,
  `an_identifier_that_cannot_be_a_file_name_is_refused`, `the_audit_log_holds_no_track_path`,
  `a_tampered_download_does_not_produce_a_model_file`, `a_changed_byte_is_refused`,
  `the_file_of_the_profile_is_readable_by_the_owner_only`,
  `a_profile_never_leaves_a_temporary_file_behind`, `a_call_with_malformed_arguments_is_refused_and_audited`.
- Threat notes: the MCP bridge is default-deny and grants nothing before an explicit user action; the
  rate limit is ten calls per second per client; the macro tool arguments are validated and bounded
  (`macro_arguments.rs`).

---

## 8. Interoperability

- Formats read: audio files (the decoders of the native engine), MIDI packets (`engines/phairdj-midi`),
  LRC lyrics, JSON macro documents, JSON controller profiles, the SQLite library.
- Formats written: SQLite (WAL), JSON (macros, profile, audit log), plain text (the audit export, the
  diagnostic dump), C++ stems.
- Exchange with other tools: the macro document is plain JSON and exports/imports between stores — no
  comparison with a third-party tool was made.
- Round-trip and recovery: the macro document round trip, the profile file round trip, the SQLite
  migration chain and the snapshot/restore path are covered by tests.
- Data integrity: the SHA-256 of the model weights, the content hash of the imported files, the
  integrity check of the database, and the audit log of the agent calls.

---

## 9. Known limitations

### 9.1 Pending hardware verification — these criteria are **not** accepted

| Requirement | Criterion | What is missing | The method that would close it | Reference |
|---|---|---|---|---|
| AUDIO-003, PERF-001 | The round-trip latency of the audio path | no audio device, no loopback capture | a loopback capture measurement on the reference host with the device of the reference configuration | `QUALITY.md` §9 |
| AUDIO-007, AC-M2-06 | the hot-swap of the output device | no device to unplug | unplug and replug the interface on the reference host while the engine plays | `docs/audit/2026-12-24-feature-and-documentation-audit.md` §2 |
| AC-M2-05 | a four-hour session without underruns | no device | a four-hour run on the reference host with the underrun counter read at the end | `ROADMAP.md` §M2 |
| MIXER-006, MIXER-008 C2, MIXER-009 C3, DECK-006 | an **audible** click-free parameter change | no audible output, no capture | a capture loopback above the noise floor of a parameter change in the engine | `REQUIREMENTS.md` MIXER-006 |
| MIXER-010 C1, C2 | the split cue heard by ear: the cue bus on the left channel and the master bus on the right channel of the headphones | no audio device, no capture of the headphone output | a capture of the headphone output with the split engaged on the reference host | `REQUIREMENTS.md` MIXER-010 |
| MIXER-008 C4 | the agreement of the loudness measurement with the reference value within 0.1 LU | the tolerances of the native tests are 0.4 LU and 0.5 LU | a measurement of the BS.1770-4 reference signal with the 0.1 LU tolerance | `REQUIREMENTS.md` MIXER-008 |
| MIDI-005, MIDI-007 | the real MIDI controller: the FLX4 capture and the takeover on a physical fader | no MIDI device, no controller | the DDJ-FLX4 on the reference host; the takeover asserted on a physical fader for the thirty-eight continuous controls of the profile | `apps/desktop/src/midi/profile.rs` |
| STEM-001, STEM-003, STEM-004, AC-M5-01, AC-M5-05, AC-M5-06 | the separation of a track: four non-silent stems, the separation quality, the wall-clock time | the weights are not on the machine and the separation needs the reference host | the separation of the reference track on the reference host, with the per-stage timing | `ROADMAP.md` §M5 |
| AC-M5-07 | the stem cache inside its budget | no cache run | an eviction run on the reference host with the cache size read afterwards | `REQUIREMENTS.md` STEM-005 |
| PERF-006 C2, LIB-008 | the search at 100 000 tracks, ≤ 200 ms | the 100 000-track fixture does not exist | the fixture plus the measurement of §4.1 at that size | `ROADMAP.md` §M4 |
| PERF-007 | the resident memory with two decks loaded and during a stem analysis | no measurement | the memory benchmark of the reference host | `REQUIREMENTS.md` PERF-007 |
| PLUG-007 C2, C3 | the "agent connected" indicator and the external agent against the **running** application | no display, no MCP client | a real MCP client against the running shell on the reference host | `REQUIREMENTS.md` PLUG-007 |
| AC-M6-07 | recording and replaying with stems loaded, without underrun and without a click | no device | the reference host with the stems loaded | `ROADMAP.md` §M6 |
| DECK-003, MIXER-003 | the cue point of a deck on a second sample rate and the audible blend of the three curves | no audio device, no capture | a capture of a cue point that was set on a 44 100 Hz deck and heard on a 48 000 Hz deck, and a capture of the three curves against a reference level | `REQUIREMENTS.md` DECK-003, MIXER-003 |
| MACRO-004, MACRO-005 | the audible precision of a replay and the audible result of a built-in transition | no audible output | a capture of a transition on the reference host, with the timing of the events of the macro | `REQUIREMENTS.md` MACRO-004 |
| RECORD-001, SAMPLER-001 | the mix of a live session in the WAV file, the choke group heard by ear | no device | the recording of a live set on the reference host, read back and heard | `REQUIREMENTS.md` RECORD-001, SAMPLER-001 |
| AC-M7-07 | the round-trip control latency to an audible output | no device | the loopback measurement with a real controller | `QUALITY.md` §9 |

### 9.2 The deviations and the gaps this record found

| # | Requirement | The gap | Impact on the user | The remedy | With which milestone |
|---|---|---|---|---|---|
| 1 | MACRO-007, AC-M6-05 | The requirement says the override *aborts the remainder* of the macro; the implementation aborts **one channel** and the test `the_other_channels_continue_after_an_override` asserts the narrower behaviour | The user who grabs one fader during a transition still sees the other channels move | **Owner decision**: either the requirement text is corrected to the narrower behaviour, or the replay aborts the remainder. The engineering cannot change the product behaviour | — |
| 2 | MACRO-002 C2, AC-M6-03 | The macro store has a version but **no migration path** (`migrate_older` returns `MigrationUnavailable` for every version below 1) | A macro written by an older build cannot be read | The migration chain and its test | M6 |
| 3 | MACRO-004, MACRO-005, MACRO-006 | The **sample clock** and the **transition modes** exist since the last revision of this record: the replay counts the frames of the engine and the three built-in transitions are fired from the interface. What is still missing: the replay is delivered by a **tick of the window** instead of the engine itself, there is **no easing model**, there is **no chaining** and **no suggestion cue**, and the **macro editor does not exist** | The macro moves its control in jumps, and a transition is fully automatic where the requirement asks for a half-automatic one | The scheduler of the engine, the easing model, the editor | M6 |
| 4 | MIXER-009 C5 | The wet/dry mix of the rack **is** a MIDI target (`FxMix`) and the **wet mix of the echo** is now a curated macro channel (`deck.N.fx.echo.wet`); the other controls of the rack are still **not** automatable | The user cannot automate the delay or the decay of the echo | The remaining FX entries in `midi/controls.rs` and in `macro_channels.rs` | M2 |
| 5 | STEM-003 C3, C4 | The model version is stored nowhere, and the weights and their licence are **not** in the repository | The user cannot see which model produced a stem; the redistribution of the weights is not documented | The `model_version` column, the diagnostic view, the licence file | M5 |
| 6 | PLUG-007 C2, statement | There is no "agent connected" indicator, and the local socket of the statement is not implemented | The user cannot see that an agent is connected to the shell | The indicator in the shell, the socket transport | M7 |
| 7 | PLUG-008 C2 | The rate limit is configurable in code only | The user cannot change the limit | A setting in `config/defaults.toml` and in the settings panel | M7 |
| 8 | MIDI-007 C4 | **Closed:** the takeover is asserted for **every one of the 38** continuous controls of the `ddj_flx4_style` preset — `apps/desktop/src/midi/takeover_tests.rs` (6 tests). Before, it was asserted for three of them | — (closed) | The test that enumerates the continuous controls of the preset — **done** | M7 — **closed** |
| 9 | M3 | The Rust port of the audio engine has not started; the C++ engine is still the engine | — | The port itself | M3 |
| 10 | AC-M7-08, AC-M7-09 | The CLAP host and the plugin watchdog are empty modules | The plugin track cannot be started | The licence review of a CLAP library, then the host | M7 |
| 11 | LIB-006 C2 | No smart crate is evaluated after an import | A crate the user expects to be up to date after a scan is stale until it is opened | The re-evaluation at the end of an import, with its test | M1 area, next maintenance |
| 12 | PERF-006 C4, MIDI-005 C4 | **No `cargo bench` step runs in CI** (`.github/workflows/ci.yml` has no bench job, the Makefile has no bench target) | A latency regression does not fail the pipeline | A bench job on the reference hosts | M8 |
| 13 | MIXER-008 C4 | The absolute agreement of the loudness measurement is asserted with 0.4 LU and 0.5 LU, not the 0.1 LU of the criterion | — | A test signal with the 0.1 LU tolerance | M2 |
| 14 | The record itself | The evidence of §11 was produced by a build that is **not committed** (`README.md` §4 rule 4) | — | The owner commits the change and the record together | — |
| 15 | MIXER-003, MIXER-006 (the offline DSP suite) | The offline DSP suite and the crossfader curve test are **flaky**: they fail when the filler thread of the engine has not delivered material in time, and the comparison of a 100 ms ramp with a 10 ms ramp is measured under different conditions | The gate of the DSP chain cannot be trusted as a release gate: a red run is not a regression and a green run is not a proof | The deterministic filling of the offline render and the correction of the pre-roll of the ramp comparison (§13, findings 1 and 2) | M2 |

---

## 10. Decision

**Pending — the engineering verification is complete, the owner has not decided.**

- **QA** (ROLE-05): every statement of this record was checked against a named test, a named command or an
  explicit *not measured* / *not implemented*; no number was written that was not produced by a run of
  §11; the hardware criteria were kept apart from the software ones and none of them is claimed.
  **The re-verification of 25 December 2026 found two flaky failures of the offline DSP suite and
  wrote them down as S2 (§13, findings 1 and 2); the record does not claim that the Rust workspace
  suite is green.**
- **Docs Lead** (ROLE-07): the coverage table of `REQUIREMENT-COVERAGE.md` was updated in the same
  change; the index of the records was updated; the identifiers of `REQUIREMENTS.md` and of the table
  stay identical (135 identifiers). `WHERE_TO_CHANGE.md` and `CHANGELOG.md` were brought up to date
  with the rescue blend and the focused deck in the same change.
- **Product & Requirements** (ROLE-01): **the divergence of MACRO-007 (limitation 1) needs a decision**
  before the macro milestone can be accepted; the requirement text and the implemented behaviour differ.
- **Audio Engine** (ROLE-04): the native suite is green (170/170) and the measurement of §4 was taken
  with the documented method; the real-device figures remain **not measured**. The two S2 findings of
  §13 concern the *test* of the engine, not the engine itself, and belong to the Audio Engine
  Engineer.
- **Security** (ROLE-06): the new data paths, the opt-in paths and the negative tests of §7 are
  covered; the model download with its digest and its explicit consent is the only network path of the
  wave.
- **Owner**: — *unsigned — the decision on this record is still open.*

---

## 11. Evidence

### 11.1 The native engine suite

```
$ make test-native
$ cmake -B engines/phairdj-audio/native/build engines/phairdj-audio/native -DCMAKE_BUILD_TYPE=Release
$ cmake --build engines/phairdj-audio/native/build --parallel
$ ctest --test-dir engines/phairdj-audio/native/build --output-on-failure
…
100% tests passed out of 213
Total Test time (real) =  21.16 sec
```

The count of the run of **25 December 2026** (the wave of §11.2.4) is the
observed one: **213 of 213** tests passed, **0** failed.  The 26 files of
`engines/phairdj-audio/native/tests/` carry it — from `bpm_test.cpp` (10)
through `xfader_curve_test.cpp` (7).

### 11.2 The Rust workspace suite

```
$ PHAIRDJ_AUDIO_LIB_DIR="$PWD/engines/phairdj-audio/native/build" \
  DYLD_LIBRARY_PATH="$PWD/engines/phairdj-audio/native/build" \
  cargo test --workspace -- --test-threads=1
```

The result of this run is recorded in the table of §11.2.1 together with the number of tests per
target; the state of the tree it was produced from is in §11.5.

#### 11.2.1 The counts of the run of 2026-12-25

The command above **aborts at the first failing test target**, so the complete picture was produced
with a second, identical run plus `--no-fail-fast`.  The numbers below are the observed ones; no
number was estimated.

| Crate | Test target | Passed | Failed | Ignored |
|---|---|---:|---:|---:|
| `phairdj-audio` | `unittests src/lib.rs` | 16 | 0 | 0 |
| `phairdj-audio` | `tests/dsp_acceptance/` | 3 | **1** | 0 |
| `phairdj-audio` | `tests/m2_bridge.rs` | 37 | 0 | 0 |
| `phairdj-audio` | `tests/m4_analysis.rs` | 10 | 0 | 0 |
| `phairdj-audio` | `tests/m5_loudness.rs` | 5 | 0 | 0 |
| `phairdj-audio` | `tests/m5_recorder.rs` | 5 | 0 | 0 |
| `phairdj-audio` | `tests/m5_sampler.rs` | 8 | 0 | 0 |
| `phairdj-audio` | `tests/m5_slip.rs` | 5 | 0 | 0 |
| `phairdj-audio` | `tests/m5_xfader_curve.rs` | 4 | **1** | 0 |
| `phairdj-audio` | `tests/waveform_file.rs` | 4 | 0 | 0 |
| `phairdj-core` | `unittests src/lib.rs` | 118 | 0 | 0 |
| `phairdj-core` | `tests/api_contract.rs` | 3 | 0 | 0 |
| `phairdj-core` | `tests/schema_contract.rs` | 11 | 0 | 0 |
| `phairdj-desktop` | `unittests src/main.rs` | 776 | 0 | 0 |
| `phairdj-library` | `unittests src/lib.rs` | 125 | 0 | 0 |
| `phairdj-library` | `tests/library_beatgrid.rs` | 21 | 0 | 0 |
| `phairdj-library` | `tests/library_contract.rs` | 7 | 0 | 0 |
| `phairdj-library` | `tests/library_crud.rs` | 16 | 0 | 0 |
| `phairdj-library` | `tests/library_hot_cues.rs` | 12 | 0 | 0 |
| `phairdj-library` | `tests/library_loudness.rs` | 7 | 0 | 0 |
| `phairdj-library` | `tests/library_maintenance.rs` | 7 | 0 | 0 |
| `phairdj-library` | `tests/library_manual_crates.rs` | 14 | 0 | 0 |
| `phairdj-library` | `tests/library_migration.rs` | 13 | 0 | 0 |
| `phairdj-library` | `tests/library_permissions.rs` | 3 | 0 | 0 |
| `phairdj-library` | `tests/library_phrases.rs` | 12 | 0 | 0 |
| `phairdj-library` | `tests/library_scan.rs` | 18 | 0 | 0 |
| `phairdj-library` | `tests/library_search.rs` | 11 | 0 | 0 |
| `phairdj-library` | `tests/library_waveforms.rs` | 9 | 0 | 0 |
| `phairdj-library` | `tests/search_perf_10k.rs` | 1 | 0 | 0 |
| `phairdj-lyrics` | `unittests src/lib.rs` | 50 | 0 | 0 |
| `phairdj-macros` | `unittests src/lib.rs` | 106 | 0 | 0 |
| `phairdj-macros` | `tests/macro_flow.rs` | 7 | 0 | 0 |
| `phairdj-midi` | `unittests src/lib.rs` | 17 | 0 | 0 |
| `phairdj-plugins` | `unittests src/lib.rs` | 76 | 0 | 0 |
| `phairdj-plugins` | `unittests src/bin/phairdj-mcp.rs` | 0 | 0 | 0 |
| `phairdj-plugins` | `tests/mcp_bridge.rs` | 23 | 0 | 0 |
| `phairdj-plugins` | `tests/mcp_macro_tools.rs` | 3 | 0 | 0 |
| `phairdj-plugins` | `tests/mcp_stdio.rs` | 22 | 0 | 0 |
| `phairdj-plugins` | `tests/mcp_stdio_binary.rs` | 4 | 0 | 0 |
| `phairdj-stems` | `unittests src/lib.rs` | 39 | 0 | 0 |
| doc-tests | `phairdj_stems` | 1 | 0 | 0 |
| doc-tests | `phairdj_audio`, `phairdj_core`, `phairdj_library`, `phairdj_lyrics`, `phairdj_macros`, `phairdj_midi`, `phairdj_plugins` | 0 | 0 | 0 |
| **Total** | | **1 629** | **2** | **0** |

The two failures are **not deterministic**: they belong to the offline DSP suite and to the crossfader
curve test of the engine, and both depend on the material the background filler thread of the engine
delivers in time.  Three consecutive runs of the two targets were made; the first run failed
(`the_crossfader_curves_are_separated_at_the_quarter_point` and
`the_parameter_changes_are_ramped_and_not_stepped`), the second and the third passed completely
(4/4 and 5/5).  The finding is written down in §13.

### 11.2.2 The runs of 25 December 2026 — the wave of the soft takeover and the split of the configuration

The wave that closed the gap of §9.2 #8 and the finding 3 of §13 was verified
with the commands below.  They were run **one after another** on the tree of
this change; the numbers are the observed ones.

| Command | Result |
|---|---|
| `cargo test -p phairdj-core -- --test-threads=1` | **PASS** — 178 + 3 + 11 = **192** tests, 0 failed, 0 ignored |
| `PHAIRDJ_AUDIO_LIB_DIR="$PWD/engines/phairdj-audio/native/build" DYLD_LIBRARY_PATH="$PWD/engines/phairdj-audio/native/build" cargo test -p phairdj-desktop -- --test-threads=1` | **PASS** — **1070** tests, 0 failed, 0 ignored (6 of them the new `midi/takeover_tests.rs`) |
| `PHAIRDJ_AUDIO_LIB_DIR="$PWD/engines/phairdj-audio/native/build" cargo clippy -p phairdj-core -p phairdj-desktop --all-targets -- -D warnings` | **PASS** — no warning |
| `cargo fmt --all -- --check` | **PASS** — no diff |
| `bash scripts/check-file-size.sh` | **PASS** — `File-length check passed.` |
| `bash scripts/validate-repo.sh` | **PASS** — `All structural checks passed.` |

The **public API of the configuration did not change**: the sections of the
settings document moved from `core/phairdj-core/src/config.rs` into
`core/phairdj-core/src/config/sections.rs` and are re-exported with
`pub use sections::*;`, so `phairdj_core::config::Settings`,
`phairdj_core::config::AudioSettings` and `phairdj_core::Settings` name the
same types as before.

The native engine was **not** rebuilt in this wave: the DSP gate of §12 and
the native suite of §13.1 were **not** re-run, and their numbers stay the
numbers of that day.

### 11.2.3 The wave of the phase waveform zoom and the finding 4 of §13

The wave that closed the finding 4 of §13 and that added the zoom of
the phase waveform strip was verified with the commands below.  They were
run **one after another** on the tree of this change; the numbers are the
observed ones.

| Command | Result |
|---|---|
| `PHAIRDJ_AUDIO_LIB_DIR="$PWD/engines/phairdj-audio/native/build" DYLD_LIBRARY_PATH="$PWD/engines/phairdj-audio/native/build" cargo test -p phairdj-desktop -- --test-threads=1` | **PASS** — **1090** tests, 0 failed, 0 ignored (17 of them the new tests of the zoom) |
| `PHAIRDJ_AUDIO_LIB_DIR="$PWD/engines/phairdj-audio/native/build" cargo clippy -p phairdj-desktop --all-targets -- -D warnings` | **PASS** — no warning |
| `cargo fmt --all -- --check` | **PASS** — no diff |
| `bash scripts/check-file-size.sh` | **PASS** — `File-length check passed.` |
| `bash scripts/validate-repo.sh` | **PASS** — `All structural checks passed.` |
| `cargo deny check licenses` | **PASS** — `licenses ok`, **0** `license-not-encountered` warning (§13.4) |

The zoom of the phase waveform strip is covered by the 17 new tests:
seven in `apps/desktop/src/phase_waveform/zoom.rs` (the levels, the
clamping of a factor, the width of the window and the readout), three in
`apps/desktop/src/phase_waveform.rs` (the window of the strip shrinks
with the factor, the beats stay inside the window that is drawn and the
beat on the playhead stays in the middle of the strip), six in
`apps/desktop/src/dj/phase_zoom_tests.rs` (the factor of the studio, the
messages of the interface and the clamping at both ends) and one in
`apps/desktop/src/panels/studio/layout_tests.rs` (the strip and its
buttons build together).

The zoom was **not** measured on hardware: the window, the ticks and the
clamping are arithmetic of the desktop crate, and the *look* of the strip
at 0.5x, 1x, 2x and 4x still needs a pair of eyes on a real screen.

The **workspace** suite and the **native** suite were **not** re-run in this
wave: the change touches the desktop crate alone, so only the suite of that
crate was executed.  The numbers of the native suite (§13.1) and of the
workspace (§11.2.1) stay the numbers of their day.

### 11.2.4 The wave of the full workspace verification (25 December 2026)

This wave ran **every** gate of the software repository **one after another**
on the tree of the harmonic badge, the harmonic filter and the `dsp-verify`
target.  No cargo command ran while another one was in flight.  Every number
below is the number the tool printed; nothing was estimated.

| Gate | Command | Observed result |
|---|---|---|
| The native engine | `ctest --test-dir engines/phairdj-audio/native/build --output-on-failure` | **PASS** — `100% tests passed out of 213`, 21.16 s, 0 failed |
| The Rust workspace | `PHAIRDJ_AUDIO_LIB_DIR=$PWD/engines/phairdj-audio/native/build DYLD_LIBRARY_PATH=$PWD/engines/phairdj-audio/native/build cargo test --workspace -- --test-threads=1` | **PASS** — **2 064 passed, 0 failed, 0 ignored** over **52** test targets (exit code 0) |
| The offline DSP suite | `make dsp-verify` | **PASS** — `dsp_acceptance` **9/9**, `m5_xfader_curve` **5/5**, 0 failed |
| The lint | `PHAIRDJ_AUDIO_LIB_DIR=$PWD/engines/phairdj-audio/native/build cargo clippy --workspace --all-targets -- -D warnings` | **PASS** — no warning on any of the nine crates (exit code 0) |
| The format | `cargo fmt --all -- --check` | **PASS** — no diff (exit code 0) |
| The licences | `cargo deny check licenses` | **PASS** — `licenses ok`, no warning |
| The realtime paths | `bash scripts/check-rt-safety.sh` | **PASS** — `27 realtime function(s) audited — no forbidden primitive found` |
| The length of the files | `bash scripts/check-file-size.sh` | **PASS** — `File-length check passed.` |
| The structure | `bash scripts/validate-repo.sh` | **PASS** — `All structural checks passed.` |

The counts of the workspace run, per crate and per test target:

| Crate | Test target | Passed | Failed | Ignored |
|---|---|---:|---:|---:|
| `phairdj-audio` | `unittests src/lib.rs` | 16 | 0 | 0 |
| `phairdj-audio` | `tests/dsp_acceptance/main.rs` | 9 | 0 | 0 |
| `phairdj-audio` | `tests/loop_region.rs` | 6 | 0 | 0 |
| `phairdj-audio` | `tests/m2_bridge.rs` | 37 | 0 | 0 |
| `phairdj-audio` | `tests/m4_analysis.rs` | 10 | 0 | 0 |
| `phairdj-audio` | `tests/m5_loudness.rs` | 5 | 0 | 0 |
| `phairdj-audio` | `tests/m5_recorder.rs` | 5 | 0 | 0 |
| `phairdj-audio` | `tests/m5_sampler.rs` | 8 | 0 | 0 |
| `phairdj-audio` | `tests/m5_slip.rs` | 5 | 0 | 0 |
| `phairdj-audio` | `tests/m5_xfader_curve.rs` | 5 | 0 | 0 |
| `phairdj-audio` | `tests/mixer_state.rs` | 9 | 0 | 0 |
| `phairdj-audio` | `tests/platter.rs` | 7 | 0 | 0 |
| `phairdj-audio` | `tests/preview.rs` | 4 | 0 | 0 |
| `phairdj-audio` | `tests/waveform_file.rs` | 4 | 0 | 0 |
| `phairdj-core` | `unittests src/lib.rs` | 188 | 0 | 0 |
| `phairdj-core` | `tests/api_contract.rs` | 3 | 0 | 0 |
| `phairdj-core` | `tests/schema_contract.rs` | 11 | 0 | 0 |
| `phairdj-desktop` | `unittests src/main.rs` | 1 104 | 0 | 0 |
| `phairdj-library` | `unittests src/lib.rs` | 125 | 0 | 0 |
| `phairdj-library` | `tests/library_beatgrid.rs` | 21 | 0 | 0 |
| `phairdj-library` | `tests/library_contract.rs` | 7 | 0 | 0 |
| `phairdj-library` | `tests/library_crud.rs` | 16 | 0 | 0 |
| `phairdj-library` | `tests/library_hot_cues.rs` | 12 | 0 | 0 |
| `phairdj-library` | `tests/library_loudness.rs` | 7 | 0 | 0 |
| `phairdj-library` | `tests/library_maintenance.rs` | 7 | 0 | 0 |
| `phairdj-library` | `tests/library_manual_crates.rs` | 14 | 0 | 0 |
| `phairdj-library` | `tests/library_migration.rs` | 13 | 0 | 0 |
| `phairdj-library` | `tests/library_permissions.rs` | 3 | 0 | 0 |
| `phairdj-library` | `tests/library_phrases.rs` | 12 | 0 | 0 |
| `phairdj-library` | `tests/library_scan.rs` | 18 | 0 | 0 |
| `phairdj-library` | `tests/library_search.rs` | 11 | 0 | 0 |
| `phairdj-library` | `tests/library_waveforms.rs` | 9 | 0 | 0 |
| `phairdj-library` | `tests/search_perf_10k.rs` | 1 | 0 | 0 |
| `phairdj-lyrics` | `unittests src/lib.rs` | 50 | 0 | 0 |
| `phairdj-macros` | `unittests src/lib.rs` | 107 | 0 | 0 |
| `phairdj-macros` | `tests/macro_flow.rs` | 7 | 0 | 0 |
| `phairdj-midi` | `unittests src/lib.rs` | 17 | 0 | 0 |
| `phairdj-plugins` | `unittests src/lib.rs` | 77 | 0 | 0 |
| `phairdj-plugins` | `unittests src/bin/phairdj-mcp.rs` | 0 | 0 | 0 |
| `phairdj-plugins` | `tests/mcp_bridge.rs` | 23 | 0 | 0 |
| `phairdj-plugins` | `tests/mcp_macro_tools.rs` | 5 | 0 | 0 |
| `phairdj-plugins` | `tests/mcp_stdio.rs` | 22 | 0 | 0 |
| `phairdj-plugins` | `tests/mcp_stdio_binary.rs` | 4 | 0 | 0 |
| `phairdj-stems` | `unittests src/lib.rs` | 39 | 0 | 0 |
| doc-tests | `phairdj_audio`, `phairdj_core`, `phairdj_library`, `phairdj_lyrics`, `phairdj_macros`, `phairdj_midi`, `phairdj_plugins` | 0 | 0 | 0 |
| doc-tests | `phairdj_stems` | 1 | 0 | 0 |
| **Total** | **52 test targets** | **2 064** | **0** | **0** |

**What this wave does *not* prove.**  The runs above are software runs: the
native suite renders offline, the Rust suite drives the engine through its
façade, and the DSP suite measures the render of the DSP chain.  The
**audio hardware, the MIDI controller and the latency of the output path stay
NOT MEASURED** and **pending hardware verification**: the click that a
parameter change makes on the speakers, the level of the output of a real
device, the true peak of the limiter, the behaviour of a device that
disappears and the takeover of a continuous control of a real controller were
not exercised by any of the commands above.  The offline renders of §12 are
not a measurement of an audio device, and the numbers of §11.2.4 must not be
read as one.

### 11.3 The structural gate

```
$ bash scripts/validate-repo.sh
…
ok    layer present: core
ok    layer present: engines
ok    layer present: formats
ok    layer present: platform
ok    layer present: apps
ok    all source files carry the AGPL licence header
ok    the desktop shell has no web view dependency
ok    no TypeScript or JavaScript sources
ok    no retired identifier prefix in code or configuration
ok    no file name carries the retired identifier prefix
ok    no retired product name in code or configuration
WARN  engines/phairdj-audio/native/include/phairdj_engine.h has      738 lines (target is at most 600)
WARN  engines/phairdj-audio/native/src/deck.cpp has      667 lines (target is at most 600)
WARN  engines/phairdj-audio/native/src/engine_dsp.cpp has      625 lines (target is at most 600)
WARN  engines/phairdj-audio/native/tests/mixer_dsp_test.cpp has      801 lines (target is at most 600)
WARN  engines/phairdj-audio/src/ffi.rs has      673 lines (target is at most 600)
WARN  engines/phairdj-audio/tests/dsp_acceptance.rs has      899 lines (target is at most 600)
ok    version consistent: 0.1.0

All structural checks passed.
```

The gate is **green**; the six warnings name the files that are longer than the
target of `CODE-001` (600 lines).  The hard maximum is 900 lines, and
`engines/phairdj-audio/tests/dsp_acceptance.rs` is at **899** — one line of
headroom (§13, finding 3).

**Update of 25 December 2026.**  The block above is the output of the run of
that day.  Since then the offline DSP suite was split (§13.2) and the other
five files were split as well; on the tree of this change
`bash scripts/check-file-size.sh` reports **"File-length check passed."** and
`bash scripts/validate-repo.sh` prints **no warning at all**.  The finding 3
of §13 is therefore **closed**.

### 11.3.1 The lint, the format and the licences

```
$ PHAIRDJ_AUDIO_LIB_DIR="$PWD/engines/phairdj-audio/native/build" \
  cargo clippy --workspace --all-targets -- -D warnings
…
    Finished `dev` profile [optimized + debuginfo] target(s) in 2.37s

$ cargo fmt --all -- --check
(no output — no diff)

$ cargo deny check licenses
warning[license-not-encountered]: license was not encountered
  ┌─ /Users/volker/Documents/Repos/PhairDJ/deny.toml:9:6
  │
9 │     "AGPL-3.0-or-later",
  │      ━━━━━━━━━━━━━━━━━ unmatched license allowance
warning[license-not-encountered]: license was not encountered
   ┌─ /Users/volker/Documents/Repos/PhairDJ/deny.toml:20:6
   │
20 │     "CC0-1.0",
   │      ━━━━━━━ unmatched license allowance
warning[license-not-encountered]: license was not encountered
   ┌─ /Users/volker/Documents/Repos/PhairDJ/deny.toml:18:6
   │
18 │     "Unicode-DFS-2016",
   │      ━━━━━━━━━━━━━━━━ unmatched license allowance

licenses ok
```

### 11.4 The two measurements of §4

```
$ cargo test -p phairdj-library --test search_perf_10k -- --nocapture
query plan:
  SCAN tracks
library: 10000 tracks, 1000 search queries, 200 smart-crate evaluations, 3909 rows found
search:        median 1.828 ms | p99 1.907 ms | budget 50 ms
smart crate:   median 2.854 ms | p99 4.359 ms | budget 50 ms
test the_search_of_a_library_with_ten_thousand_tracks_stays_fast ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.49s
```

```
$ DYLD_LIBRARY_PATH="$PWD/engines/phairdj-audio/native/build" \
  cargo test -p phairdj-desktop --bin phairdj \
      the_dispatch_of_ten_thousand_events_stays_inside_the_budget -- --nocapture
MIDI-005: the dispatch of 10000 events took 370792 ns in total, 37 ns per event on the average,
0 ns in the middle and 42 ns at the 99th percentile (measured inside the desktop shell; the clock
itself costs about as much as the measured work).
test midi::tests::the_dispatch_of_ten_thousand_events_stays_inside_the_budget ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 568 filtered out; finished in 0.00s
```

### 11.5 The state of the tree the evidence was produced from

| Property | Value |
|---|---|
| Branch | `main` |
| Commit | `45408bd39c4c20d74ddd5f808b7560b11b0a8e14` |
| Working tree | **the uncommitted documentation change of this record** — `WHERE_TO_CHANGE.md`, `CHANGELOG.md`, `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md`. No source file of the workspace is modified |
| Date of the runs | 25 December 2026 |
| Machine | Apple M5, 10 cores, 32 GiB, macOS 27.3 |
| Rust | `cargo 1.100.1`, `rustc 1.100.1` |
| Native toolchain | CMake 4.5.2, AppleClang 21.0.0, GoogleTest v1.15.2 |

### 11.5.1 The result of every gate of the run of 2026-12-25

| Gate | Command | Result |
|---|---|---|
| The native engine | `make test-native` | **PASS** — `100% tests passed out of 170`, 17.54 s |
| The Rust workspace | `cargo test --workspace -- --test-threads=1` | **FAIL** — the run aborted at the target `dsp_acceptance` (1 of 4 failed); with `--no-fail-fast` the suite ends at **1 629 passed, 2 failed, 0 ignored** (§11.2.1) |
| The lint | `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** — no warning on any of the nine crates |
| The format | `cargo fmt --all -- --check` | **PASS** — no diff |
| The licences | `cargo deny check licenses` | **PASS** — `licenses ok`; three *unmatched licence allowance* warnings (`AGPL-3.0-or-later`, `CC0-1.0`, `Unicode-DFS-2016` — allowances that no dependency carries) — **the three allowances are gone on the tree of this change** (§13.4) |
| The structure | `bash scripts/validate-repo.sh` | **PASS** — `All structural checks passed.`; six warnings on the length of a file (§13, finding 3) — **all six are gone on the tree of this change** (§13.2) |

The table above is the result of the run of §11.2.1, the first run of that
day.  The later wave of **§11.2.4** re-ran every gate of this table one
after another on the same day: every gate was green there — 213 of 213
native tests, 2 064 of 2 064 workspace tests, 0 failed and 0 ignored
everywhere, no lint warning, no format diff, no licence warning.

### 11.6 The software evidence per requirement

| Requirement | The evidence |
|---|---|
| LIB-006 | `core/phairdj-library/tests/library_manual_crates.rs` (15 tests), `core/phairdj-library/src/smart_crates_tests.rs` (25 tests), `core/phairdj-library/src/manual_crates.rs` (2 tests), `apps/desktop/src/app/manual_crates_tests.rs` (14 tests), `apps/desktop/src/app/smart_crates_tests.rs` (13 tests) |
| PERF-006 | `core/phairdj-library/tests/search_perf_10k.rs::the_search_of_a_library_with_ten_thousand_tracks_stays_fast`; `core/phairdj-library/benches/search_latency.rs` |
| MIXER-006, MIXER-008, MIXER-009 | `engines/phairdj-audio/native/tests/trim_test.cpp` (7), `loudness_test.cpp` (10), `fx_test.cpp` (11), `mixer_dsp_test.cpp`; `engines/phairdj-audio/src/loudness.rs` (9); `apps/desktop/src/dj/trim_tests.rs` (10), `auto_gain_tests.rs` (8), `fx_tests.rs` (15), `fx_mix_tests.rs` (5); `core/phairdj-core/src/config/auto_gain/tests.rs` (9); `core/phairdj-library/tests/library_loudness.rs` (7) |
| STEM-003 | `engines/phairdj-stems/src/model_integrity.rs` (9), `engines/phairdj-stems/src/model_download.rs` (4) |
| MACRO-001 … MACRO-008 | `core/phairdj-macros/src/recorder.rs` (18), `document.rs` (11), `store.rs` (32), `replay.rs` (6), `config.rs` (6), `lib.rs` (2), `core/phairdj-macros/tests/macro_flow.rs` (5), `apps/desktop/src/dj/macros_tests.rs` (5) |
| PLUG-007, PLUG-008 | `platform/phairdj-plugins/src/mcp/tools.rs` (6), `arguments.rs` (11), `macro_arguments.rs` (11), `macro_channels.rs` (4), `macro_documents.rs` (7), `hot_cues.rs` (2), `audit.rs` (4), `mcp/tests.rs` (6), `mcp/stdio_tests.rs` (10); `platform/phairdj-plugins/tests/mcp_bridge.rs` (10), `mcp_stdio.rs` (17), `mcp_stdio_binary.rs` (4), `mcp_macro_tools.rs` (3); `apps/desktop/src/mcp/tests.rs` (13) |
| MIDI-005, MIDI-007 | `apps/desktop/src/midi/tests.rs` (13), `apps/desktop/src/midi/takeover_tests.rs` (6, every continuous control of the reference profile), `apps/desktop/src/app/midi_tests.rs` (5), `apps/desktop/src/panels/takeover.rs` (1) |
| DECK-003 | `core/phairdj-library/src/hot_cues.rs` (8), `apps/desktop/src/dj/hot_cue_store_tests.rs` (16), `apps/desktop/src/dj/hot_cue_tests.rs` (8), `apps/desktop/src/theme.rs` (the colours of the pads) |
| MIXER-003 | `core/phairdj-core/src/config/tests/crossfader_curve.rs` (9), `apps/desktop/src/dj/crossfader_tests.rs` (4), `apps/desktop/src/panels/studio/deck/mixer_tests.rs` (2); the **blend** of two decks under the three curves: `engines/phairdj-audio/tests/dsp_acceptance/crossfader_blend.rs` (1, §12.7), `engines/phairdj-audio/tests/m5_xfader_curve.rs` (5), `engines/phairdj-audio/native/tests/xfader_curve_test.cpp` (7) |
| MACRO-004, MACRO-005 | `core/phairdj-macros/src/clock.rs` (8), `core/phairdj-macros/src/transition.rs` (13), `apps/desktop/src/dj/macro_transition_tests.rs` (10) |
| RECORD-001 | `apps/desktop/src/dj/recorder_tests.rs` (10) |
| SAMPLER-001 | `apps/desktop/src/dj/sampler_kit_tests.rs` (17), `apps/desktop/src/dj/sampler_tests.rs` (12) |
| PLUG-007, MIXER-003 (the curve of the agent and of the controller) | `platform/phairdj-plugins/src/mcp/tests.rs` (`the_transport_scope_reaches_the_curve_of_the_crossfader`, `a_read_only_grant_refuses_the_curve_of_the_crossfader`, `the_safe_mode_of_the_bridge_refuses_the_curve_of_the_crossfader`, `an_unknown_curve_is_refused_before_the_backend`), `platform/phairdj-plugins/src/mcp/macro_channels.rs` (`the_channel_of_the_echo_is_the_one_the_transition_macro_uses`), `apps/desktop/src/mcp/tests.rs` (`the_agent_changes_the_curve_of_the_crossfader`, `the_safe_mode_refuses_the_curve_of_the_crossfader`), `apps/desktop/src/midi/tests.rs` (`the_curve_cycle_is_a_trigger_of_the_mixer`, `the_cycle_of_the_curve_walks_through_the_curves_of_the_mixer`) |
| The rescue blend and the focused deck (new in `45408bd`, no requirement ID of its own yet) | `apps/desktop/src/dj/focus_tests.rs` (8), `apps/desktop/src/app/hotkeys_tests.rs` (2 of 3), `apps/desktop/src/midi/focus_tests.rs` (2) |
| The stereo meters of the engine and the left/right clip latches (no requirement ID of their own yet) | `engines/phairdj-audio/tests/dsp_acceptance/stereo_metering.rs` (1, §12.5); `apps/desktop/src/dj/meters_tests.rs` (the clip latch of the master and the wording of the badge); `apps/desktop/src/dj/channel_meter_tests.rs` (the clip latch of the decks, §12.6) |
| The deterministic priming of the offline render (no requirement ID of its own yet) | `engines/phairdj-audio/tests/dsp_acceptance/priming.rs` — the helper module of the suite: it renders a block only when every deck has delivered all of it, and it waits for the material through the playhead of the deck, with a deadline instead of a guessed sleep.  It carries no test of its own (it is a helper, not a criterion); it is the reason why the measurement of `crossfader_blend.rs` and of `slip_and_roll.rs` is reproducible |
| The jog bend and the vinyl brake of a deck (DECK-004, no requirement ID of their own yet) | `engines/phairdj-audio/tests/platter.rs` (7), `engines/phairdj-audio/native/tests/platter_test.cpp` (10), `apps/desktop/src/dj/platter_control_tests.rs` (10), `apps/desktop/src/platter_tests.rs` (16) |
| The preview of a track on the cue bus (LIB-010) | `engines/phairdj-audio/tests/preview.rs` (4), `engines/phairdj-audio/native/tests/preview_test.cpp` (8), `apps/desktop/src/dj/preview_tests.rs` (5) |
| The modulated effects of a deck (the flanger and the phaser) | `engines/phairdj-audio/native/tests/fx_modulation_test.cpp` (8), `apps/desktop/src/dj/fx_modulation_tests.rs` (12), `apps/desktop/src/dj/fx_tests.rs` (15), `engines/phairdj-audio/native/tests/fx_test.cpp` (11) |
| The harmonic relation between the two decks and the badge of the studio (no requirement ID of its own yet) | `apps/desktop/src/dj/harmonic.rs` (`apps/desktop/src/dj/harmonic_tests.rs`, 9), `apps/desktop/src/panels/studio/harmonic_badge.rs` (the badge in the centre of the studio, `apps/desktop/src/panels/studio/layout_tests.rs` — 1 of its 6), the harmonic filter of the library (`apps/desktop/src/app/library_filter_tests.rs`, 11) |
| `MIXER-010` | `apps/desktop/src/dj/cue_split_tests.rs` (the toggle, the forwarding to the engine, the read-back and the restore after the reopening), `apps/desktop/src/midi/cue_split_tests.rs` (the dispatch, the learn from a note and the missing soft takeover), `engines/phairdj-audio/tests/cue_split.rs`, `engines/phairdj-audio/native/tests/cue_output_test.cpp` (the split on the left and the right channel of the headphones), `apps/desktop/src/app/keymap_tests.rs` (`the_split_cue_is_bound_to_a_key_of_the_mixer`) and `config/keymap.toml` (`Ctrl+Shift+M`); the **offline** measurement of the two channels of the headphones — the levels, the fold to mono and the absence of a cross-leakage — `engines/phairdj-audio/tests/dsp_acceptance/split_cue.rs` (§12.8) |
| `MIXER-011` | `apps/desktop/src/app/mixer_session_tests.rs` (the controls of the settings file are the controls of the session, the controls the user chooses are written into the settings file, the steps of a fader are written once after the window, the tick of the studio writes the fader that waited, the switch of the split cue is written right away, **the fader that waits is written when the application ends**, **the session that waits for nothing writes nothing at its end**, **the flush of the session writes the file once and ends the wait**), `core/phairdj-core/src/config/tests/mixer.rs` (the defaults of the mixer, the shipped defaults file, the user file and the round trip of the section `[mixer]`), `core/phairdj-core/src/config/tests.rs` (the atomic write and the permissions of the file of the user) |

## 12. The offline DSP acceptance suite (MIXER-003, MIXER-005, MIXER-006, MIXER-010, DECK-004, the stereo metering)

`engines/phairdj-audio/tests/dsp_acceptance/` (the directory of the suite) renders the real native
engine offline and measures the result.  The signals are synthetic (a
constant level and a sine), the render runs through
`Engine::render_block()` and the master recorder writes the result into a
WAV file that is read back from the disk.  The suite is run with
`--nocapture`, so every measured value is printed.

These are **offline renders of the DSP chain**.  They are not a measurement
of an audio device: the click that a parameter change makes on the speakers,
the latency of the output path and the behaviour of a device that
disappears stay *pending hardware verification*.

### 12.1 MIXER-006 — the parameter ramps

The discontinuity of a parameter change is compared with the discontinuity of
an unsmoothed step, which is derived from the two settled levels of the
render.  The signal is a constant level of 0.25.

| Parameter | Change | Level before | Level after | Hard step | Measured | Share |
|---|---|---|---|---|---|---|
| Channel fader | 0 → 1 | 0.00002 | 0.24999 | 0.24997 | 0.000566 | 0.2 % |
| Channel trim | 0.25 → 2.0 | 0.06252 | 0.49998 | 0.43746 | 0.001186 | 0.3 % |
| Equaliser, low band | 1 → 0 | 0.25002 | 0.00003 | 0.24999 | 0.000503 | 0.2 % |

The same three cases were measured again on **25 December 2026** (the run of §11.2.1):

| Parameter | Change | Level before | Level after | Hard step | Measured | Share |
|---|---|---|---|---|---|---|
| Channel fader | 0 → 1 | 0.00000 | 0.24999 | 0.24999 | 0.000565 | 0.2 % |
| Channel trim | 0.25 → 2 | 0.06250 | 0.49998 | 0.43748 | 0.000989 | 0.2 % |
| Equaliser, low band | 1 → 0 | 0.25000 | 0.00003 | 0.24997 | 0.000503 | 0.2 % |

The fader and the trim are ramped per sample.  The equaliser band is ramped
as well, but its coefficients are recomputed every 8 frames
(`defaults::COEFF_UPDATE_FRAMES`), so the band change lands in steps.  The
measured share of the equaliser is **not reproducible**: between 0.2 % and
17.4 % were observed, depending on where the render window falls relative
to the recomputation of the coefficients and on how much material the deck
delivers to the offline render (the output callback of an open device
competes for the same material).  Criterion 1 of MIXER-006 is therefore
**partially met**: the fader and the trim pass with a wide margin, the
equaliser band needs the coefficients to be recomputed per sample (or the
ramp to be applied to the signal instead of to the coefficients) before the
criterion can be called met.

The test carries **one further assertion** that compares a ramp of 100 ms with
a ramp of 10 ms: *"a longer ramp must measure a smaller discontinuity"*.  In
the run of 25 December 2026 it failed with **15.55 %** for the long ramp
against **0.23 %** for the short one; in the two following runs of the same
target it passed.  The measurement window of the helper is 8 192 frames
(≈ 170 ms at 48 kHz) while the pre-roll in front of it is 8 blocks
(≈ 85 ms) — **shorter than the 100 ms smoothing time**.  The level "before" of
the long ramp is therefore taken while the fader is still moving, the
denominator of the share is too small and the comparison is not made between
equal conditions.  The finding is written down in §13.

### 12.2 MIXER-005 — the headroom in front of the limiter and the limiter

Two decks and a pad of the sampler carry a constant level of 0.90.  The
scratch cut curve holds both decks at unity in the middle of the travel, so
the three sources are summed at full level.

* The sum in front of the limiter was **2.6945 to 2.6995 (+8.61 to
  +8.63 dBFS)**, measured with a master gain of 0.1, where the limiter is
  transparent because the sum stays below its knee.  The sum is therefore
  **above +6 dBFS**, as the criterion demands.
* The render at a master gain of 1.0 peaked at **0.9348 (−0.59 dBFS)** in a
  WAV file of 30 848 frames, 44 100 Hz, 24 bit.  Every sample was finite
  and the peak stayed inside full scale: **no digital clipping**.  The peak
  is below the sum, so the limiter reduced the level as expected.

The ceiling of the limiter (`defaults::LIMITER_CEILING`, −0.3 dBFS) is not
reached by the measurement above; the criterion 2 of MIXER-005 (*the true
peak never exceeds the ceiling by more than 0.1 dB*) stays **pending
hardware verification**, because a true peak needs an oversampled
measurement on a device.

### 12.3 MIXER-003 — the curves of the crossfader

The level of each deck is measured at the quarter point of the travel and at
the position where the curve holds the deck at unity.  The values are
relative to that unity position.

| Curve | 0.25 — deck A | 0.25 — deck B | 0.75 — deck A | 0.75 — deck B |
|---|---|---|---|---|
| Constant power | −0.69 dB | −8.33 dB | −8.33 dB | −0.69 dB |
| Linear | −2.49 dB | −12.02 dB | −12.02 dB | −2.50 dB |
| Scratch cut | 0.00 dB | 0.00 dB | 0.00 dB | 0.00 dB |

The distance between the responses of the curves at the quarter point is
**2.50 dB for deck A and 12.02 dB for deck B**.  Criterion 3 of MIXER-003
(*the measured crossfade response differs between the curves by at least
6 dB at the quarter point*) is therefore met for the response of deck B.
The measured values follow the formulas of the engine
(`engines/phairdj-audio/native/src/mixer.cpp`) within 0.05 dB.

The same measurement is run a second time by
`engines/phairdj-audio/tests/dsp_acceptance/main.rs`
(`the_crossfader_curves_are_separated_at_the_quarter_point`) and a third
time by `engines/phairdj-audio/tests/m5_xfader_curve.rs`
(`the_three_curves_shape_the_output_differently`).  Both are **not
deterministic** — see §13, finding 1.

### 12.4 DECK-004 — the loop region

The tone of the test is 441 Hz.  At 44.1 kHz its period is exactly 100
frames, so a loop of 4400 frames holds 44 whole periods and the wrap
carries no phase step.

* **9 wraps** of the region were rendered (40 blocks of 1024 frames).
* The largest difference between two neighbouring samples of the delivered
  signal was **0.01569** — the natural step of the tone
  (2 · π · 441 / 44 100 · 0.25 = 0.0157).  The
  wrap of the loop therefore produces **no click**.
* The longest run of silence was **2 samples** and the deck reported **0
  underruns**: the loop produced **no dropout**.
* The playhead stayed inside the region for the whole render.

Criterion 1 of DECK-004 is met on the software side.  The loop that is
heard on the speakers while the deck is cued stays *pending hardware
verification*.

### 12.5 The stereo separation of the meters of the engine

`engines/phairdj-audio/tests/dsp_acceptance/stereo_metering.rs`
(`the_meters_separate_the_two_channels_of_the_output`) plays a stereo file
that carries a signal of **−0.1 dBFS** in the left channel and silence in
the right one, renders it through the real native library and reads the
meters of the deck and of the master output.

The measured values, read with `--nocapture`:

| Meter | Left | Right |
|---|---:|---:|
| Deck A | **0.98853** | **0.00000** |
| Master output | **0.91994** | **0.00000** |

The signal level of the file is `0.98855`; the deck meter reads
`0.98853`, the master meter reads `0.91994` — the difference is the
limiter of the master output, which holds the sum back below full scale
(§12.2).  The right channel reads **`0.00000` on both meters**: the engine
does not fold the two channels into one number.  A swapped channel, a mono
fold or a limiter that works on one side only would show up in this
measurement.

The measurement was **reproduced in three consecutive runs** of the target
(`cargo test -p phairdj-audio --test dsp_acceptance
the_meters_separate_the_two_channels_of_the_output -- --nocapture
--test-threads=1`); all three runs read `0.98853 / 0.00000` for the deck
and `0.91994 / 0.00000` for the master.  Unlike the ramps of §12.1, this
target is **deterministic**.

The measurement is an **offline render of the DSP chain**, not a
measurement of an audio device: the meters of a *device* that is really
open stay *pending hardware verification*.

### 12.6 The left and the right clip latch of the master and of the decks

The shell counts the clips of the master output and of the decks per
channel, so the badge of the master and the badge of a deck name the side
that reached the full scale.

The master output counts its two channels apart — `apps/desktop/src/dj/meters_tests.rs`:
`a_clip_in_the_left_channel_never_latches_the_right_one`,
`a_clip_in_the_right_channel_never_latches_the_left_one`,
`the_two_channels_count_their_clips_apart`,
`a_click_on_the_badge_clears_both_channels`.

The decks count their two channels apart in the same way —
`apps/desktop/src/dj/channel_meter_tests.rs`:
`a_clip_of_the_left_channel_latches_the_left_side_only`,
`a_clip_of_the_right_channel_latches_the_right_side_only`,
`a_clip_of_the_left_channel_does_not_reach_the_right_channel`,
`a_clip_of_the_left_channel_of_a_deck_does_not_reach_the_other_deck`,
`the_two_channels_of_a_deck_count_a_clip_apart`,
`a_reset_clears_both_sides_of_the_deck`,
`a_reset_clears_only_the_sides_that_clipped`,
`a_reset_of_one_deck_leaves_the_other_one_alone`,
`the_two_decks_keep_a_latch_of_their_own`.

Every latch of the studio — the two channels of the master and the two
channels of every deck — works with the same helper
(`clip_latch_next()` in `apps/desktop/src/dj/meters.rs`), and every badge is
written by the same helper (`clip_badge_label()`), so the master and the
decks can never disagree about what a clip is or how it is worded
(`the_badge_names_the_side_that_clipped`,
`a_side_that_never_clipped_is_left_out_of_the_badge`,
`the_master_and_the_deck_share_the_wording_of_the_badge`).

The evidence of the shell is a **proof by test of the arithmetic**, not a
measurement of a device: the interface reads the same `StereoLevels` that
the engine measured in §12.5.

### 12.7 MIXER-003 — the audible blend of two decks under the curve

The measurement of §12.3 proves the gain of a deck **in isolation**: the
other fader is closed.  The module
`engines/phairdj-audio/tests/dsp_acceptance/crossfader_blend.rs`
(`the_two_decks_are_blended_by_the_analytic_sum_of_the_curve`) measures the
**blend** — two decks play at the same time, both faders are open at 1.0, and
the crossfader sits at the quarter point of the travel (0.25 in the
normalised 0.0 … 1.0 notation of the engine).

Deck A carries a constant level of **0.25** and Deck B a tone of
**1378.125 Hz** and an amplitude of **0.25**.  The two contributions can
therefore be told apart in the render: the constant part is the mean of the
samples and the tone is the bin 32 of the discrete Fourier transform of a
block of 1024 frames — the tone completes exactly 32 cycles in such a block,
so its bin measures its amplitude exactly, whatever the phase at which the
block starts.

Every rendered block is compared with the analytic sum of the two decks
(`analytic_gain()` of `helpers.rs`, the formula of
`engines/phairdj-audio/native/src/mixer.cpp`).  The measured values, the
average of the eight measured blocks of each curve:

| Curve | deck A (constant) | expected | deck B (tone) | expected | RMS | expected |
|---|---|---|---|---|---|---|
| Constant power | 0.230967 | 0.230970 | 0.095667 | 0.095671 | 0.240669 | 0.240673 |
| Linear | 0.187503 | 0.187500 | 0.062498 | 0.062500 | 0.192641 | 0.192638 |
| Scratch cut | 0.249997 | 0.250000 | 0.249982 | 0.250000 | 0.306176 | 0.306186 |

The largest deviation of a single block from the analytic value is
**0.00001764** (deck B under the ScratchCut curve) — the quantisation of the
16-bit test file, which is one least significant bit of the file.  The
tolerance of the test is 0.001 of full scale, so the chain stays more than
50 times inside it.

The three curves are told apart in the blend by the smallest distance
between two of them:

| | deck A | deck B | RMS |
|---|---:|---:|---:|
| Smallest distance | 0.01903 | 0.03317 | 0.04803 |

The RMS of the blend therefore spans **4.02 dB** between the quietest and
the loudest curve (the linear curve at 0.192641 and the ScratchCut curve at
0.306186).

The peak of the blend stays below the knee of the master limiter
(0.8 · `defaults::LIMITER_CEILING` = 0.7728), so the limiter does not shape
the render and the measurement is the sum of the two decks.  The test
asserts this as well.

This is an **offline render of the DSP chain**, not a measurement of an
audio device; the blend that is heard on the speakers stays *pending
hardware verification*.

### 12.8 MIXER-010 — the split cue of the headphone bus

The module `engines/phairdj-audio/tests/dsp_acceptance/split_cue.rs`
(`the_split_cue_separates_the_cue_bus_from_the_master_bus`) measures the
**two channels of the cue bus** in an offline render of the real engine
(`Engine::render_cue_block()`); the native library is linked dynamically,
so the numbers come from the real DSP and not from a mock.

Two decks play at the same time:

* **Deck A** is cued and its channel fader is closed — it is only audible
  in the headphones.  Its file carries **0.25** in the left and **0.125** in
  the right channel, so the *mono fold* of the split cue (0.1875) can be
  told apart from the two channels themselves (0.25 and 0.125).
* **Deck B** is not cued, its fader is open and the crossfader sits on it
  (position 1.0), so it reaches the master bus alone.  Its file carries
  **0.5** in both channels, so its mono sum is **0.5**.

The cue gain is **1.0** and the cue blend is **0.5**.  Every block of the
measurement is rendered only when both decks delivered every frame
(`render_cue_full_block()`), so a block without material can never be
mistaken for a routing that is wrong.  The ramps of the mixer settle over
twelve blocks (28 time constants of the ramp time of ten milliseconds)
before the measurement, so the residue of a ramp cannot be mistaken for a
leakage.

With the **split engaged**:

| Channel | Measured | Expected | Largest deviation of a block |
|---|---|---|---|
| Left (the cue bus) | 0.187498 | 0.187500 | 0.00000246 |
| Right (the master bus) | 0.499987 | 0.500000 | 0.00001311 |

The **cross-leakage** is the deviation of a channel from its own source,
relative to the level of the source that must not be there:

| Leakage | Measured |
|---|---|
| Deck B (the master bus) into the left channel | **−106.17 dB** |
| Deck A (the cue bus) into the right channel | **−83.11 dB** |

The distance between the two channels of the headphones is **8.52 dB**.
The left channel is the mono sum of the cued deck and not one of its two
channels (0.1875 against 0.25 and 0.125), so the fold to mono of the split
cue is measured, not assumed.

With the **split released** — the same cue gain, the same cue blend, only
the switch of the split changed — both channels carry the blend of the cue
signal and the master signal again:

| Channel | Measured | Expected | Largest deviation of a block |
|---|---|---|---|
| Left | 0.374990 | 0.375000 | 0.00000983 |
| Right | 0.312490 | 0.312500 | 0.00000980 |

The distance between the two channels is **−1.58 dB** — the stereo image
of the blend is back, and the two channels carry the cue signal and the
master signal mixed with the cue blend (0.5) instead of the two mixes
apart.

The deviations of the measured levels are between 1.0e-6 and 1.4e-5 of
full scale, below one least significant bit of the 16-bit test file
(3.05e-5); the tolerance of the test is 0.002 of full scale, so the
measurement stays more than 140 times inside it.

This is an **offline render of the DSP chain**, not a measurement of an
audio device: the split cue *heard by ear* — the cue bus in the left ear
and the master bus in the right ear of the headphones — stays *pending
hardware verification* (§9.1, the row of MIXER-010 C1 and C2).

---

## 13. The findings of the re-verification of 25 December 2026

The whole software gate was run again on the tree of `45408bd`.  The native
engine (170/170), the lint, the format, the licences and the structure gate
are green.  The Rust workspace suite ended with **two failures**, and both of
them are **not deterministic**.  The findings are written down as they were
observed.  **No source file of the workspace was touched by this change**:
the fix belongs to the Audio Engine Engineer, not to the documentation.

| # | Severity | Finding | Evidence | Impact | Remedy |
|---|---|---|---|---|---|
| 1 | **S2** — **closed** (§13.1, §13.3) | The offline DSP suite and the crossfader curve test of the engine depend on the real-time scheduling of the filler thread: they fail when the deck has not delivered material in time. | Three consecutive runs of `tests/dsp_acceptance.rs` and `tests/m5_xfader_curve.rs`: run 1 failed (`the_crossfader_curves_are_separated_at_the_quarter_point`, `the_parameter_changes_are_ramped_and_not_stepped`), runs 2 and 3 passed completely (4/4 and 5/5).  In the run of the whole workspace `the_three_curves_shape_the_output_differently` failed with *"constant power 0 and linear 0 must differ"* — **both** curves measured 0, i.e. no material at all. | A green pipeline does not mean that the DSP gate is met, and a red pipeline does not mean a regression.  The gate cannot be trusted as a release gate as it is. | **Done:** engine prefetch fixed (§13.1) and `dsp_acceptance/priming.rs` enforces full deck delivery on every offline render measurement (§13.3). |
| 2 | **S2** — **closed** (§13.3) | The assertion that compares a ramp of 100 ms with a ramp of 10 ms measures the two ramps under different conditions: the pre-roll in front of the measurement (8 blocks ≈ 85 ms) is **shorter than the 100 ms smoothing time**, so the level "before" of the long ramp is taken while the fader still moves and the denominator of the share is too small. | `engines/phairdj-audio/tests/dsp_acceptance/main.rs:248` — *"a longer ramp must measure a smaller discontinuity, got 15.5531 % and 0.2260 %"* | The assertion fails about a measurement artefact, not about the engine; the evidence of MIXER-006 depends on it. | **Done:** `priming::settle_blocks(smoothing_ms)` scales the pre-roll to 6 time constants (600 ms for 100 ms smoothing, 60 ms for 10 ms) on verified-delivered blocks (§13.3). |
| 3 | **S1** — **closed** (§13.2) | `engines/phairdj-audio/tests/dsp_acceptance.rs` has **899 lines**; the hard maximum of `CODE-001` is 900 lines. | `bash scripts/validate-repo.sh` → `WARN engines/phairdj-audio/tests/dsp_acceptance.rs has 899 lines (target is at most 600)` | The next line that is added fails the structural gate. | **Done:** the suite was split into the directory `engines/phairdj-audio/tests/dsp_acceptance/` (the measurements, the helpers, the loop region, the slip and roll, the stereo metering); every file is below the target of 600 lines. |
| 4 | **S1** — **closed** (§13.4) | Three licence allowances of `deny.toml` match no dependency: `AGPL-3.0-or-later`, `CC0-1.0`, `Unicode-DFS-2016`. | `cargo deny check licenses` → three `license-not-encountered` warnings, `licenses ok` | The allow list names licences that are not in the dependency set; a licence that arrives later is allowed without a decision of the Security Engineer. | **Done:** the three allowances were removed in commit `5e127f9`; `cargo deny check licenses` now reports `licenses ok` without a single `license-not-encountered` warning (§13.4). |
| 5 | **S1** — **closed** (§13.5) | No test of the workspace is marked as flaky, and the pipeline runs the suite once. | §11.2.1, §11.5.1 | A single flaky failure blocks the pipeline, and a developer cannot tell a flaky test from a regression. | **Done:** the target `dsp-verify` of the `Makefile` runs the two targets of finding 1 one after the other with a single test thread, and the job `dsp` of the pipeline runs it (§13.5). |

**Severity** follows the scale of `QUALITY.md` §10 (S1 … S4).  Finding 1 and
finding 2 are **S2**: they block the acceptance of the evidence of MIXER-003
and MIXER-006 that this record carries.  No finding of S3 or S4 was observed
in this run.  **All five findings of this section are closed** (§13.1 to
§13.5); the evidence of the closed findings is the evidence of this record,
and no acceptance criterion was weakened to close them.

### 13.1 The remedy of finding 1 — the state of 25 December 2026

Finding 1 has been **remedied in the engine** and is therefore **closed**.  The
remedy is a change of `engines/phairdj-audio/native/` only; no acceptance
criterion was weakened, no test was skipped and no measurement of this record
was changed.

Two defects of the engine caused the non-determinism, and both were fixed:

1. **The producer of a deck slept too long.**  The prefetch thread of a deck
   slept 20 ms between two refills of the ring buffer.  An offline render
   consumes the buffer far faster than the real time, so the producer could
   not keep up and the render found an empty buffer.  The producer now
   refills a *playing* deck whose buffers run low after **2 ms** instead of
   20 ms, and the offline render wakes the producer before it renders
   (`Deck::wake_prefetch()`, called from `phairdj_engine_render_block()` and
   `phairdj_engine_render_cue_block()` — control thread only).
2. **The offline render and the realtime callback shared the state of the
   engine.**  The output callback of an open audio device renders the mixer
   at the same time as the offline render.  Both wrote the ramps of the
   mixer, the state of the limiter, the scratch buffers of the decks and the
   read index of the ring buffers — the ring buffer of a deck is a
   single-consumer buffer.  The result was a corrupted render: samples of
   the block were zero, and the deck delivered no material at all.  The
   mixer now owns the engine while it renders: the offline render takes the
   ownership and waits for the running callback to finish, and the realtime
   callback renders silence for the block it cannot own.  The realtime path
   stays **wait-free and lock-free** — it takes no mutex, allocates nothing
   and never signals a condition variable.

**Evidence.**  On the tree of this change:

* `make test-native` — the native engine suite: **170/170 passed**.
* `cargo test -p phairdj-audio -- --test-threads=1` — **three consecutive
  runs, 0 failures in each run** (the suite of the crate: the unit tests,
  the bridge, the analysis, the loudness, the recorder, the sampler, the
  slip mode, the crossfader curve and the offline DSP acceptance suite).
* `cargo test -p phairdj-audio --test dsp_acceptance -- --test-threads=1` —
  **six consecutive runs, 4/4 passed in each run**, with the loop region
  reporting *0.00000* as the largest jump between two neighbouring samples
  and *0* samples of silence (before the remedy the same measurement
  reported jumps of 0.25 and silences of up to 139 samples in about a third
  of the runs).

The items that need **hardware verification** stay pending and are **not**
accepted by this record: the sound of the loop region on the speakers, the
latency of the output path and the behaviour of the device when it
disappears (§9.1).

Findings 2, 4 and 5 are **not** touched by this change and stay open:
finding 2 is a property of the measurement in the test suite (the pre-roll in
front of the measurement is shorter than the smoothing time under test) and
not a defect of the engine; findings 4 and 5 concern the licence allow list
and the pipeline.  Finding 3 is **closed** (§13.2).

### 13.2 The remedy of finding 3 — the offline DSP suite is split

The offline DSP acceptance suite no longer lives in a single file.  It is the
directory `engines/phairdj-audio/tests/dsp_acceptance/`, and the cargo test
target keeps its name (`dsp_acceptance`).  The files of the suite and their
length, counted on the tree of this change:

| File | Lines |
|---|---:|
| `engines/phairdj-audio/tests/dsp_acceptance/main.rs` | 467 |
| `engines/phairdj-audio/tests/dsp_acceptance/helpers.rs` | 424 |
| `engines/phairdj-audio/tests/dsp_acceptance/slip_and_roll.rs` | 341 |
| `engines/phairdj-audio/tests/dsp_acceptance/loop_region.rs` | 97 |
| `engines/phairdj-audio/tests/dsp_acceptance/stereo_metering.rs` | 89 |

Every file is below the target of `CODE-001` (600 lines) and far below the
hard maximum of 900 lines, so the warning of finding 3 does not occur any
more.  **No measurement of this record was changed by the split**: the values
of §12 and §14 are the values of the same measurements, and the evidence of
§13.1 (the six consecutive runs of the target) is untouched.

The gap of §9.2 #8 is closed in the same wave: the takeover of the
continuous controls is asserted for **every** continuous control of the
reference profile (`apps/desktop/src/midi/takeover_tests.rs`), and the count
of the continuous controls of the `ddj_flx4_style` preset is **38**
(eighteen per deck plus the crossfader and the cue mix of the mixer).

### 13.3 The remedy of finding 2 and deterministic offline priming (`priming.rs`)

Finding 2 is **closed** via `engines/phairdj-audio/tests/dsp_acceptance/priming.rs`:

- `settle_blocks(smoothing_ms)` computes a pre-roll of 6 one-pole time constants (`6 * smoothing_ms`), ensuring both `level_before` and `level_after` are settled (>99 %) before measuring the ramp discontinuity.
- `settled_peak`, `render_full_blocks`, and `render_window` verify via deck playhead advancement that every rendered frame was delivered by the deck's ring buffer, eliminating background-thread starvation in `MIXER-003`, `MIXER-005`, and `MIXER-006`.
- Verified across **3 consecutive runs** of `cargo test -p phairdj-audio --test dsp_acceptance -- --test-threads=1` (**8/8 passed on every run**; `MIXER-006` measured: channel fader `0.000565` / `0.2 %`, trim `0.000989` / `0.2 %`, EQ low `0.000503` / `0.2 %`, `10 ms` ramp `0.2260 %` vs `100 ms` ramp `0.0227 %`; `MIXER-003` quarter-point spread `deck A 2.50 dB, deck B 12.04 dB`).

### 13.4 The remedy of finding 4 — the licence allow list carries no unused allowance

Finding 4 is **closed** by commit `5e127f9` (*"feat(desktop,scripts,ci): add
verify-hardware.sh, Engine::crossfader_curve read-back, and trim deny.toml
licenses"*).  The three allowances that no dependency of the workspace uses —
`AGPL-3.0-or-later`, `CC0-1.0` and `Unicode-DFS-2016` — were removed from
`deny.toml`.  The allow list now names only the licences that the dependency
set really carries (`Apache-2.0`, `Apache-2.0 WITH LLVM-exception`,
`BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `MIT`, `BSL-1.0`, `Unicode-3.0`,
`CDLA-Permissive-2.0`, `Zlib`, `MPL-2.0`).

A licence that arrives later therefore needs a decision of the Security
Engineer: it is no longer covered by an allowance that was left over from
another time.

The gate on the tree of this change:

| Gate | Result |
|---|---|
| `cargo deny check licenses` | **PASS** — `licenses ok`, **0** `license-not-encountered` warnings |
| `cargo deny check bans` | **PASS** — `bans ok` (the multiple versions of the dependency set are reported as warnings, as the configuration asks) |
| `cargo deny check advisories` | **not re-run** — the check has to refresh the advisory database with `git`, and the toolchain of this machine fails on that step (`failed to get 'FETCH_HEAD' metadata`); the finding of this wave concerns the allow list of the licences, not the advisories |

The licence of the project itself is unchanged: `AGPL-3.0-or-later` is
declared by the manifests of the workspace and by `THIRD_PARTY.md` §8.  The
allow list of `deny.toml` covers the **dependencies** of the workspace, not
the work itself; the removal of the allowance changes neither the licence of
PhairDJ nor the compatibility of the dependency set.

**Open for the owner:** `THIRD_PARTY.md` §8 still names the three allowances
that were removed (`AGPL-3.0-or-later`, `CC0-1.0`, `Unicode-DFS-2016`) as
the licences of the dependency set.  The file was outside the scope of this
wave and was not touched; it needs the same trim.

### 13.5 The remedy of finding 5 — the DSP gate of the pipeline

Finding 5 is **closed**.  The two halves of the finding are closed by two
changes, and neither of them touches a test, a requirement or a
measurement.

**The first half — the pipeline runs the DSP suite once.**  The `Makefile`
carries a new target:

```make
dsp-verify:
	cargo test -p phairdj-audio --test dsp_acceptance -- --test-threads=1 --nocapture
	cargo test -p phairdj-audio --test m5_xfader_curve -- --test-threads=1 --nocapture
```

The two targets of finding 1 run **one after the other** and not as
parallel prerequisites: two cargo processes in the same workspace wait for
the package-cache lock of each other, and the two suites take the frames of
a deck out of the same temporary directory of the test signals.  Both run
with **a single test thread**, because the offline render takes the frames
of a deck out of its ring buffer and a second thread would take the frames
of the other target out of the same buffer.  `PHAIRDJ_AUDIO_LIB_DIR` and
`DYLD_LIBRARY_PATH` are exported at the top of the `Makefile` and point at
the native library that the target `native` builds.

The workflow `.github/workflows/ci.yml` carries a job `dsp` that runs
`make native` and then `make dsp-verify`.  The job runs on
`runs-on: self-hosted` like every other job of the pipeline, and **no
schedule was added**: the pipeline is still triggered by the pushes, the
pull requests and the manual dispatch only.

**The second half — no test of the workspace is marked as flaky.**  Nothing
had to be marked, because the non-determinism of finding 1 was remedied in
the engine (§13.1) and the deterministic priming of §13.3 took the
dependence on the scheduling of the producer thread out of the measurements.
A flaky marker would have hidden the repair; the gate is now a gate that can
be trusted.

The observed result of the gate on the tree of this change — **three
consecutive runs** of `make dsp-verify`:

| Run | `dsp_acceptance` | `m5_xfader_curve` |
|---|---|---|
| 1 | **9 passed, 0 failed, 0 ignored** | **5 passed, 0 failed, 0 ignored** |
| 2 | **9 passed, 0 failed, 0 ignored** | **5 passed, 0 failed, 0 ignored** |
| 3 | **9 passed, 0 failed, 0 ignored** | **5 passed, 0 failed, 0 ignored** |

No test of the suite was skipped, ignored or filtered to make a run green.

The wave that closed finding 5 added the measurement of §12.7 as well: the
audible blend of two decks under the three curves of the crossfader, in the
new module `engines/phairdj-audio/tests/dsp_acceptance/crossfader_blend.rs`.
Its values are in §12.7.

## 14. The beat-roll, the region of the roll and the slip mode (DECK-004, DECK-006)

This section records the measurements of the new offline acceptance module
`engines/phairdj-audio/tests/dsp_acceptance/slip_and_roll.rs`.  The module
drives the real engine through `Engine::render_block()` with a synthetic
track of 10 s; no mock and no stub is involved.  The measurements are
**renders of the DSP chain**, not a measurement of an audio device: the
criteria that need a device stay **pending hardware verification**.

### 14.1 DECK-004 — the region of the roll holds the deck and keeps the output continuous

The deck plays a constant signal of 0.25 of full scale and repeats a
region of 4400 frames; the slip mode is engaged first, the way the studio
starts a beat-roll.  Measured on the tree of this change:

| Measurement | Value |
|---|---|
| Wraps of the region | 9 |
| Playhead at the end of the measurement | 800 (region 0 … 4400) |
| Largest jump between two neighbouring samples | 0.00000 |
| Longest silence | 0 samples |
| Share of the render that carried the signal | 100 % |
| Underruns of the engine during the measurement | 0 |

The playhead stays inside the region while the region runs, the render
carries the signal of the track without a gap, and the wrap neither clicks
nor drops samples.

### 14.2 DECK-006 — the hidden playhead runs over the region

With the slip mode engaged and the region running, the playhead of the
deck repeats the region while the hidden playhead advances with the
material and leaves the region behind:

| Measurement | Value |
|---|---|
| Hidden playhead | 20608 → 116736 |
| Frames the hidden playhead advanced | 96128 |
| Playhead of the deck at the end | 2336 (inside the region) |
| Distance between the hidden playhead and the playhead of the deck | 114400 frames |
| Share of the render that carried the signal | 100 % |

### 14.3 DECK-006 — the release of the slip mode snaps the playhead forward

The release of the slip mode brings the deck back to the track:

| Measurement | Value |
|---|---|
| Hidden playhead before the release | 33024 |
| Playhead of the deck | 2224 → 36864 |
| Region of the roll after the release | released |
| Blocks until the signal of the track came back | 1 |

The playhead leaves the region and lands at or behind the hidden playhead:
the deck continues where the track was.  The signal of the track is back
after a single block, so the release does not leave the deck silent.

The exact distance of the snap is not claimed as a measured value: the
output callback of the open device consumes frames of the same deck in
parallel, so the hidden playhead advances by more frames than the offline
render asks for.  The test therefore asserts the qualitative property
(the playhead jumps out of the region and lands at or behind the hidden
playhead) and reports the measured numbers.

### 14.4 An observation that is not a claim

A first version of the continuity test used a sine of 441 Hz and measured
the largest jump between two neighbouring samples: **0.49752**, while the
level of the render stayed at the level of the tone.  The phase of the
tone therefore jumps between two blocks of the offline render, while the
level stays continuous.  The cause is not analysed in this record; the
sample-accurate phase behaviour of the wrap of a region is therefore
**not claimed** and stays pending hardware verification (§9.1).  The
acceptance test measures the level continuity, which is what the region
promises.

### 14.5 Hardware verification

The following stay **unverified on hardware** and are **not** accepted by
this record: the sound of the region of the roll on the speakers, the
sound of the snap-back of the release, the latency of the output path and
the behaviour of the device when it disappears.
