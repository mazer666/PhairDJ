# Third-Party Dependency Governance

Every third-party library, tool, model, or plugin format that PhairDJ
introduces must pass an architectural, licensing, security, and maintenance
review before it is used (`AGENTS.md`, ROLE-02, ROLE-06).

This file is the inventory. **It is updated in the same change as every new
dependency** — a new dependency without a row here is an incomplete change.

---

## 1. The rules for introducing a dependency

1. **Necessity** — explain why the standard library or the existing
   dependencies cannot solve the problem.
2. **Licence compatibility** — the component must be compatible with the
   distribution of PhairDJ under **AGPL-3.0-or-later**, on macOS and on Linux.
3. **Maintenance and security posture** — active maintenance, a visible
   security track record, and a tolerable transitive dependency set.
4. **Binary and platform cost** — acceptable size and build time for the
   Apple Silicon and Linux x86-64 targets.
5. **Architecture boundary** — an engine or an external provider sits behind a
   PhairDJ-owned interface (for example the `StemBackend` trait), never
   behind a direct call into a third-party library from the rest of the
   application.
6. **Inventory** — a row in this file, with the version taken from the
   `Cargo.lock` of the repository, never from memory.

The machine-enforced part of these rules is `deny.toml` plus the CI jobs
"Licences" (`cargo deny check licenses`) and "Security audit" (`cargo audit`).

---

## 2. How to read this inventory

- **Version** — the version resolved in the `Cargo.lock` of the repository.
  When a version is not pinned in the lock file (a system library or a model),
  the upstream version is named.
- **Licence** — the licence declared in the manifest of the component.
  Components marked *(declared)* could not be read from a local manifest
  during the offline documentation pass that wrote this file; the licence gate
  (`make licenses`) is the authoritative confirmation and must be green
  before a release.
- Nothing in this file is a licence approval. The approval is the result of
  `cargo deny check licenses`, and the review of the Chief Architect and the
  Security Engineer.

---

## 3. Rust crates (workspace dependencies)

| Crate | Used by | Purpose | Licence | Version |
|---|---|---|---|---|
| `iced` | `apps/desktop` | The user interface toolkit (plain Rust, no web view) | MIT | 0.13.1 |
| `tiny-skia` | `iced` (transitive) | Software rendering backend, so that the desktop shell builds without a GPU stack | BSD-3-Clause | 0.11.4 |
| `winit` | `iced` (transitive) | Window and input handling | Apache-2.0 | 0.30.13 |
| `cosmic-text` | `iced` (transitive) | Text shaping and layout | MIT OR Apache-2.0 | 0.12.1 |
| `rusqlite` | `core/phairdj-library` | The local library database (bundled SQLite) | MIT | 0.32.1 |
| `serde`, `serde_json` | all layers | Serialisation of settings, library rows, and macros | MIT OR Apache-2.0 | 1.0.228 / 1.0.149 |
| `toml` | `core/phairdj-core` | Reading `config/defaults.toml` and the user settings | MIT OR Apache-2.0 | 0.8.2 |
| `thiserror` | all layers | Deriving the error types of the project | MIT OR Apache-2.0 | 1.0.69 |
| `anyhow` | `apps/desktop` | Error context at the application boundary | MIT OR Apache-2.0 *(declared)* | 1.0.102 |
| `tracing`, `tracing-subscriber` | all layers | Diagnostics to the console | MIT | 0.1.44 / 0.3.23 |
| `uuid` | `core/phairdj-core`, `core/phairdj-library`, `engines/phairdj-stems` | Stable identifiers for tracks and jobs | Apache-2.0 OR MIT | 1.23.1 |
| `directories` | `core/phairdj-core`, `engines/phairdj-stems` | Locating the application data directory per platform | MIT OR Apache-2.0 | 5.0.1 |
| `dirs` | `engines/phairdj-stems` | User directory lookup (kept next to `directories` during the migration) | MIT OR Apache-2.0 *(declared)* | 5.0.1 |
| `tokio` | `engines/phairdj-midi`, `engines/phairdj-stems` | The asynchronous runtime for the non-realtime tasks | MIT *(declared)* | 1.52.2 |
| `async-broadcast` | `engines/phairdj-stems` | Fan-out of the progress events of the analysis jobs | MIT OR Apache-2.0 *(declared)* | 0.7.2 |
| `num_cpus` | `engines/phairdj-stems` | Sizing the analysis job pool | MIT OR Apache-2.0 *(declared)* | 1.17.0 |
| `futures`, `futures-util` | `engines/phairdj-stems` | Stream handling for the model download | MIT OR Apache-2.0 | 0.3.32 |
| `reqwest` | `engines/phairdj-stems` | The HTTP client for the model download | MIT OR Apache-2.0 *(declared)* | 0.12.28 |
| `midir` | `engines/phairdj-midi` | MIDI input/output on the supported platforms | MIT *(declared)* | 0.10.4 |
| `symphonia` | `engines/phairdj-stems` | Decoding of the audio formats for the analysis | BSD-3-Clause *(declared)* | 0.5.5 |
| `hound` | `engines/phairdj-stems` | Reading and writing the PCM/WAV files of the stem cache | MIT OR Apache-2.0 *(declared)* | 3.5.1 |
| `ort` | `engines/phairdj-stems` | The ONNX Runtime binding for the portable inference path | MIT *(declared)* | 2.0.0-rc.12 |
| `ndarray` | `engines/phairdj-stems` | The tensor type of the inference backend | MIT OR Apache-2.0 *(declared)* | 0.17.2 |
| `mlx-rs` | `engines/phairdj-stems` (macOS / Apple Silicon only) | The Rust binding of the Apple MLX framework | MIT *(declared)* | 0.25.3 |
| `criterion` | `engines/phairdj-audio` (dev) | The benchmark harness of the latency measurement | MIT OR Apache-2.0 *(declared)* | 0.5.1 |
| `tempfile` | several crates (dev) | Temporary directories in the tests | MIT OR Apache-2.0 *(declared)* | 3.27.0 |

