# ADR-0004 — Native C++ Audio Engine as a Provisional Step Towards a Rust Port

**Status:** accepted (provisional — a time-boxed decision with a defined exit criterion)
**Date:** 2026-12-21
**Owner role:** Chief Architect
**Related requirement IDs:** AUDIO-003, AUDIO-005, AUDIO-010, PERF-001, PERF-002, PERF-008, PLATFORM-005

## Context

The audio engine is the only part of PhairDJ that is not written in Rust.
Today it is a C++20 library:

* `engines/phairdj-audio/native/` — CMake project (`cmake_minimum_required 3.27`)
  producing the shared library `phairdj_audio` from `engine.cpp`,
  `decoder.cpp`, `deck.cpp`, `mixer.cpp`, `portaudio_backend.cpp` and
  `bpm.cpp`.
* System dependencies found through `pkg-config`: PortAudio (`portaudio-2.0`)
  and libsndfile (`sndfile`), plus pthreads.
* Unit tests in C++ (GoogleTest v1.15.2 fetched at configure time):
  `engine_stub_test.cpp`, `ringbuffer_test.cpp`, `bpm_test.cpp`.
* A public C ABI in `native/include/phairdj_engine.h` (opaque
  `PhairdjEngine` handle, `PhairdjResult` status codes, deck/mixer/
  transport/tempo/waveform functions).
* A safe Rust facade in `engines/phairdj-audio/src/`: `ffi.rs` holds the
  raw `extern "C"` declarations, `lib.rs` wraps them in a memory-safe API
  (`Engine`, `EngineConfig`, `WaveformPeaks`, `BridgeError`) that
  validates arguments, converts errors and hides all `unsafe` from
  downstream crates.
* `build.rs` locates the pre-built shared library (via
  `PHAIRDJ_AUDIO_LIB_DIR`, default `engines/phairdj-audio/native/build`)
  and links it dynamically; it warns instead of failing when the library is
  not built, so `cargo check` and IDE tooling work without the native
  toolchain.

The engine's threading model is the classic DJ-tool shape and is documented
in `engine.cpp`: a realtime audio callback owned by PortAudio, one prefetch
thread per deck, lock-free single-producer/single-consumer ring buffers
(`ringbuffer.hpp`) between decoder thread and callback, atomics for all
public setters, and a mutex only for non-realtime control operations.

The owner wants the project to look like his other Rust projects: **one
language, one toolchain, no second build system in the release path**. At the
same time, a working realtime audio engine is the riskiest component to
write from scratch, and the current C++ engine already encodes hard-won
details (ring-buffer discipline, PortAudio device handling, decode and
seek behaviour).

Two options were on the table: **(a)** keep the C++ engine and port it to
Rust in a later milestone, or **(b)** port it to Rust immediately. Option (b)
would discard a working, tested engine and would delay every other feature
behind a rewrite of the most safety-critical code in the project. This ADR
does **not** pick a new product goal — it does not decide *what* PhairDJ is.
It decides **how the existing engine is carried to the Rust target**, and it
records a measurable condition under which the C++ engine disappears.

## Decision

1. **The C++ engine is a provisional implementation, not a long-term
   architecture.** The Rust port is the target state. The native sources
   under `engines/phairdj-audio/native/` are temporary and are expected to
   be deleted from the repository.
2. **The safe Rust API in `engines/phairdj-audio/src/lib.rs` is the stable
   contract.** The port preserves this API (types, method names, error
   semantics) so that `apps/` and every other consumer is unaffected by
   the change of the implementation behind it. Only the internals change.
3. **The C ABI in `phairdj_engine.h` is the parity checklist.** Every
   exported function must have a Rust counterpart with equivalent semantics
   before the native code is removed. Parity is tracked as a table in the
   engine's design document; a new C ABI function requires a parity entry.
4. **No new capability is added to the C++ engine** beyond what the Rust port
   will re-implement. Feature work goes into the Rust implementation or is
   deferred; the native code is in maintenance mode. Fixes are allowed when
   they are needed for correctness or for measuring the baseline.
5. **Milestones.** *M2* is the audio-engine milestone: the C++ engine is
   wired into the desktop shell, the measurement harness for
   control-to-output latency exists, and the C++ baseline is recorded. *M3*
   is the Rust audio core milestone and carries the exit criterion below.
