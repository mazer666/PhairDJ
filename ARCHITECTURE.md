# PhairDJ — Architecture

**Scope.** This document describes how PhairDJ is put together: the layers and
crates, the data and control flow of a playback, the threading and latency
model, the error and state model, persistence, the plugin/MCP boundary, the
build and packaging boundaries, the test strategy, and the risks and open
decisions that are known today.

**Status of the description.** Every statement about the current
implementation was checked against the working copy. Where the code does not
yet do something, this document says so explicitly instead of describing the
intended behaviour. Intended behaviour is recorded in `REQUIREMENTS.md`
(the requirements baseline), in the ADRs in `docs/adr/`, and in the crate
contracts in `docs/design/BUILD-CONTRACT.md`.

**Vocabulary.** Requirement identifiers follow the `AREA-NNN` scheme of
`REQUIREMENTS.md` (baseline 0.1, currently a draft awaiting owner sign-off).
This document names requirement IDs only where the requirement is directly
relevant; the requirements baseline remains the source of truth for
behaviour.

---

## 1. System overview

### 1.1 Layers

PhairDJ is a Cargo workspace with nine crates in five layers. The layer of a
crate is defined by its directory, and the dependency direction is strictly
downward.

```text
apps/       phairdj-desktop      executable shell (iced UI)
   │  depends on
platform/   phairdj-plugins      host integrations: CLAP, JS, MCP
   │  depends on
engines/    phairdj-audio        playback/mixer engine (safe Rust facade)
            phairdj-midi         MIDI devices and events
            phairdj-stems        local AI stem separation
   │  depends on
formats/    phairdj-lyrics       lyrics formats and alignment
   │  depends on
core/       phairdj-core         identifiers, settings, error hierarchy
            phairdj-library      SQLite library (store, import, search)
            phairdj-macros       macro recording and replay
   │  depends on
        (nothing)
```

The rule is enforced mechanically by `scripts/validate-repo.sh`, which
derives each crate's layer from its path and rejects a dependency on a
forbidden layer. The same script also rejects the retired top-level
directories `crates/`, `native/` and `tools/`.

### 1.2 Crates

| Crate | Layer | Purpose | Workspace-internal dependencies (today) |
| --- | --- | --- | --- |
| `phairdj-core` | core | Shared vocabulary: `TrackId`, `Deck`, `Gain`, `PhraseKind`, `Settings`, project-wide `Error`. | none |
| `phairdj-library` | core | Local library: SQLite store, folder import, search. | `phairdj-core` |
| `phairdj-macros` | core | Transition macros: event model, recording, replay. | `phairdj-core` |
| `phairdj-lyrics` | formats | Lyrics resolution chain and LRC export. | `phairdj-core` |
| `phairdj-audio` | engines | Playback engine: safe Rust facade over the native engine (see §3). | `phairdj-core` |
| `phairdj-midi` | engines | MIDI device enumeration and input sessions. | `phairdj-core` |
| `phairdj-stems` | engines | Local stem separation: job queue, ONNX and MLX backends, overlap-add stitching, disk cache. | `phairdj-core` |
| `phairdj-plugins` | platform | Plugin hosts: CLAP host, JavaScript sandbox, MCP bridge. | `phairdj-core` |
| `phairdj-desktop` | apps | The application: iced UI, library browser, settings surface. | `phairdj-core`, `phairdj-library` |

The dependency column reflects what the manifests declare **today**, not the
full allowance of the layer rules. `phairdj-plugins` is allowed to use the
engines but does not yet; `phairdj-desktop` does not yet use
`phairdj-audio`, `phairdj-midi`, `phairdj-stems` or `phairdj-lyrics`.

### 1.3 Design decisions behind the layout

* Layered crates with a one-way dependency direction
  ([ADR-0002](docs/adr/ADR-0002-workspace-topology-and-dependency-direction.md)).