**Vendored component**

| Component | Purpose | Licence | Version |
|---|---|---|---|
| `mlx-sys` in `vendor/mlx-sys` | The pinned low-level bindings of the Apple MLX C library; the workspace points at this copy through `[patch.crates-io]` | MIT (upstream: ml-explore) | 0.2.0 |

The vendored copy is never hand-edited. A change to it is a change of the
pinned upstream version and needs the review of the Chief Architect and the
Security Engineer.

**No JavaScript runtime is a dependency yet.** The module
`platform/phairdj-plugins/src/js/` is a stub; when a runtime is chosen, it
enters this table with its licence, its sandbox properties, and its security
review.

---

## 4. Native libraries (C and C++)

These are system libraries that the native audio engine links dynamically.
They are found with `pkg-config` in
`engines/phairdj-audio/native/CMakeLists.txt`; they are **not** Cargo
dependencies, so `cargo deny` does not see them — they are reviewed here.

| Component | Purpose | Licence | Notes |
|---|---|---|---|
| PortAudio (`portaudio-2.0`) | The cross-platform audio device layer of the native engine | MIT | Dynamically linked; the engine builds against the system installation |
| libsndfile (`sndfile`) | Reading and writing of the audio files | LGPL-2.1-or-later | Dynamically linked. The LGPL requires that the user can replace the library; the dynamic linking of the engine preserves that right, which is compatible with the AGPL distribution of the application |
| pthreads / system threads | The worker threads of the engine | system | Standard library of the platform |
| GoogleTest | The unit tests of the native engine | BSD-3-Clause | Build-time only, v1.15.2, fetched by CMake at configure time and not part of the shipped application; configure with `-DPHAIRDJ_FETCH_GTEST=OFF` when there is no network |

**Supply-chain notes**

- The native engine is compiled with `-Wall -Wextra -Wpedantic -Werror`, so a
  warning in a third-party header is a build failure.
- The GoogleTest fetch is a build-time download from GitHub. In an offline
  environment the option above avoids it. A pinned checksum for the fetch
  would be an improvement and is an open point for the owner.
