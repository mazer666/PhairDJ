# ADR-0006 — Platform Order macOS, then Linux, then Windows

**Status:** accepted
**Date:** 2026-12-21
**Owner role:** Chief Architect
**Related requirement IDs:** PLATFORM-001, PLATFORM-002, PLATFORM-003, PLATFORM-008, STEM-001

## Context

The owner fixed the order: **macOS first, Linux second, Windows later**. The
order is not arbitrary — it follows the practical facts of the current
codebase:

* **macOS (Apple Silicon) is the strongest first target.** The stem
  separation backend `engines/phairdj-stems/src/mlx.rs` is written against
  `mlx-rs`, which is dependency-gated in the manifest:
  `[target.'cfg(all(target_os = "macos", target_arch = "aarch64"))'.dependencies]`.
  The same backend is the intended path to the lowest separation latency.
* **The audio backend is portable but not uniform.** The engine currently
  uses PortAudio, whose device enumeration and behaviour differ per platform;
  the desktop shell uses iced, whose windowing integration differs per
  platform. Both need per-platform verification.
* **MIDI goes through `midir`**, which has its own per-platform backends.
* **CI already reflects the priority.** The `native` job runs on a
  self-hosted runner with a matrix over macOS and Linux; the `rust` job
  runs on `ubuntu-latest`. There is no Windows runner and no MSVC
  toolchain in the pipeline.
* **The stems backend is already cross-platform by design**: the ONNX
  Runtime backend (`ort`) is available everywhere, while the MLX backend
  currently reports `is_available() == false` and explicitly refuses to
  produce silent or stub output.

## Decision

1. **The supported platform order is macOS → Linux → Windows.** "Supported"
   means: builds from the repository, passes the full gate (`make ci`), and
   has a device in the acceptance matrix.
2. **macOS is the primary development and acceptance platform.** It is the
   platform where the MLX stem path, CoreAudio and the user's own hardware
   live. Features that only work on macOS are acceptable at first, but the
   code behind them must not assume macOS (see
   [ADR-0007](ADR-0007-separation-of-core-and-platform-through-traits.md)).
3. **Linux is supported in the same release as macOS.** It is not a
   "best effort" target: the CI matrix covers it, the acceptance protocol
   covers it, and the ONNX backend exists precisely so that the AI feature
   works without Apple hardware.
4. **Windows is explicitly deferred**, but not excluded. No Windows-specific
   code is written speculatively, and the architecture must not make Windows
   impossible: platform differences are expressed as trait implementations
   (ADR-0007), not as assumptions baked into the core.
5. **Platform-specific dependencies are declared per target**, never
   unconditionally. The existing pattern is the manifest target section for
   `mlx-rs`; the same pattern applies to any future platform-specific
   dependency.
6. **A platform becomes "supported" only when it is in the acceptance
   matrix.** The matrix is defined in the acceptance protocol
   (`docs/acceptance/`), not implied by the code compiling.
7. **The order is a commitment of effort, not of architecture.** The
   dependency graph, the layer rules and the build contract are identical for
   every platform; only the trait implementations differ.

## Consequences

### Positive

- Development effort concentrates on the platform with the best hardware
  acceleration and the user's actual working environment.
- The CI matrix covers both first-wave platforms, so a macOS-only
  regression is caught before release.
- The deferral of Windows avoids the cost of maintaining three native audio
  and windowing paths before the feature set is stable.

### Negative / Trade-offs

- **Windows users are excluded from the first releases.** Community demand
  will exist, and the deferral has to be communicated honestly.
- **The MLX path is macOS-only for now**, so Linux users get ONNX Runtime
  (CPU) behaviour and different separation performance. The UI must not
  present the two as equivalent.
- **Each platform needs its own device verification**: audio output
  devices, MIDI devices, window management, file dialogs, drag and drop.
  The acceptance matrix grows with every supported platform.
- **Deferring Windows risks a late surprise**: the MSVC toolchain, the
  shared-library and static-linking story and the audio backend choice are
  untested. The exit criteria for the Windows milestone must therefore
  include a real device run, not only a successful build.

## Alternatives Considered

- **Windows first (largest commercial audience in the DJ market):**
  Rejected — it contradicts the owner's stated order and would front-load the
  hardest toolchain problems before the feature set exists.
- **macOS and Linux simultaneously, Windows in the same release:**
  Rejected — the same thing technically, but without the explicit priority
  that keeps the acceptance matrix and the effort plan focused; the owner
  chose a sequence.
- **Ship a single platform now and defer all others indefinitely:** Rejected
  — the project's value proposition ("free, local, open") is strongest with
  more than one supported platform, and Linux support is what makes the
  ONNX fallback path a first-class one rather than a fallback.