* Clean-room reimplementation with a documented provenance boundary
  ([ADR-0001](docs/adr/ADR-0001-clean-room-reimplementation-of-a-dj-professional-clone.md)).
* AGPL-3.0-or-later for the whole tree, including the native sources
  ([ADR-0003](docs/adr/ADR-0003-licence-change-mpl-2-0-to-agpl-3-0-or-later.md)).
* The native C++ audio engine is a **provisional** implementation on the way
  to a Rust engine
  ([ADR-0004](docs/adr/ADR-0004-native-cpp-audio-engine-as-provisional-step-towards-a-rust-port.md)).
* A pure-Rust user interface on iced with the `tiny-skia` software renderer
  ([ADR-0005](docs/adr/ADR-0005-pure-rust-user-interface-with-iced-instead-of-tauri-and-typescript.md)).
* Platform order macOS → Linux → Windows
  ([ADR-0006](docs/adr/ADR-0006-platform-order-macos-then-linux-then-windows.md)).
* Platform differences as trait implementations, not as target-conditional
  branches in the core
  ([ADR-0007](docs/adr/ADR-0007-separation-of-core-and-platform-through-traits.md)).
* One configuration source of truth with an enforced schema
  ([ADR-0008](docs/adr/ADR-0008-configuration-centralisation-and-schema-contract.md)).

---

## 2. Runtime processes

PhairDJ is a single desktop process today. The optional components are
in-process libraries and threads, not separate services.

| Component | Kind | Notes |
| --- | --- | --- |
| `phairdj` (desktop binary) | process | iced application; the only executable in the workspace. |
| Audio engine | in-process native library | `libphairdj_audio`, loaded dynamically; started with the application. |
| Stem analysis | Tokio tasks in-process | Job queue with a concurrency semaphore. |
| MIDI input | in-process, device-owned thread | `midir` delivers messages on the driver's callback thread. |
| MCP bridge | in-process, to be defined | The `mcp` module exists but its transport is not yet specified. |

The absence of a separate service process is a deliberate consequence of the
"local, no cloud" product commitment: everything the application needs runs
on the user's machine.

---

## 3. Playback: data and control flow

The following describes the path a signal takes and the path a user action
takes. It is written against the current code; the wiring between the desktop
shell and the engine is still an open milestone (M2).

### 3.1 Audio path (decks → mixer → output)

```text
audio file on disk
   │
   ▼
Decoder (native/src/decoder.cpp)          background thread, one per deck
   │  decoded PCM frames
   ▼
RingBuffer (native/src/ringbuffer.hpp)    lock-free SPSC, no allocation
   │
   ▼
Deck (native/src/deck.cpp)                playback position, tempo ratio,
   │                                      gain, stem gains
   ▼
Mixer (native/src/mixer.cpp)              sums both decks, crossfader,
   │                                      master gain
   ▼
PortAudioBackend (native/src/portaudio_backend.cpp)
   │  realtime callback, configured sample rate and buffer size
   ▼
output device (CoreAudio / ALSA / whatever PortAudio offers)
```

The decks, the mixer and the backend are owned by the opaque
`PhairdjEngine` handle; the whole graph lives in the C++ engine and is
reached from Rust only through the C ABI.

### 3.2 Control path

```text
user input (mouse / keyboard / MIDI / macro replay)
   │
   ▼
iced application (apps/desktop/src/main.rs)  — state, intent dispatch
   │
   ▼
safe Rust facade (engines/phairdj-audio/src/lib.rs)
   │  validates arguments, converts errors, hides unsafe
   ▼
C ABI (native/include/phairdj_engine.h)     — PhairdjResult status codes
   │
   ▼
engine implementation (native/src/engine.cpp)
```

The safe facade is the contract that the Rust port will keep
([ADR-0004](docs/adr/ADR-0004-native-cpp-audio-engine-as-provisional-step-towards-a-rust-port.md)):
the public Rust API — `Engine`, `EngineConfig`, `WaveformPeaks`,
`BridgeError` and the method set — stays stable while the implementation
behind it is replaced.