- The Rust side links the native library dynamically and finds it through
  `PHAIRDJ_AUDIO_LIB_DIR`; the library is never vendored into the
  repository.

---

## 5. AI and machine-learning components

| Component | Role | Licence | Where it comes from |
|---|---|---|---|
| Apple MLX (C library) | Acceleration of the separation model on Apple Silicon | MIT | Vendored bindings in `vendor/mlx-sys`; the MLX framework itself is an external build dependency |
| ONNX Runtime | The portable inference runtime for the separation model | MIT | Not vendored: the runtime binary has to be provided on the machine. The `ort` crate is used with the `ndarray` feature only |
| HTDemucs (model weights) | The source-separation model that produces the four stems | MIT (upstream project) | Not shipped with the application; downloaded at the user's request into the application data directory |
| Whisper models (ggml) | The local speech recognition for the forced alignment of lyrics | MIT (upstream project) | Not shipped; the model is selected in `config/defaults.toml` → `[lyrics] whisper_model` |
| `clap` (host side) | The plugin format hosted by PhairDJ | MIT | The host implementation is part of this repository; the plugins themselves are third-party code supplied by the user |

The model weights are the only artefacts with a licence of their own in this
area, and they are not distributed with the application. When a model is
added, changed, or replaced, the row above is updated with the new model, its
upstream, its licence, and the download location.

---

## 6. Storage and data formats

| Component | Purpose | Licence |
|---|---|---|
| SQLite (bundled through `rusqlite`) | The local library database | Public domain (SQLite) |
| WAV / PCM | The working format of the engine and the current format of the stem cache | Format specification, no licence obligation |
| FLAC | The intended format of the stem cache | Format specification, no licence obligation. **No FLAC encoder is a dependency at the moment**: `engines/phairdj-stems/src/stitch.rs` writes WAV content under the `.flac` file names. When a real encoder is added, it enters this table |

The music files of the user are never modified, and the library database is
an index, not a copy.

---

## 7. Extension ecosystems

| Ecosystem | Relationship to the project | Licence of the ecosystem |
|---|---|---|
| CLAP | The plugin format hosted by the application; the plugins are loaded from the disk of the user and are third-party code | MIT (the format specification) |
| JavaScript | The scripting surface of the application; no runtime is integrated yet | The runtime is not chosen yet |
| MCP (Model Context Protocol) | The protocol through which an external AI agent calls the tools of the application | An open protocol; the transport carries no licence obligation for the project |

A plugin that the user installs carries its own licence, which the user
accepts when installing it. PhairDJ does not redistribute plugins.

---

## 8. Compatibility with AGPL-3.0-or-later

- The project itself is **AGPL-3.0-or-later** (`LICENSE`,
  `LICENSES/AGPL-3.0-or-later.txt`); every source file carries the matching
  SPDX header, and every crate manifest inherits the workspace licence.
- The allow list of `deny.toml` covers the licence families that the
  dependency set currently uses: AGPL-3.0-or-later, Apache-2.0 (with and
  without the LLVM exception), BSD-2-Clause, BSD-3-Clause, ISC, MIT, Unicode,
  CDLA-Permissive-2.0, CC0-1.0, Zlib, and MPL-2.0.
- The native libraries of section 4 are outside the reach of `cargo deny`
  because they are system libraries. Their licences are compatible: MIT for
  PortAudio, and LGPL-2.1-or-later for libsndfile under the conditions of
  dynamic linking. A change in the linking model of the native engine needs a
  new licence review.
- A dependency with a copyleft licence, a proprietary licence, or a
  non-commercial licence is not accepted without an explicit decision of the
  project owner and a Change Request.
- The licences of the plugin formats and of the model weights are reviewed
  separately, because those artefacts are not distributed with the application.

---

## 9. Procedure for a change in this file

1. Add or update the row of the component.
2. Run `make licenses` and `make audit`.
3. Have the Chief Architect review the architectural placement and the
   Security Engineer review the licence and the maintenance posture.
4. Mention the new dependency in the acceptance record of the change.
5. Never write a version that is not resolved in the `Cargo.lock` of the
   repository.
