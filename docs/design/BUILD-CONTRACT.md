# PhairDJ — Build Contract

**Purpose.** This document is the binding contract between the crates of the
PhairDJ workspace. It states for every crate what it is for, which
dependencies it may use, what it must never do, which public types it
publishes, what it must test, and which change requires which decision
record.

**Authority.** This contract is derived from
[ARCHITECTURE.md](../../ARCHITECTURE.md) and the ADRs in `docs/adr/`. Where
a change contradicts this contract, the contract is updated first (with an
ADR), then the code. A commit that violates the contract does not merge.

**Enforcement.** The mechanical parts are checked by
`scripts/validate-repo.sh` (layer rules, licence inheritance, SPDX
headers, file length, version consistency) and by CI (fmt, clippy,
`cargo deny`, `cargo audit`). The parts that cannot be checked by a script
— the prohibitions and the test duty — are checked in review against this
document.

---

## 1. General rules

1. **One direction only.** `core` → nothing; `formats` → `core`;
   `engines` → `core`, `formats`; `platform` → `core`, `formats`,
   `engines`; `apps` → everything. The layer of a crate is its directory.
2. **Inherit the workspace identity.** Every crate declares
   `version.workspace`, `edition.workspace`, `rust-version.workspace`,
   `license.workspace`, `authors.workspace`, `repository.workspace` and
   `publish.workspace`. A crate never hard-codes a version or a licence.
3. **One shared vocabulary.** Identifiers, value types and the error type
   are owned by `phairdj-core`. A crate that needs a new shared concept
   either extends `phairdj-core` or defines it locally — but a type that
   crosses a layer boundary is owned by the lower layer.
4. **No TypeScript, no web view, no JavaScript build step**
   ([ADR-0005](../adr/ADR-0005-pure-rust-user-interface-with-iced-instead-of-tauri-and-typescript.md)).
5. **No hard-coded configuration values.** Every value that exists in
   `config/defaults.toml` is read through the settings loader
   ([ADR-0008](../adr/ADR-0008-configuration-centralisation-and-schema-contract.md)).
6. **No platform branches in the core.** Platform differences are trait
   implementations ([ADR-0007](../adr/ADR-0007-separation-of-core-and-platform-through-traits.md)).
7. **AGPL-3.0-or-later everywhere**, including the native sources, with the
   SPDX header in every file
   ([ADR-0003](../adr/ADR-0003-licence-change-mpl-2-0-to-agpl-3-0-or-later.md)).
8. **File length:** target ≤ 600 lines, hard maximum 900 lines.
9. **Every new public item has a doc comment; every new module ships with
   at least one unit test.**
10. **No silent fakes.** A function that cannot do its job yet returns an
    explicit "not implemented" error or an explicit empty result, and the
    limitation is visible in the user interface.

---

## 2. Change classification

Every change belongs to exactly one class. The class determines the
artefacts that must accompany the change. Requirement identifiers follow the
`AREA-NNN` scheme of `REQUIREMENTS.md` (baseline 0.1).

| Class | Example | Required artefacts |
| --- | --- | --- |
| **A — Domain behaviour** | New library field, new search filter, new macro event | Requirement update in `REQUIREMENTS.md`; unit test; contract update if the public type changes |
| **B — Public API of a crate** | New public type or method, changed signature | ADR only if the *boundary* changes; otherwise a contract update in §3; consumer updates |
| **C — Layer or topology** | New crate, new layer, a dependency that crosses a layer | **New ADR**; update of `scripts/validate-repo.sh`; update of §3 and of `ARCHITECTURE.md` |
| **D — Platform seam** | New trait, new platform implementation | **New ADR** if a new seam is introduced; an implementation behind an existing trait needs no ADR; test with the test double |
| **E — Build, packaging, dependency set** | New dependency, new system library, new CI job | Licence check (`cargo deny`) green; contract update; ADR if it changes the toolchain story |
| **F — Audio engine implementation** | Change in the native engine or in the Rust port | Parity entry for every new or changed C ABI function; the measurement harness stays green; ADR-0004 exit criterion is evaluated |
| **G — Configuration surface** | New or renamed setting | `config/defaults.toml`, `config/schema.json` **and** the `Settings` struct change together; contract test stays green |
| **H — Documentation** | ADR, architecture, contract, plan | The documents only; no behaviour change |

Rules that are not negotiable:

* A class **C**, **D** or **E** change without an ADR does not merge.
* A class **G** change that touches only one of the three artefacts does
  not merge; the drift test is the gate.
* A class **F** change that adds a function to the C ABI without a parity
  entry does not merge.

---

## 3. Per-crate contracts

### 3.1 `core/phairdj-core` — shared vocabulary

**Purpose.** The foundation every other crate builds on: identifiers, value
types, the settings loader and the error hierarchy. It is the only crate
that every other crate may depend on.

**May depend on.** External crates only (`serde`, `serde_json`,
`thiserror`, `toml`, `directories`, `tracing`, `uuid`). No workspace
crate.

**Must not.**

* Perform I/O other than reading `config/defaults.toml` and the user's
  `settings.toml`; no network, no audio, no database, no UI.