### 3.3 Control surface

The C ABI currently exposes, per deck: load, load with four stems, play,
pause, seek (in frames), position, fader, per-stem gain, is-playing,
is-loaded, BPM analysis and retrieval, tempo ratio get/set, tempo nudge,
waveform peak computation, stem waveform peak computation and total frame
count. Globally: create/destroy, run state, crossfader and master gain.

The safe facade additionally offers `sync_tempo`, which reads both decks'
BPM and applies the ratio that matches the opposite deck.

### 3.4 Stem path

```text
track (TrackId)
   │
   ▼
StemService (engines/phairdj-stems/src/queue.rs)
   │  Tokio task, concurrency limited by a semaphore
   ▼
StemBackend (engines/phairdj-stems/src/backend.rs)
   │  ONNX Runtime (ort) everywhere; MLX (mlx-rs) on Apple Silicon
   ▼
InferenceResult — four PCM buffers (vocals, drums, bass, other)
   │
   ▼
Stitcher (engines/phairdj-stems/src/stitch.rs)  overlap-add with half-Hann crossfade
   │
   ▼
FLAC files (engines/phairdj-stems/src/paths.rs)   cache/stems/<track-id>/*.flac
   │
   ▼
engine: load_stems() on a deck
```

Status changes are published on an `async-broadcast` channel, so several
subscribers (the UI, a status panel, the MCP bridge) can observe the same
job without polling.

### 3.5 Macro path

`phairdj-macros` defines the event model (`Macro`, `MacroEvent` with a
bar-relative timestamp, a semantic channel name and a value) and the
recorder/replay/store modules. The event capture itself is not wired to the
engine yet — `record_start` returns a placeholder id and `record_stop`
returns "not implemented". The channel vocabulary is intended to match the
intent strings of `config/keymap.toml` (`deck.A.toggle_play` and
friends); the replay engine must translate an intent into an engine call.

---

## 4. Threading and latency model

### 4.1 Threads

| Thread | Owner | Rules |
| --- | --- | --- |
| Realtime audio callback | PortAudio (native) | Must not allocate, must not lock, must not call into the UI. Reads the mixer state, fills the output buffer, returns. |
| Prefetch threads | one per deck (native) | Decode ahead into the ring buffer; the only producer side of the SPSC ring buffer. |
| Engine control | caller thread | Public setters are atomic; a mutex protects only non-realtime control state (beatgrids, loaded paths). |
| UI / application | main thread (iced) | Renders and dispatches intents; never performs blocking analysis. |
| Stem jobs | Tokio tasks | Inference runs on blocking worker threads; the queue limits concurrency so that a core stays free for playback. |
| MIDI input | driver callback thread (midir) | Receives raw messages; must hand off quickly. |

The native engine documents this model in `native/src/engine.cpp`: the
callback is realtime, one prefetch thread per deck, and all public setters
are atomic so they are safe to call from any thread. The Rust facade marks
the handle `Send + Sync` on that basis and exposes the blocking calls
(`analyse_bpm`, `compute_waveform`, `compute_stem_waveforms`) with the
explicit instruction to call them from a worker thread.

### 4.2 Latency budget

No latency measurement is published in this repository today. The following
are **targets** to be measured and recorded, not results:

* End-to-end control-to-output latency for the mixer path, measured with a
  documented method, on the reference machine of the acceptance protocol.
* The same measurement for the Rust engine after the port, compared against
  the C++ baseline recorded in M2 (see
  [ADR-0004](docs/adr/ADR-0004-native-cpp-audio-engine-as-provisional-step-towards-a-rust-port.md)).
* The contribution of the configured buffer size: `audio.buffer_size`
  defaults to 128 frames, and `config/defaults.toml` documents the
  resulting one-way figure at 44 100 Hz in a comment. The authoritative
  number is the one the measurement harness produces.