6. **Exit criterion (all five conditions must hold; M3 is not complete
   otherwise):**
   1. `engines/phairdj-audio/native/` no longer exists in the repository,
      and neither `Makefile` nor `.github/workflows/ci.yml` references
      CMake, `ctest`, PortAudio or libsndfile any more.
   2. `cargo build -p phairdj-audio` succeeds on a machine **without**
      CMake, a C++ compiler, PortAudio development headers and
      `pkg-config`. The Rust engine is the only implementation in the
      build.
   3. Parity table complete: every function of the former C ABI has a Rust
      counterpart with documented equivalent semantics, and the behaviours
      covered by the C++ test files (`engine_stub_test`,
      `ringbuffer_test`, `bpm_test`) exist as Rust tests.
   4. The same latency measurement harness runs against both
      implementations, with the method documented. The Rust implementation
      is **not worse** than the recorded C++ baseline on the same machine,
      same sample rate, same buffer size, same measurement procedure.
   5. The Rust audio crate contains no `unsafe` block outside a
      documented, separately audited module (target: none at all).
7. **If the exit criterion is not met, the C++ engine stays** and the
   milestone is not closed. The provisional status is revisited at the
   review of M3; it is not extended silently.
8. **The desktop application talks to the engine only through the safe Rust
   API.** No FFI call, no header, no C type leaks into `apps/` or
   `platform/`. The C ABI is an implementation detail of
   `engines/phairdj-audio`.

### Risks of this decision

* **Latency regression during the port.** A Rust re-implementation of a
  realtime callback can be slower (allocation in the callback, different
  compiler output, different lock strategy). This is why the exit criterion
  requires a *comparison against a recorded baseline with the same method*,
  not against a fixed number: the measurement method and the baseline are
  both fixed in M2.
* **PortAudio maturity and portability.** PortAudio is the current backend
  and is a long-standing, conservative library; its device model, its
  behaviour on macOS with system-audio devices, and its Linux backends
  differ from what a modern Rust audio stack does. The port must decide
  explicitly whether to keep PortAudio behind a Rust binding or to move to a
  Rust-native backend, and that decision must be taken with measurements from
  M2, not with assumptions. PortAudio is also a *system* dependency that the
  Rust build would have to keep until it is replaced.
* **Audio safety.** The realtime callback must not allocate, must not lock,
  and must not call back into the UI. A port is exactly the moment where
  these invariants are most likely to be broken by accident (e.g. a
  `Vec` growth in the callback, a `Mutex` instead of an atomic). The exit
  criterion therefore requires that the C++ invariants (lock-free ring
  buffer, atomic setters, no allocation in the callback) be reproduced and
  tested in the Rust implementation.
* **Transition risk (memory safety and unsafe code).** During the transition
  the project carries an FFI boundary with `unsafe impl Send`/`unsafe impl
  Sync` for the engine handle in both `ffi.rs` and `lib.rs`. That
  unsoundness risk is limited to the audio crate and disappears with the
  port; until then it is confined to one crate.
* **Feature parity drift.** If features are added to the C++ engine and not
  to the Rust port, the port becomes bigger than the original. This is why
  the native code is in maintenance mode and why new C ABI functions require
  a parity entry.
* **Schedule risk.** M3 is a rewrite of the most critical component. The
  exit criterion is deliberately written so that the milestone can be
  deferred without breaking the product: the application keeps working with
  the C++ engine as long as M3 is not closed.

## Consequences

### Positive

- The project keeps a working, tested engine while the Rust implementation is
  being built; the desktop application is not blocked on the rewrite.
- The Rust target is preserved and made *measurable* rather than aspirational.
- The safe Rust facade stays the only public surface, so the port is
  invisible above `engines/`.
- Only one build system disappears at the end of the transition; until then
  the extra CMake step is a known, documented cost.

### Negative / Trade-offs

- For the duration of the transition the project has two toolchains, one
  language boundary and an FFI surface with `unsafe` in it.
- The M2 baseline measurements must be produced and recorded before the port
  starts; otherwise the exit criterion cannot be evaluated.
- The C++ engine's feature set is effectively frozen, which can feel
  restrictive during the audio-engine milestone.

## Alternatives Considered

- **Port to Rust immediately (option b):** Rejected for now — it would
  discard working, tested realtime code, block every audio-adjacent feature,
  and concentrate all risk in the part of the system where a mistake is
  immediately audible. Revisiting this option is legitimate if the M2
  baseline shows the C++ engine needs structural changes that would have to
  be re-implemented in Rust anyway.
- **Keep the C++ engine permanently (option a without a port):** Rejected —
  it contradicts the owner's direction of a single-language Rust project and
  permanently keeps a second build system and an FFI boundary in the release
  path.
- **Replace the C++ engine with an off-the-shelf Rust audio stack without
  re-implementing the DJ signal path:** Rejected as a *substitute* for the
  port — an existing stack can provide the device/output layer, but the deck,
  mixer and tempo logic is PhairDJ's own behaviour and must be implemented in
  PhairDJ's own code either way. This option is retained as a possibility
  *for the backend layer only*, decided in M3 with measurements.