* Contain a `cfg(target_os)` or any other platform branch (ADR-0007).
* Hard-code a configuration value that exists in the defaults file.
* Depend on `tokio`, on any engine, on any UI framework.

**Public types.** `TrackId`, `Deck`, `Gain`, `PhraseKind`,
`Settings` and its section structs (`AudioSettings`, `LibrarySettings`,
`StemsSettings`, `LyricsSettings`, `UiSettings`, `NetworkSettings`),
`Config`, `Error` / `Result`. The error hierarchy is the boundary type
of the whole workspace: every other crate converts into it.

**Test duty.** Defaults are sane and privacy-preserving (network features
off by default); the user override merges field by field and the user value
wins; save/reload is a round trip; the settings structure and
`config/defaults.toml` and `config/schema.json` stay in sync (class **G**
drift test).

### 3.2 `core/phairdj-library` — the local library

**Purpose.** The persistent track catalogue: SQLite storage, folder import
and search.

**May depend on.** `phairdj-core`; external `rusqlite` (bundled),
`serde`, `serde_json`, `thiserror`, `tracing`, `uuid`.

**Must not.**

* Touch the user's settings files or the configuration loader's internals.
* Contain platform branches; path handling goes through the seam traits
  once they exist (ADR-0007).
* Perform analysis (BPM, stems, lyrics); it stores the *state* of analysis,
  it does not implement it.
* Block the UI thread with a full scan; long operations are the caller's
  responsibility to schedule.

**Public types.** `Library`, `Track`, `AnalysisState`, `StemsState`,
`ImportOutcome`, `ScanReport`, `Query`, `search()`, `import_file()`,
`scan_folder()`, `SCHEMA_V1`, `CURRENT_VERSION`.

**Test duty.** Schema is created idempotently; a database with a newer
schema version is refused; search filters by text and BPM range and respects
the limit; import distinguishes added, duplicate and failed files.

### 3.3 `core/phairdj-macros` — transition macros

**Purpose.** Recording, editing and replaying user transitions as beat-locked
event sequences.

**May depend on.** `phairdj-core`; `serde`, `thiserror`, `tracing`.

**Must not.**

* Depend on an engine crate. The macro crate produces *events*; the
  application translates them into engine calls. (A future design may
  introduce an intent vocabulary trait in `core` — that is a class **C**
  change.)
* Invent its own channel vocabulary: the intent strings must match
  `config/keymap.toml`.
* Produce silent or simulated output while the recorder or the store is
  unimplemented.

**Public types.** `Macro`, `MacroEvent` (bar-relative `t_bar`, semantic
`channel`, `value`), the recorder/replay/store modules.

**Test duty.** Event round trip through serialization; channel names are
validated against the intent vocabulary; the replay plan is computed
without an engine.

### 3.4 `formats/phairdj-lyrics` — lyrics

**Purpose.** Lyrics discovery and synchronisation: embedded tags, sidecar
LRC files, cache, opt-in online lookup, local alignment.

**May depend on.** `phairdj-core`; `serde`, `thiserror`, `tracing`.

**Must not.**

* Perform a network request unless the caller explicitly allows it
  (`ResolveOptions.allow_network`) — the default is offline.
* Upload audio; only the metadata needed for a lookup may ever leave the
  machine.
* Depend on an engine or on the UI.

**Public types.** `Lyrics`, `LyricLine`, `LyricsSource`,
`ResolveOptions`, `resolve()`, `export_lrc()`.

**Test duty.** The resolution chain honours the priority order; the offline
case never touches the network; LRC export/import round trips.

### 3.5 `engines/phairdj-audio` — the audio engine

**Purpose.** The playback and mixer engine: decks, transport, mixer,
tempo control, waveform analysis. It is the safe Rust facade over the
native engine and, after the M3 milestone, the Rust engine itself.

**May depend on.** `phairdj-core`; external `serde`, `thiserror`,
`tracing`.

**Must not.**

* Expose the raw FFI to consumers. `unsafe` is confined to `ffi.rs` and
  to the module that replaces it; `lib.rs` is safe.
* Let a caller reach a C++ type, a C header or a C ABI code.
* Perform blocking work on the audio callback or on the UI thread.
* Change the public Rust API as part of the port
  ([ADR-0004](../adr/ADR-0004-native-cpp-audio-engine-as-provisional-step-towards-a-rust-port.md)):
  the API is the stable contract, the implementation changes behind it.
* Grow new capability in the native code that the Rust port would not
  re-implement.

**Public types.** `Engine`, `EngineConfig`, `WaveformPeaks`,
`StemWaveformPeaks`, `BridgeError` / `Result`, and the method set for
loading, transport, mixer, tempo, status, BPM and waveform computation.

**Test duty.** Argument validation (deck index, buffer counts, path
conversion); error mapping from `PhairdjResult` to `BridgeError`; the
handle is released exactly once. Native behaviour additionally has the
GoogleTest suite in `native/tests/`.

**Native sub-project.** `engines/phairdj-audio/native/` is a separate CMake
project with its own contract: C ABI only (no C++ types in the header),
result codes for every fallible function, realtime safety rules for the
callback, and a GoogleTest suite. It is temporary by decision (ADR-0004).