The measurement harness and the recorded baseline are a precondition of the
M3 exit criterion; until they exist, no latency claim in this repository is
a fact.

### 4.3 Realtime safety rules

1. No allocation, no locking and no I/O in the audio callback.
2. Communication between the decode threads and the callback uses lock-free
   single-producer/single-consumer buffers with acquire/release ordering.
3. All parameters that the user can change while audio is running are
   applied through atomics or through parameter smoothing, never through a
   mutex on the callback path.
4. Blocking work (BPM analysis, waveform computation, model inference,
   library scans) never runs on the callback thread or on the UI thread.
5. The stem queue reserves CPU for playback: `stems.max_parallel_jobs = 0`
   means "performance cores minus one".

---

## 5. Error and state model

### 5.1 Errors

`phairdj-core` owns the project-wide error type:

```text
phairdj_core::Error
├── Settings(String)            settings file could not be read or parsed
├── FileNotFound { path }
├── Io(std::io::Error)
├── Toml(toml::de::Error)
├── Json(serde_json::Error)
├── Database(String)            used by phairdj-library
└── Other(String)                wrapped error of an external library
```

Each sub-crate defines its own precise error type and converts into the
core type, so that the application layer handles failures uniformly:

* `phairdj-audio`: `BridgeError` (`CreateFailed`, `InvalidArg`, `Io`,
  `Internal`, `BadPath`) → `CoreError::Other`.
* `phairdj-library`: `LibraryError` (`Sqlite`, `UnsupportedSchema`,
  `NotFound`) → `CoreError::Database`.
* `phairdj-stems`, `phairdj-midi`, `phairdj-lyrics`: use
  `phairdj_core::Error` directly.

The C ABI reports failures as `PhairdjResult` status codes (`Ok`,
`InvalidArg`, `NotReady`, `Io`, `Internal`); the Rust facade maps them
onto `BridgeError`. A C++ error never reaches the UI as a raw code.

### 5.2 State

* **Library state** lives in SQLite as explicit columns, so that a restart
  never loses it: `analysis_state` (`raw`, `beatgrid`, `full`,
  `failed`), `stems_state` (`pending`, `running`, `cached`,
  `failed`), and the lyrics state column.
* **Engine state** is owned by the native engine: what is loaded on a deck,
  the playback position, the tempo ratio, the beatgrid, the loaded stem
  paths. The Rust facade exposes it as queries (`is_playing`, `is_loaded`,
  `position`, `total_frames`, `get_bpm`, `get_tempo_ratio`).
* **Job state** in `phairdj-stems` is a `StemStatus` stream
  (`Pending`, `ModelDownloading`, `Running`, `Cached`, `Failed`)
  published over a broadcast channel.
* **Application state** in the desktop shell is a plain `Application` struct
  holding the library rows, a status line and the current mixer values. The
  UI owns no authoritative state; it renders what the layers below report.
* **Value types are clamped at construction**: `Gain::new` clamps to
  `[0.0, 1.0]`, fader and gain setters clamp before they reach the engine,
  and the tempo ratio is clamped to `[0.5, 2.0]` in the native layer.

### 5.3 Failure handling principles

* No failure is simulated. The desktop shell reports an unreadable library
  in its status line instead of showing an empty list as if it were
  correct.
* Background work reports its failure into the state model
  (`Failed` variants), so the UI can show it.
* A missing optional artefact degrades one feature, not the application: no
  model file means the stem backend reports the missing model, not a crash.

---

## 6. Persistence

### 6.1 Library database

* Location: the platform-local data directory, `library.db`
  (`phairdj_core::config::library_database_path`).
* Engine: SQLite via `rusqlite` (bundled feature), one connection per
  `Library` handle.
* Pragmas set on open: `journal_mode = WAL`, `synchronous = NORMAL`,
  `foreign_keys = ON`, `busy_timeout = 5 s`.
