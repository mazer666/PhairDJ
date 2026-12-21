# ADR-0005 — Pure Rust User Interface with iced instead of Tauri and TypeScript

**Status:** accepted
**Date:** 2026-12-21
**Owner role:** Chief Architect
**Related requirement IDs:** UI-001, UI-003, UI-004, PERF-003, PLATFORM-006

## Context

The project originally used Tauri: a Rust backend hosting a TypeScript
frontend in a web view. That frontend has been removed; the repository now
contains no `.ts`, `.tsx` or `.jsx` file, and
`scripts/validate-repo.sh` fails the build if one reappears
(`git ls-files | grep -qE '\.(ts|tsx|jsx)$'`).

The current user interface is `apps/desktop/src/main.rs`: an iced
application (`iced = 0.13`, `default-features = false`, features
`["tiny-skia", "advanced"]`) that lists the library, shows a crossfader and
a master slider, and renders two placeholder deck panels. It already reads
the real settings and the real SQLite library — the shell is honest about
what it does not do yet.

The owner wants the interface to be Rust like the rest of the project. That
is a coherent goal, but "Rust UI" alone does not determine the renderer, and
the renderer choice has direct consequences for the build, the packaging and
the CI.

Relevant facts about the alternatives:

* **Tauri + TypeScript** keeps a second language, a second toolchain
  (`node`, `pnpm`) and a system web view. The published web view differs
  between platforms, so rendering differences have to be tested per
  platform. It also reintroduces a `node_modules` tree and an asset build
  step into the release path.
* **iced with a GPU renderer** (`wgpu`) would add a graphics-driver
  dependency: the build needs a shader toolchain and the runtime depends on
  the GPU stack of the host.
* **iced with `tiny-skia`** rasterises on the CPU with a pure-Rust
  software renderer. The build needs no GPU toolchain and no system graphics
  libraries, so the same binary is produced on every machine and in CI.

## Decision

1. **The user interface is Rust only.** No TypeScript, no web view, no
   JavaScript build step in the repository. The structural gate enforces the
   absence of `.ts`/`.tsx`/`.jsx` sources.
2. **The UI framework is iced 0.13** with the `tiny-skia` renderer and the
   `advanced` feature set, as pinned in the workspace manifest.
3. **`tiny-skia` is the deliberate choice of the software renderer:**
   * reproducible builds — no GPU driver, no shader compiler and no
     graphics system libraries are required to compile the application, so
     CI runners and developer machines produce equivalent binaries;
   * no runtime dependency on a windowing/GPU stack, which matters for a
     DJ tool that must run on a laptop in a live setting;
   * one rendering path for all platforms, which keeps the visual acceptance
     protocol platform-independent.
4. **The UI never talks to the engine directly.** It goes through the
   `engines/` crates' safe Rust APIs; it never calls into FFI, never links
   the native library and never includes a C header.
5. **The UI holds no authoritative state.** Playback state, library state and
   settings live in the core, the store and the engines; the UI renders a
   snapshot and sends intents. This keeps the UI reproducible and testable
   without an audio device.
6. **UI decisions are recorded as ADRs** when they affect the architecture
   (e.g. introducing a GPU renderer or a second UI shell).

## Consequences

### Positive

- One language, one toolchain, one build command (`cargo build
  -p phairdj-desktop`) and one dependency graph for the whole project.
- The CI `rust` job needs no graphics hardware and no system graphics
  libraries; the desktop shell builds and is testable on a plain Linux
  runner.
- The release artefact is a single native binary plus its data files; there
  is no web asset bundle and no `node_modules` in the delivery.
- The visual result is identical on macOS, Linux and later Windows, which
  simplifies the acceptance protocol.

### Negative / Trade-offs

- **Software rasterisation costs CPU.** Waveform and meter rendering is
  done on the CPU and competes with the audio thread and the analysis
  queue for cores. The stem queue already reserves a core
  (`max_parallel_jobs = 0` means "performance cores minus one"), and the UI
  thread adds to the pressure. This is acceptable while the surfaces are
  simple; a heavy surface (long waveforms, many meters) may require either
  caching strategies or a GPU renderer later.
- **No web technologies.** An existing design or a text/HTML-based widget is
  not directly reusable; every widget is implemented in iced.
- **iced's API surface is still moving.** A 0.13 pin means upgrades are
  manual, and widget behaviour can change between minor versions.
- **The platform windowing integration is iced's, not ours**: native
  behaviour (menus, file dialogs, drag and drop) has to be checked on each
  supported platform, and any platform-specific need beyond iced's API is a
  case for [ADR-0007](ADR-0007-separation-of-core-and-platform-through-traits.md).

## Alternatives Considered

- **Keep Tauri with a TypeScript frontend:** Rejected — it keeps a second
  language and toolchain in a project whose stated goal is a single Rust
  stack, and it makes the reproducible-build property depend on a web view
  that differs per platform.
- **iced with the `wgpu` GPU renderer:** Rejected for now — it would
  reintroduce a GPU-stack dependency and reduce build reproducibility on
  CI runners without hardware acceleration. Reconsidering it is legitimate
  once the rendering load justifies it; that would be a new ADR.
- **A different pure-Rust UI toolkit (e.g. egui, Slint, Dioxus):** Rejected
  for now — iced's retained-mode model fits a DJ surface with many
  continuously updating controls, and the project already has working iced
  code. The alternative is not forbidden, but it would require its own ADR.
- **Write the rendering layer from scratch on `tiny-skia` directly:**
  Rejected — the framework's widget and layout system is worth more than the
  control it gives over the renderer.
