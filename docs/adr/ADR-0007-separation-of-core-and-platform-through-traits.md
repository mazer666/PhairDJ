# ADR-0007 — Separation of Core and Platform through Traits

**Status:** accepted
**Date:** 2026-12-21
**Owner role:** Chief Architect
**Related requirement IDs:** PLATFORM-004, PLATFORM-007, AUDIO-007, MIDI-001, LIB-001

## Context

PhairDJ has to run on macOS, then Linux, then Windows
([ADR-0006](ADR-0006-platform-order-macos-then-linux-then-windows.md)), and
it has to keep its domain logic testable without a window, without an audio
device and without a user account.

The current code shows where platform coupling lives today:

* **Paths and directories.** `core/phairdj-core/src/config.rs` calls
  `directories::ProjectDirs::from("io", "PhairDJ", "PhairDJ")` directly for
  the user settings path and the library database path;
  `engines/phairdj-stems/src/paths.rs` does the same for the stem cache and
  the model directory. The concrete paths are therefore implicit in the code
  and differ per platform without being declared anywhere.
* **File access.** The settings loader, the library importer and the stem
  writer all call `std::fs` directly. There is no way to run them against a
  temporary or virtual filesystem in a test.
* **Application lifecycle.** The desktop shell (`apps/desktop/src/main.rs`)
  owns process startup, tracing initialisation and window creation. Nothing
  below `apps/` can ask "are we shutting down?" or "should I stop the
  background work?".
* **Audio backend.** Device selection, device enumeration and the callback
  registration live behind PortAudio inside the C++ engine
  (`native/src/portaudio_backend.cpp`). No Rust-side trait describes the
  backend, so the desktop app cannot enumerate devices through a Rust API and
  the future Rust port has no seam to attach to.

The rule that must survive the transition: **platform differences are trait
implementations, never target-conditional branches in the core**. A
`#[cfg(target_os = ...)]` in `core/` or in the domain logic of an engine
is a defect, not a portability feature.

## Decision

1. **Four platform seams are defined as traits in `core/phairdj-core`:**
   * `FileSystem` — file existence, metadata, directory listing, read and
     write (including atomic replace) for the paths the application uses.
   * `SettingsStore` — locating, reading and writing the user's settings
     file, and resolving the application-support and data directories.
   * `AppLifecycle` — startup and shutdown signalling, "should the
     background work continue?" and the application's identity
     (name, version, support directory).
   * `AudioBackend` — device enumeration, device selection, output
     configuration (sample rate, buffer size, channel count) and the start
     of the output stream.
2. **The traits live in the core, the implementations live at the edges.**
   `core/` declares the contract and the data types; the concrete
   implementations are provided by the layer that owns the platform:
   a real filesystem implementation and a real settings store in
   `platform/` (or `apps/`), and the audio backend implementation next to
   the engine in `engines/`.
3. **The core never branches on the target.** No `cfg(target_os)`, no
   `cfg!(windows)`, no platform sniffing in `core/` and in the domain
   logic of the engines. Platform-specific code appears only as a
   `cfg`-gated *implementation* of a trait, or as a target-gated
   dependency in a manifest.
4. **Default implementations are provided for tests.** Each trait has a
   production implementation and an in-memory or temporary-directory
   implementation used by tests, so that every crate above `core/` can be
   tested without touching the user's real files.
5. **The traits are the port seam for the Rust audio engine.** The
   `AudioBackend` trait is the interface the Rust port
   ([ADR-0004](ADR-0004-native-cpp-audio-engine-as-provisional-step-towards-a-rust-port.md))
   must satisfy; the PortAudio-based implementation is one backend, and a
   Rust-native backend is another. The engine's domain logic
   (decks, mixer, tempo) is written against the trait, not against a device
   library.
6. **Existing direct calls are migrated incrementally.** `Config::load` and
   `Config::save`, `user_settings_path`, `library_database_path`,
   `stem_cache_root` and `model_path` are the first callers to be moved
   behind the traits; each migration keeps the current behaviour and is
   covered by a test that runs against the temporary implementation.
7. **A `cfg(target_os)` in `core/` fails review**, and the structural
   gate is extended to check for it once the traits are in place.

## Consequences

### Positive

- The domain logic becomes testable without a user home directory, without
  a real filesystem and without an audio device — a precondition for the
  headless CI job that exists today.
- Platform paths become explicit, documented and overridable, instead of
  being an emergent property of `directories`.
- The Rust audio port gains a seam: the backend choice (PortAudio vs. a
  Rust-native stack) becomes a configuration decision instead of a rewrite.
- Windows becomes a matter of writing implementations, not of rewriting the
  core — which is what makes the deferral in ADR-0006 acceptable.

### Negative / Trade-offs

- **Indirection cost.** Every settings read, path lookup and file operation
  becomes a trait call; a careless implementation turns the core into a
  generic-utility maze.
- **Two implementations per trait** (production and test) mean more code and
  more places to get semantics wrong.
- **Migration is gradual**, so for a while the codebase contains both
  direct calls and trait-based calls. The rule is that new code uses the
  traits and existing call sites are migrated as they are touched.
- **The traits are a real API commitment.** Changing `FileSystem` or
  `AudioBackend` after the first release affects every implementation.

## Alternatives Considered

- **Keep direct `std::fs` and `directories` calls and rely on the layer
  rules:** Rejected — the layer rules prevent upward dependencies but say
  nothing about platform coupling inside a layer; the core would stay
  untestable without a real filesystem.
- **Use `cfg` branches in the core instead of traits:** Rejected — this is
  exactly the pattern the ADR forbids; it puts platform logic in the domain
  layer and multiplies the test matrix.
- **A single generic "platform" trait with one method per concern:** Rejected
  — one trait per concern (`FileSystem`, `SettingsStore`,
  `AppLifecycle`, `AudioBackend`) keeps the contracts small, testable and
  independently mockable.
- **Inject platform access only at the application shell (no traits in the
  core):** Rejected — then the core would still reach for the filesystem
  itself whenever it needs a path, and the shell could not substitute a
  test double.