* Schema version: `schema_version` table, current version 1
  (`CURRENT_VERSION`, `SCHEMA_V1`). Opening a database that is *newer*
  than the build is refused with `UnsupportedSchema` — a downgrade never
  silently corrupts data.
* Tables: `tracks` (path, rel_path, title, artist, album, isrc, duration,
  sample rate, channels, bitrate, bpm, key, energy, first beat, import and
  analysis timestamps, the three state columns, notes) with indexes on
  `artist`, `bpm` and `key`.
* Migration path: the v1 baseline is applied idempotently on every open;
  later versions add numbered migrations in `schema.rs`.
* Search: `LIKE` on title/artist/album plus BPM range, ordered and
  limited. Full-text search (FTS5) is planned but not implemented.
* Import: recursive folder walk, filtered by a fixed list of audio
  extensions, deduplicated by absolute path; the report counts added,
  duplicate, skipped and failed files.

### 6.2 Settings

* Shipped defaults: `config/defaults.toml`, read-only at runtime.
* User overrides: `settings.toml` in the platform-local configuration
  directory; written atomically (temporary file + rename).
* Merge order: built-in `Default` → `config/defaults.toml` → the user's
  file; user values win, absent keys keep the previous value.
* Schema: `config/schema.json` describes the same shape with enumerations
  and bounds. It is **not yet validated** at runtime or in CI — this is the
  gap that
  [ADR-0008](docs/adr/ADR-0008-configuration-centralisation-and-schema-contract.md)
  closes.
* Keymap: `config/keymap.toml` maps key names to intent strings. It is not
  yet consumed by code.

### 6.3 Caches and models

| Artefact | Location | Contents |
| --- | --- | --- |
| Stem cache | `<data-dir>/cache/stems/<track-id>/` | `vocals.flac`, `drums.flac`, `bass.flac`, `other.flac` |
| Model files | `<data-dir>/models/` | `htdemucs.onnx` (and `htdemucs.safetensors` for the MLX path) |

The stem cache is separate from the library database so that it can be
deleted without touching settings or the library. A cache hit is detected by
checking that all four stem files exist. `library.stem_cache_gb` and
`library.backup_count` are declared in the settings but the eviction and
backup logic is not implemented yet.

---

## 7. Plugin and MCP boundary

`platform/phairdj-plugins` is the extensibility layer. It defines one
common trait:

```text
trait Plugin {
    fn id(&self) -> &str;      // e.g. "io.phairdj.echo"
    fn name(&self) -> &str;
    fn version(&self) -> &str;
}
```

and three host modules:

* **CLAP** — `clap/host.rs`, `clap/scanner.rs`, `clap/watchdog.rs`:
  hosting of CLAP plugins, discovery of bundles, and supervision of a
  misbehaving plugin.
* **JavaScript** — `js/api.rs`, `js/sandbox.rs`: the scripting API and
  its sandbox.
* **MCP** — `mcp/tools.rs`, `mcp/audit.rs`: the tool surface exposed to
  an agent and its audit trail.

All of these modules currently contain only their licence header and are
skeletons; `scan_plugins()` returns `Ok(())` without scanning. The
boundary is therefore decided but not yet implemented.

**Boundary rules.** Plugins run outside the core: they never see the
library database or the settings files directly, they act through the
engines' public APIs, and their calls are subject to the same error model as
any other caller. The MCP bridge exposes the same intent vocabulary as the
keymap. The MCP transport (stdio, local socket) is an open decision; the
audit module implies that agent-driven deck control must be traceable.

---

## 8. Build and packaging boundaries

### 8.1 Build systems

| Artefact | Build system | Output |
| --- | --- | --- |
| Rust workspace | Cargo (resolver 2) | libraries + the `phairdj` binary |
| Native audio engine | CMake ≥ 3.27, C++20 | `libphairdj_audio`, linked dynamically |
| Native engine tests | CMake + GoogleTest (fetched at configure time) | `ctest` suite |