### 3.6 `engines/phairdj-midi` — MIDI

**Purpose.** MIDI device enumeration and input sessions; the raw-to-semantic
conversion of MIDI messages.

**May depend on.** `phairdj-core`; external `midir`, `serde`,
`thiserror`, `tracing`, `tokio`.

**Must not.**

* Block when no MIDI subsystem is available: device enumeration must return
  an empty list instead of an error, so the application starts on a machine
  without MIDI.
* Hold a device open longer than the session requires.
* Interpret musical semantics that belong to the library (key, BPM); it
  delivers events.

**Public types.** `MidiDeviceInfo`, `MidiSession`, `list_devices()`.

**Test duty.** Enumeration succeeds (possibly empty) on a machine without
MIDI devices; the session opens and closes cleanly.

### 3.7 `engines/phairdj-stems` — local AI stem separation

**Purpose.** Splitting a track into four stems locally, in the background,
with a disk cache and no upload.

**May depend on.** `phairdj-core`; external `ort` (ONNX Runtime),
`mlx-rs` (Apple Silicon only, target-gated), `symphonia`, `hound`,
`ndarray`, `tokio`, `async-broadcast`, `reqwest`, `directories`,
`dirs`, `num_cpus`, `serde`, `thiserror`, `tracing`, `uuid`.

**Must not.**

* Upload audio to a server — inference is local, always.
* Block the UI thread; inference runs on blocking worker threads.
* Saturate the CPU during playback: the concurrency limit keeps one core
  free.
* Produce silent or stub output when a backend is unavailable: a backend
  that cannot run reports itself unavailable or returns an explicit error.
* Hand-edit the stem cache layout in more than one place; all paths go
  through `paths.rs`.

**Public types.** `StemService`, `StemStatus`, `QueueJob`,
`StemPaths`, `StemBackend` (trait), `StemLabel`, `PcmBuffer`,
`InferenceRequest` / `InferenceResult`, `select_backend()`.

**Test duty.** The stem labels are stable (they are directory names); the
frame count matches samples divided by channels; enqueueing the same track
twice is idempotent; the cache hit path does not run inference; a missing
model is reported, not ignored.

### 3.8 `platform/phairdj-plugins` — extensibility

**Purpose.** Hosting third-party extensions: CLAP plugins, JavaScript
scripts, and the MCP bridge for agent-driven control.

**May depend on.** `phairdj-core`; and — as the layer allows —
`engines/` and `formats/` crates when a host needs to act through them.

**Must not.**

* Give a plugin direct access to the library database or the settings
  files; plugins act through the public APIs of the layers below.
* Run plugin code on the audio callback thread.
* Execute a plugin without supervision: a watchdog and an audit trail are
  part of the contract, not an optional extra.
* Expand the intent vocabulary beyond the one the keymap and the macro
  engine use.

**Public types.** `Plugin` (trait), `scan_plugins()`, and the modules
`clap`, `js`, `mcp`.

**Test duty.** Scanning finds nothing in a clean installation without
failing; the sandbox rejects the operations it must reject; the MCP audit
records every tool invocation.

### 3.9 `apps/desktop` — the application

**Purpose.** The user-facing shell: the window, the layout, the library
browser, the settings surface, and the wiring to the engines.

**May depend on.** Everything below it.

**Must not.**

* Contain domain logic: it renders state and dispatches intents.
* Touch the library database, the settings file or the stem cache directly;
  it uses the crates that own them.
* Call into FFI or include a native header.
* Contain a hard-coded configuration value.
* Simulate a feature: if the engine is not wired yet, the surface says so
  rather than pretending to work.

**Public types.** The binary `phairdj`; the application state and message
types are internal.

**Test duty.** The shell starts without an audio device, shows the real
library, and reports a library that cannot be read. Layout logic that can be
tested without a window is tested without a window.

---

## 4. Repository-level obligations

| Obligation | Enforced by |
| --- | --- |
| Layer direction, licence inheritance, SPDX headers, no TypeScript, no retired identifiers, file length, version consistency | `scripts/validate-repo.sh` |
| Formatting | `cargo fmt --all -- --check` |
| No warnings | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| Dependency licences compatible with AGPL-3.0-or-later | `cargo deny check licenses` (`deny.toml`) |
| No known vulnerabilities | `cargo audit` |
| Native engine builds and passes its tests | `cmake` + `ctest` in the `native` CI job |

## 5. Review checklist for a change

1. Which class (A–H) is this change? Are the required artefacts present?
2. Does the change add or alter a dependency edge? If so, is it allowed by
   the layer rules?
3. Does the change add a public item? Does it have a doc comment and a
   test?
4. Does the change touch configuration? Are the defaults file, the schema
   and the `Settings` struct changed together?
5. Does the change touch the native engine? Is there a parity entry?
6. Does the change add a platform branch? In which layer, and is it a trait
   implementation rather than a branch in the core?
7. Is the file-length limit respected?
8. Is the behaviour described somewhere — a requirement, an ADR or this
   contract?