`engines/phairdj-audio/build.rs` resolves the native library directory from
the `PHAIRDJ_AUDIO_LIB_DIR` environment variable (default
`engines/phairdj-audio/native/build`) and emits the link directives. When
the directory does not exist it emits a **warning**, not an error, so
`cargo check` and IDE tooling work without the native toolchain; the actual
linking happens when the desktop binary is built.

The native engine needs system libraries: PortAudio and libsndfile,
discovered through `pkg-config`, plus pthreads.

### 8.2 Local entry points (`Makefile`)

`make ci` runs the full gate: `structure` (the structural gate),
`fmt-check`, `lint` (`cargo clippy -- -D warnings`), `test`,
`test-native` (CMake build + `ctest`), `licenses` (`cargo deny check
licenses`). `make ci-rust` is the reduced gate for environments without the
native toolchain. Additional targets: `build`, `run`, `docs`, `audit`,
`clean`.

### 8.3 CI (`.github/workflows/ci.yml`)

Five jobs, all without write permissions and without secrets:

| Job | Runner | Content |
| --- | --- | --- |
| `structure` | ubuntu-latest | `scripts/validate-repo.sh` |
| `rust` | ubuntu-latest | fmt check, clippy, `cargo test --workspace --all-features`, `cargo doc` |
| `native` | self-hosted macOS + Linux | CMake configure, build, `ctest` |
| `licenses` | ubuntu-latest | `cargo deny check licenses` |
| `security` | ubuntu-latest | `cargo audit` |

The native job is self-hosted because it needs real audio hardware for a
meaningful engine test; the Rust job stays on hosted runners.

### 8.4 Packaging

There is **no packaging definition yet** — no installer, no bundle format,
no signing story, no update mechanism. The relevant boundary decisions that
are already fixed:

* The application is a native binary; the UI adds no web assets and no
  JavaScript runtime.
* `config/defaults.toml` and `config/keymap.toml` are data files that
  must be located at runtime; the loader takes the defaults path as a
  parameter and falls back to the built-in defaults with a warning if the
  file is missing.
* `license.workspace = true` and `publish.workspace = true` mean the
  crates are not published to a registry; distribution happens as an
  application release that ships the corresponding source of the AGPL work.
* Platform-specific dependencies are declared per target in the manifest
  (the `mlx-rs` target section is the current example).

---

## 9. Test strategy

| Level | Mechanism | Scope |
| --- | --- | --- |
| Unit (Rust) | `#[cfg(test)]` modules inside each crate | Value semantics, settings merge and round-trip, search queries, argument validation, path helpers, stem label stability |
| Unit (native) | GoogleTest in `native/tests/` | `engine_stub_test`, `ringbuffer_test`, `bpm_test` |
| Structural | `scripts/validate-repo.sh` | Layer rules, licence inheritance, SPDX headers, absence of TypeScript, absence of retired identifiers, file length, version consistency |
| Static analysis | `cargo clippy -- -D warnings`, `cargo fmt --check` | Whole workspace |
| Licence | `cargo deny check licenses` | Dependency licence compatibility with AGPL-3.0-or-later |
| Security | `cargo audit` | Known vulnerabilities in the dependency set |
| Benchmark | Criterion, `engines/phairdj-audio/benches/latency.rs` | Control-path latency of the engine facade |

Gaps that the current state has, listed in §10, include a benchmark that does
not compile (it imports the crate under the name `phairdj_engine_bridge`
while the crate is `phairdj-audio`) and a schema that is not validated.

The acceptance matrix (which device, which platform, which manual procedure)
is defined in the acceptance protocol under `docs/acceptance/`.

---

## 10. Known risks and open decisions

### 10.1 Open decisions

| # | Question | Where it is decided |
| --- | --- | --- |
| 1 | When and how does the native C++ engine give way to the Rust engine, and which backend does the Rust engine use? | [ADR-0004](docs/adr/ADR-0004-native-cpp-audio-engine-as-provisional-step-towards-a-rust-port.md) (exit criterion defined; M3) |
| 2 | Which trait set and which concrete implementations implement the platform seams? | [ADR-0007](docs/adr/ADR-0007-separation-of-core-and-platform-through-traits.md) |
| 3 | Which JSON Schema implementation validates the settings contract? | [ADR-0008](docs/adr/ADR-0008-configuration-centralisation-and-schema-contract.md) |
| 4 | What is the MCP transport, and which deck intents are exposed to an agent? | not yet decided — `docs/adr/` |
| 5 | How is the application packaged and updated per platform? | not yet decided |
| 6 | Which keymap intents does the macro engine implement first? | not yet decided |

### 10.2 Risks

* **Latency and realtime safety during the engine port.** The Rust
  implementation must not be worse than the recorded C++ baseline under the
  same measurement method, and must preserve the realtime invariants (no
  allocation, no locking in the callback). Both are measurable, and the
  measurement harness is a prerequisite — see ADR-0004.
* **PortAudio as the current audio backend.** It is a conservative,
  long-standing library with per-platform device behaviour; the Rust port
  may replace it, but that decision needs M2 measurements.
* **Portability of the native build.** The native engine needs CMake, a C++
  toolchain, PortAudio and libsndfile. Until M3, a build of the desktop
  application on a fresh machine needs the native library pre-built; the
  failure mode is a link error at packaging time, not a compile error.
* **The stems feature is not usable end-to-end yet.** The MLX backend
  reports itself unavailable, and the ONNX backend requires a model file
  that is downloaded at runtime from a Hugging Face URL; the download code
  does not verify a checksum, so a corrupted or substituted model file
  would be used silently. The model download and its verification are
  open work with a security dimension.
* **The library importer ignores parts of its own settings.** The defaults
  file documents `library.ignore_files` and `library.follow_symlinks`,
  but the scanner applies neither yet; it filters by file extension only.
* **Unimplemented features look implemented at the API level.** The macro
  recorder and the store, the lyrics resolver, the plugin scanners and the
  MCP tools exist as modules with public types but do not perform their
  documented work. Each returns an explicit "not implemented" error or an
  empty result — never a silent fake — but the distinction has to be kept
  visible in the UI.
* **The benchmark does not compile.** `benches/latency.rs` imports
  `phairdj_engine_bridge`; the crate is `phairdj-audio`. The benchmark
  target is therefore excluded from the workspace build until it is fixed,
  which also means there is no latency measurement yet.
* **File length drift.** `engines/phairdj-stems/src/queue.rs` is roughly
  820 lines, above the 600-line target of the repository convention (the
  hard limit of 900 is not exceeded). The structural gate reports it as a
  warning.
* **Documentation drift.** Several module comments still use the crate's
  former name (`phairdj-engine-bridge`) and refer to specification
  documents under `specs/` that live in the quarantined legacy archive.
  The code comments should point at the current documents.

### 10.3 Deliberate omissions

This document does not specify the mixer signal path in detail, the beatgrid
algorithm, the stem overlap-add parameters, the plugin API surface, or the
keymap intent vocabulary. Those belong to the design documents of the
respective crates and to the requirements baseline.

---

## 11. References

* Requirements baseline: `REQUIREMENTS.md` (levels referenced here:
  core/types, settings, library, audio engine, stems, plugins, UI,
  build/release).
* Decisions: `docs/adr/` — ADR-0001 through ADR-0008, linked throughout
  this document.
* Crate contracts: `docs/design/BUILD-CONTRACT.md`.
* Project plan and risks: `ROADMAP.md`, `QUALITY.md`, `docs/project/`.
* Legacy archive (quarantined, not a build input): `docs/legacy/`.
* Repository gates: `scripts/validate-repo.sh`, `scripts/check-file-size.sh`.
