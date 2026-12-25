# PhairDJ Product Requirements

**Requirements baseline:** 0.1
**Status:** Draft baseline, awaiting owner sign-off
**Rule:** Requirements are the source of truth for behaviour. Code does not silently redefine them. Every requirement carries a stable identifier of the form `AREA-NNN`; identifiers are never reused or renumbered.

---

## 1. Purpose

This document states what PhairDJ must do, in verifiable terms, so that engineering, quality assurance and product decisions share one reference. PhairDJ is a clean-room reimplementation of a professional algorithmic-riddim DJ application: two decks, local analysis, local stem separation, programmable transitions, and a fully local library — without streaming-service integration, video mixing, cloud lock-in, or telemetry.

Requirements are written to be testable. Each requirement defines observable acceptance criteria with numeric thresholds, a verification method, and its dependencies. No criterion in this document reports a measured result; every threshold is a target that a verification run must demonstrate.

## 2. Baseline 0.1

- **Baseline version:** 0.1 (first product baseline of the clean-room reimplementation).
- **Licence:** AGPL-3.0-or-later for the whole workspace, including the desktop application and all bundled crates.
- **Workspace topology:** `core/`, `engines/`, `formats/`, `platform/`, `apps/` with strictly downward dependency direction.
- **User interface:** entirely Rust (iced). No TypeScript, no web view, no bundled browser runtime.
- **Platform order:** macOS first, Linux second, Windows later. The order is binding.
- **Documentation language:** English. Commit messages: English.
- **Prior baseline:** the PhraseDJ specifications under `docs/legacy/specs-phrasedj/` are the domain reference. They are an input, not a contract: no text is copied verbatim, and every requirement below is re-derived for the topology and decisions above.

## 3. Scope

### 3.1 In scope for this baseline

- Two-deck mixing engine with low-latency local audio output.
- Beatgrid, BPM, phrase, key and energy analysis on import.
- Local stem separation (four stems: vocals, drums, bass, other).
- Transition recording, editing, storage and replay.
- Lyrics from local sources, with an explicitly opt-in network fallback and local forced alignment.
- MIDI input with MIDI learn, plus full keyboard and mouse operation.
- Plugin host (CLAP) and an MCP bridge for external agents.
- Local library in SQLite with import, search, crates and analysis persistence.
- Mixer: per-deck EQ, filter, crossfader, pitch, master chain.
- Documented latency, memory, CPU and startup budgets.
- Strictly offline operation for every core workflow; no telemetry.
- Accessibility, privacy and documentation obligations.

### 3.2 Explicit non-goals for this baseline

The following are **not** part of PhairDJ and are recorded here so that their absence is a decision, not a gap. No hook, placeholder, stub or configuration switch for them shall exist in the baseline. A future fork or an explicitly licensed plugin may add them; the core shall not.

| Non-goal | Statement |
|---|---|
| Video mixing | No video decoding, no video output, no VJ or lighting control. |
| Streaming-service clients | No Spotify, TIDAL, Beatport or SoundCloud integration of any kind. |
| Cloud synchronisation | No cloud library, no cloud settings, no account system. |
| Telemetry and analytics | No usage analytics, no crash reporting to a remote service, no A/B testing. |
| Subscriptions and paywalls | No paid tiers, no in-app purchases, no ads. |
| Social features | No sharing service, no follow graph, no comments. |
| DRM handling | No built-in DRM or encrypted-media support. |

The Windows platform track is **not** a non-goal but a deferred track; it is recorded as the requirement `PLATFORM-008` with the priority *Later*.

### 3.3 Actors

| Actor | Description | Primary needs |
|---|---|---|
| **Hobby DJ** | Plays at home for friends, learning the craft | Fast setup, forgiving interface, local analysis, no subscription |
| **Working DJ** | Plays 2–4 hour sets in small venues | Crash-free operation, controller support, panic mute, instant recovery |
| **Producer / curator** | Auditions and prepares tracks | Stem control, macros, plugin host, scriptable behaviour |
| **Tinkerer / contributor** | Extends the tool | Clean crate boundaries, documented APIs, plugin and MCP surfaces |
| **Automation agent** | An external AI agent driving PhairDJ through the MCP bridge | Curated, rate-limited, audited tool set; no ambient access |
| **Project owner** | Sets scope, licence, platform order and baselines | Traceable requirements, explicit non-goals, documented deviations |

## 4. Glossary

Domain vocabulary is defined in [`GLOSSARY.md`](GLOSSARY.md) at the repository root (DJ terms: beatgrid, crossfader, keylock, phrase, stems; engineering terms: audio callback, realtime-safe, SPSC ring buffer, LRC, MCP; project terms: baseline, requirement identifier, acceptance record). That file is the normative vocabulary source. The historical PhraseDJ vocabulary under `docs/legacy/specs-phrasedj/glossary.md` is the input from which it was derived and is not normative.

Terms introduced or redefined by this baseline:

| Term | Meaning in PhairDJ 0.1 |
|---|---|
| **Baseline** | A frozen, versioned set of requirements. This document is baseline 0.1. |
| **Preset** | Default behaviour that is enabled and expected by every user. |
| **Optional** | Available, but not enabled, not shown, or not applied by default. |
| **Later** | Intentionally deferred beyond this baseline; the requirement stays visible with the status *later* until its entry condition is met. In baseline 0.1 this applies to `PLATFORM-008` (Windows platform track). |
| **Acceptance record** | A signed-off file under `docs/acceptance/` proving a requirement's criteria are met; format defined in `docs/acceptance/README.md`. |
| **Realtime path** | Code that executes inside the audio callback. Strictly bounded: no allocation, no locks, no blocking system calls. |
| **Core workflow** | Import, playback, mixing, analysis, macro replay and library management. |
| **Track** | An audio file known to the library, identified by a UUID. |
| **Macro** | A time-ordered, beat-anchored sequence of control events that can be replayed. |

## 5. Traceability

| Area | Prefix | Owned by | Legacy domain source |
|---|---|---|---|
| Product principles and scope | `CORE` | Product & Requirements | 00-overview.md |
| Platform and packaging | `PLATFORM` | Platform | 00-overview.md, 12-build-release.md |
| Audio engine and output | `AUDIO` | Audio | 02-audio-engine.md |
| Decks and transport | `DECK` | Audio / UI | 02-audio-engine.md, 04-ui-ux.md |
| Library and persistence | `LIB` | Core | 07-library.md |
| Tempo, beatgrid and analysis | `BPM` | Core / Stems | 02-audio-engine.md §6, 03-ai-stems.md |
| Stem separation | `STEM` | Stems | 03-ai-stems.md |
| Mixer and master chain | `MIXER` | Audio | 02-audio-engine.md §10, 04-ui-ux.md |
| Transition macros | `MACRO` | Macros | 05-transitions-macros.md |
| Lyrics | `LYR` | Lyrics | 06-lyrics.md |
| MIDI, keyboard, mouse | `MIDI` | MIDI | 08-midi-input.md |
| Plugins and agents | `PLUG` | Platform | 09-plugin-system.md |
| User interface | `UI` | Desktop | 04-ui-ux.md |
| Performance budgets | `PERF` | Audio / Desktop | 10-performance.md |
| Quality assurance | `QA` | QA | 11-testing-qa.md |
| Security and privacy | `SEC` | Platform / QA | 00-overview.md §4, 09-plugin-system.md §9 |
| Documentation | `DOC` | All | 12-build-release.md |
| Performance sampler | `SAMPLER` | Audio / Desktop | none — new in this baseline |
| Master mix recording | `RECORD` | Audio / Desktop | none — new in this baseline |

### 5.1 Crosswalk to the roadmap area keys

The roadmap groups the work into coarse area keys. The identifiers of this document are finer-grained and are the ones to be cited. The table maps a roadmap area key to the prefixes of this document; the authoritative milestone-to-identifier mapping is maintained by the planning workstream in `docs/project/PLAN.md` §7.

| Roadmap area key | Prefixes in this document | Note |
|---|---|---|
| `AREA-AUDIO` | `AUDIO`, `MIXER`, `DECK` | The engine, the mixer chain and the deck behaviour. |
| `AREA-LIBRARY` | `LIB` | Import, persistence, search, crates, backup. |
| `AREA-ANALYSIS` | `BPM` | Tempo, beatgrid, phrase, key, energy. |
| `AREA-STEMS` | `STEM` | Separation, model handling, cache, queue. |
| `AREA-MACROS` | `MACRO` | Recorder, replay, store, editing. |
| `AREA-LYRICS` | `LYR` | Sources, lookup, alignment, display. |
| `AREA-MIDI` | `MIDI` | MIDI, keyboard map, gestures. |
| `AREA-UI` | `UI` | Shell, modes, accessibility, surfaces. |
| `AREA-PLUGINS` | `PLUG` | CLAP host, scripts, watchdog, failure isolation. |
| `AREA-MCP` | `PLUG` (`PLUG-007`, `PLUG-008`), `SEC-005` | The agent bridge is part of the plugin crate. |
| `AREA-PLATFORM` | `PLATFORM`, `CORE` | Packaging, platform integration, project principles. |
| `AREA-PROJECT` | `CORE`, `PERF`, `QA`, `SEC`, `DOC` | Cross-cutting budgets, gates, privacy, documentation. |

Downstream traceability rules:

1. Every requirement identifier appears exactly once in `docs/acceptance/REQUIREMENT-COVERAGE.md`.
2. Architecture decisions and roadmap items reference requirement identifiers, never requirement prose.
3. An acceptance record cites the identifiers it proves and links to the coverage table.
4. Requirement identifiers are stable for the lifetime of the repository.

---

# 1. Product principles and scope

### CORE-001 — Free and open source under AGPL-3.0-or-later
- **Statement.** PhairDJ shall be distributed under the GNU Affero General Public License v3.0-or-later, and every crate in the workspace, the bundled C++ audio engine sources and the bundled plugin sources shall be covered by that licence or by a licence explicitly compatible with it.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Every `Cargo.toml` in the workspace declares `license = "AGPL-3.0-or-later"` (or an explicitly compatible licence for a vendored third-party component, listed with its licence text).
  2. The repository root contains a licence file whose text is the AGPL-3.0 text; the licence check in CI reports zero incompatible components.
  3. The dependency licence scan (SBOM) lists no dependency whose licence is incompatible with AGPL-3.0-or-later.
  4. The installed application binary reports the licence identifier `AGPL-3.0-or-later` in its version/about output.
- **Verification.** Integrationstest (CI licence gate) plus manuelle Abnahme (licence text and about dialog).
- **Depends on.** —

### CORE-002 — Local-first and offline by default
- **Statement.** Every core workflow (import, playback, mixing, analysis, stem separation, macro replay, library search, lyrics from local sources) shall complete without network access and without any user account.
- **Priority.** Preset
- **Acceptance criteria.**
  1. With the network interface removed or disabled at the operating-system level, a track can be imported, analysed, played, mixed, and a macro recorded and replayed without an error raised by any component.
  2. On start-up, the application opens zero outbound connections; the connection counter of the test harness stays at 0 for a 10-minute session containing all core workflows.
  3. No screen in the application asks for an account, a sign-in, or a subscription.
  4. The lyrics network lookup, when enabled, is the only outbound path in the baseline and is disabled by default (`SEC-002`).
- **Verification.** Integrationstest (offline harness) plus manuelle Abnahme.
- **Depends on.** SEC-002.

### CORE-003 — No lock-in
- **Statement.** PhairDJ shall not require a proprietary library format, a proprietary import store, or a proprietary account for any file the user owns; audio files shall remain in their original location and format.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Importing a track never copies, moves, renames or rewrites the user's audio file; the file's path and modification time are unchanged after import.
  2. The library database stores the path to the original file; deleting the database leaves the audio files intact.
  3. Every artefact PhairDJ writes (database, stems, lyrics cache, macros, settings) is stored in a documented application-support directory, listed in the user documentation.
  4. Macros are stored as plain JSON documents that can be read and edited outside the application (`MACRO-008`).
- **Verification.** Integrationstest (file-integrity test on import) plus manuelle Abnahme.
- **Depends on.** LIB-002, MACRO-008.

### CORE-004 — Non-goals are enforced in code, not only in documentation
- **Statement.** The baseline shall contain no implementation, stub, placeholder, feature flag, empty module or configuration option for video mixing, streaming-service integration, cloud synchronisation, telemetry or analytics, subscriptions, social features or DRM.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A repository-wide search for the identifiers of the non-goal domains (video decode, VJ, Spotify, TIDAL, Beatport, SoundCloud, cloud sync, telemetry, analytics, crash-report upload, subscription, paywall, DRM) returns no implementation site; only the documentation in §3.2 and the packaging metadata may match.
  2. The application exposes no setting, toggle or menu entry that enables a non-goal.
  3. The workspace contains no stub crate, `todo!`/`unimplemented!()` placeholder or empty trait whose sole purpose is a non-goal.
  4. The non-goal list is re-checked by the same automated check in CI and the check fails the build when a match is found.
- **Verification.** Integrationstest (repository policy check) plus manuelle Abnahme.
- **Depends on.** —

### CORE-005 — Layered architecture with one-way dependencies
- **Statement.** The workspace shall consist of the layers `core/`, `engines/`, `formats/`, `platform/` and `apps/`, and a crate shall never depend on a crate from a layer below its own; dependency direction shall be strictly downward (`core` → none, `engines` → `core`, `formats` → `core`, `platform` → `core`, `engines`, `formats`, `apps` → all).
- **Priority.** Preset
- **Acceptance criteria.**
  1. A build-contract check enumerates the dependency graph of every workspace member and reports zero edges that violate the allowed direction.
  2. The crates `core/phairdj-core`, `core/phairdj-library`, `core/phairdj-macros`, `engines/phairdj-audio`, `engines/phairdj-midi`, `engines/phairdj-stems`, `formats/phairdj-lyrics`, `platform/phairdj-plugins` and `apps/desktop` exist at those paths and are members of the workspace.
  3. No crate in `core/` depends on `engines/`, `formats/`, `platform/` or `apps/`.
  4. The build-contract check runs in CI and fails the build on a violation.
- **Verification.** Integrationstest (build-contract check in CI).
- **Depends on.** —

### CORE-006 — Externalised configuration without magic numbers
- **Statement.** Every tunable value (buffer sizes, thresholds, budgets, timeouts, default paths, model locations) shall live in a versioned configuration file loaded through the core configuration loader, and no such value shall be hard-coded in implementation code.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The shipped configuration file `config/defaults.toml` contains a schema version field and a value for every tunable referenced by the runtime; the loader reports missing keys as a named error.
  2. A user override file in the application-support directory replaces shipped values without editing the shipped file; the effective value is shown in the settings view.
  3. The settings view writes overrides through the core configuration loader using an atomic rename; no partial configuration file is observable after an interrupted write.
  4. A configuration-schema check validates the shipped file against the schema and fails CI when a key is unknown or missing.
- **Verification.** Unit-Test (loader) plus Integrationstest (schema check).
- **Depends on.** UI-008.

### CORE-007 — Bounded files and documented public surfaces
- **Statement.** No source file shall exceed 600 logical lines, and every public item of every crate shall carry a rustdoc comment stating its contract, its error behaviour and its thread-safety expectation.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A file-length check over the workspace reports zero files above 600 logical lines; the target of 400 lines is the guideline.
  2. `cargo doc` builds without warnings for every workspace member, and no public item lacks a doc comment (enforced by the documentation lint).
  3. Each public item's documentation states whether it may be called from the realtime path and whether it allocates.
  4. The file-length check and the documentation lint run in CI and fail the build on violation.
- **Verification.** Integrationstest (CI lint gates).
- **Depends on.** —

### CORE-008 — English documentation and commit messages
- **Statement.** All repository documentation, code comments, user-facing strings shipped with the baseline and commit messages shall be written in English.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Every Markdown file under the repository root, `docs/`, `core/`, `engines/`, `formats/`, `platform/` and `apps/` contains no non-English prose; the check is automated and reports zero findings.
  2. All commit messages on the `main` branch since the baseline start use English subject lines; the check inspects the message body as well.
  3. Every user-facing string in the desktop application is an English resource string; no hard-coded user-visible text exists in implementation code.
  4. The `docs/legacy/` tree is explicitly excluded from the check because it is a historical import.
- **Verification.** Integrationstest (language check in CI) plus manuelle Abnahme.
- **Depends on.** —

---

# 2. Platform and packaging

### PLATFORM-001 — Platform track order is binding
- **Statement.** The supported platform order shall be macOS first, Linux second, Windows later; a platform track shall not begin development before the previous track has a green release candidate.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The baseline documentation states the order macOS → Linux → Windows in exactly one place (this requirement) and no document claims Windows support for this baseline.
  2. The macOS and Linux release artefacts are produced by the release job for this baseline; no Windows artefact is produced.
  3. The project plan lists the Windows track with an explicit entry condition naming the green release candidate of the Linux track.
- **Verification.** manuelle Abnahme (release artefacts and project plan).
- **Depends on.** —

### PLATFORM-002 — macOS is the primary platform
- **Statement.** The baseline shall run on macOS 13 and later on Apple Silicon as the primary, fully supported platform, including the audio output backend, the stem inference backend and the desktop shell.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The desktop application starts, shows its window and plays audio on a macOS 13 Apple Silicon host.
  2. The audio backend used on macOS is the native system backend (CoreAudio) and not a generic fallback; the selected backend is reported in the diagnostic view.
  3. Stem inference runs on the accelerated backend on Apple Silicon and reports its backend in the diagnostic view.
  4. A release artefact for macOS on Apple Silicon is produced and starts on a clean machine without a development toolchain installed.
- **Verification.** Gerätetest (Apple Silicon host) plus manuelle Abnahme.
- **Depends on.** PERF-004, STEM-003.

### PLATFORM-003 — Linux is the second supported platform
- **Statement.** The baseline shall run on mainstream 64-bit Linux distributions (Debian 12 and Ubuntu 22.04 or later) with the same feature set as the macOS build, using a portable audio backend.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The desktop application starts, shows its window and plays audio on Debian 12 and on Ubuntu 22.04.
  2. The audio backend used on Linux is the portable backend and not the macOS backend; the selected backend is reported in the diagnostic view.
  3. The feature-parity checklist for the baseline (two decks, analysis, stems, macros, lyrics, MIDI, plugin host, library) is verified on Linux with no item marked as unavailable.
  4. A Linux release artefact is produced and starts on a clean machine without a development toolchain installed.
- **Verification.** Gerätetest (Linux hosts) plus manuelle Abnahme.
- **Depends on.** PLATFORM-001.

### PLATFORM-004 — Platform abstraction instead of platform branches
- **Statement.** Platform-specific differences shall be expressed by implementing core traits (audio backend, file access, settings location, settings-file watcher, application lifecycle), and shared core code shall contain no target-conditional branches.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Each platform trait is declared in `core/phairdj-core` and implemented at least once per supported platform.
  2. A source scan of the shared core reports zero occurrences of platform-conditional compilation or platform path literals outside the dedicated platform modules.
  3. The same core crate compiles and its test suite passes on macOS and on Linux without source modification.
  4. The exported FFI surface contains no platform-specific function; the exported function set is identical on both platforms.
- **Verification.** Unit-Test (trait contract tests per platform) plus Integrationstest (FFI surface comparison).
- **Depends on.** CORE-005.

### PLATFORM-005 — No placeholder engine in a release build
- **Statement.** Every release build shall link a real, complete native audio engine build of the declared engine version; a stub, silent or placeholder engine shall never be linked into a shipped artefact.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The dependency list of the shipped binary shows the native engine library with the expected version string; the version is the one declared in the build contract.
  2. A release build with the native engine disabled fails the build instead of producing an artefact.
  3. The automated release smoke test produces audible output from the shipped artefact on the target platform (verified by a capture loopback measurement above the noise floor).
  4. The engine version is reported in the diagnostic view and matches the version in the repository.
- **Verification.** Gerätetest (release artefact on target platform) plus Integrationstest (release smoke test).
- **Depends on.** AUDIO-003, PERF-004.

### PLATFORM-006 — Build without network access
- **Statement.** The workspace shall build, test and package from a populated, version-pinned dependency cache without contacting the network, so that a build is reproducible and auditable.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A build in a network-isolated environment completes with exit code 0 for the commands `cargo build --workspace --offline`, `cargo test --workspace --offline` and the release packaging command.
  2. The dependency versions are pinned in a committed lockfile; a build with the lockfile removed and no network fails rather than silently selecting different versions.
  3. The release job records the toolchain versions, the native toolchain versions and the lockfile hash alongside the artefact.
- **Verification.** Integrationstest (isolated build job).
- **Depends on.** CORE-005.

### PLATFORM-007 — Platform-neutral configuration and data locations
- **Statement.** Configuration, settings, library database, caches, macros and logs shall be located in the platform's conventional user data location, resolved through a single location provider, and shall not be written into the installation directory.
- **Priority.** Preset
- **Acceptance criteria.**
  1. On macOS the application data lives under the platform application-support directory, on Linux under the XDG data home; the resolved paths are shown in the diagnostic view.
  2. The installation directory stays read-only during normal operation; no write to the installation path is attempted or observed in a system-call trace of a 10-minute session.
  3. A user-specified override of the data location is honoured for all artefact classes (database, stems, lyrics cache, macros, settings, logs) without exception.
  4. The diagnostic dump contains the resolved paths and contains no absolute track path outside the user content.
- **Verification.** Integrationstest (location provider tests) plus manuelle Abnahme.
- **Depends on.** CORE-006, LIB-001.

### PLATFORM-008 — Windows platform track (deferred)
- **Statement.** A Windows platform track may be started only after the macOS and the Linux track have a green release candidate; until then the baseline shall contain no Windows-specific code path, no Windows build job and no Windows artefact.
- **Priority.** Later
- **Acceptance criteria.**
  1. The project plan names the entry condition for the Windows track as a green release candidate of the Linux track.
  2. The continuous integration matrix of the baseline contains no Windows job and the release job produces no Windows artefact.
  3. The shared core contains no Windows-conditional compilation or Windows path literal.
  4. The requirement is listed with the status "later" in the coverage table until the entry condition is met.
- **Verification.** manuelle Abnahme (plan, CI matrix and artefact review).
- **Depends on.** PLATFORM-001, PLATFORM-003.

---

# 3. Audio engine and output

### AUDIO-001 — Two independent decks
- **Statement.** The engine shall provide exactly two deck slots, each able to load, play, pause, seek and mix its own track simultaneously and independently of the other deck.
- **Priority.** Preset
- **Acceptance criteria.**
  1. With one track loaded per deck, both decks play simultaneously; the master output contains the sum of both deck signals and neither deck stops when the other is paused.
  2. Transport commands (play, pause, seek, cue) applied to deck A leave deck B's transport state unchanged, and vice versa; this is asserted by an automated test on the engine interface.
  3. A third load request is rejected with a named error and does not disturb the two loaded decks.
  4. With eight parallel streams (two decks, four stems each), the engine reports no underrun and no dropout over a 10-minute automated run.
- **Verification.** Integrationstest (engine behaviour test) plus Benchmark (parallel-stream run).
- **Depends on.** AUDIO-005, DECK-001.

### AUDIO-002 — Sample-accurate transport
- **Statement.** Transport operations shall be executed on sample boundaries of the engine clock: play, pause, seek and cue shall not produce a click, a discontinuity or a position error exceeding one sample period.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A seek command issued while playing results in the first rendered sample after the seek belonging to the requested frame; the deviation is 0 frames in the engine unit test.
  2. A pause and a subsequent play do not produce a discontinuity larger than one sample period in the rendered output; the measured discontinuity is 0 samples in the engine unit test.
  3. A cue jump during playback returns the position to the cue frame within one sample period.
  4. The transport state after a command is observable within one audio buffer (128 frames at the default configuration) of the command.
- **Verification.** Unit-Test (engine clock test with offline rendering).
- **Depends on.** AUDIO-005.

### AUDIO-003 — Audio round-trip latency budget
- **Statement.** The round-trip latency from an input event reaching the engine to the corresponding audio leaving the output device shall stay at or below 10 ms in the default configuration (44 100 Hz, 128 frames).
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured round-trip latency on the reference host with the default configuration is ≤ 10 ms, reported by the latency benchmark with the buffer size and sample rate in the output.
  2. The same measurement with the "safe" buffer preset is ≤ 20 ms.
  3. The measurement is reproducible across 10 consecutive runs with a spread (max − min) ≤ 1 ms.
  4. The latency value is reported in the diagnostic view so a user can verify it on their own hardware.
- **Verification.** Benchmark (latency benchmark on the reference host).
- **Depends on.** PERF-001, AUDIO-004.

### AUDIO-004 — Configurable buffer size and sample rate
- **Statement.** The audio buffer size and sample rate shall be user-configurable through the settings, with the presets "low", "balanced" and "safe" mapped onto concrete buffer sizes, and the effective configuration shall be applied without restarting the application.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Three named presets exist; each maps to a defined buffer size and sample rate in the shipped configuration, and the mapping is documented in the user documentation.
  2. Changing the buffer size or sample rate takes effect within 2 s without restarting the application and without interrupting playback for more than 200 ms.
  3. The effective sample rate and buffer size are displayed in the diagnostic view and match the audio actually produced by the backend.
  4. The default preset is "balanced" on a fresh installation.
- **Verification.** Integrationstest (reconfiguration test) plus manuelle Abnahme.
- **Depends on.** CORE-006, AUDIO-009.

### AUDIO-005 — Realtime safety of the audio callback
- **Statement.** The code executed inside the audio callback shall perform no heap allocation, take no lock, issue no blocking system call, and shall use only bounded loops whose trip count is derived from the buffer size.
- **Priority.** Preset
- **Acceptance criteria.**
  1. An automated no-allocation test that traps the allocator during a one-second mix run reports zero allocation events.
  2. The same test reports zero mutex acquisitions, zero condition-variable waits and zero file or socket operations inside the callback.
  3. A static check over the realtime path finds no unbounded loop whose bound is not derived from the buffer size or a compile-time constant.
  4. Floating-point inputs are guarded against NaN and infinity propagation; a test feeding NaN into every processor yields a finite output sample set.
- **Verification.** Unit-Test (allocation trap) plus Integrationstest (static realtime-path check).
- **Depends on.** QA-002.

### AUDIO-006 — Audio format support
- **Statement.** The engine shall decode at least WAV, AIFF and FLAC as first-class lossless formats, and MP3, AAC/M4A, Ogg Vorbis and Opus as lossy formats, without copying or rewriting the source file.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A reference fixture exists for each of the seven listed formats; the engine decodes each fixture and the decoded duration matches the fixture's declared duration within 1 ms.
  2. The decoded sample rate and channel count of each fixture match its header; a stereo fixture yields two independent channels.
  3. The source file's size and modification time are unchanged after a decode-and-play cycle.
  4. A file with an unsupported or damaged header is rejected with a named error and the application continues to run.
- **Verification.** Unit-Test (decoder test per format) plus Integrationstest (fixture playback test).
- **Depends on.** AUDIO-001.

### AUDIO-007 — Output device change and recovery
- **Statement.** The engine shall survive an output device change or an unplugged device: it shall reconfigure to the new or default device, mute before reconfiguration, and restore output, without crashing and without a silence longer than 500 ms.
- **Priority.** Preset
- **Acceptance criteria.**
  1. An automated test that simulates a device removal during playback produces no process crash and no audio underrun after recovery.
  2. The master output is muted before reconfiguration and unmuted afterwards; the mute state transition is observable in the engine status.
  3. After recovery, the master output carries signal again within 500 ms of the device event.
  4. The user receives a visible notice naming the new output device; the notice is dismissible and does not block playback.
- **Verification.** Gerätetest (device unplug on real hardware) plus Integrationstest (simulated device change).
- **Depends on.** AUDIO-008.

### AUDIO-008 — Master output chain
- **Statement.** The master chain shall consist of deck mix → crossfader → master gain → limiter → output device, with the limiter configured as a true-peak limiter at a default ceiling of −0.3 dBFS.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The rendered master output of an offline mix of two decks at full gain does not exceed the configured ceiling by more than 0.1 dB true peak.
  2. The chain order is verifiable in the engine source and in the unit test that processes a signal through each stage in sequence.
  3. The ceiling is a configuration value and changing it changes the measured ceiling accordingly.
  4. With the limiter disabled for diagnosis, the unprocessed sum exceeds the ceiling, proving that the limiter is actually engaged in the default configuration.
- **Verification.** Unit-Test (offline render measurement).
- **Depends on.** MIXER-005, CORE-006.

### AUDIO-009 — Cue and headphone output
- **Statement.** The engine shall support a separate cue output routed to a second device or to a split-stereo pair on the same device, with a selectable cue source per deck.
- **Priority.** Optional
- **Acceptance criteria.**
  1. The cue output carries the audio of the deck whose cue source is selected; the selection per deck is persisted across restarts.
  2. A device without a multi-output capability is supported in split-stereo mode; the routing mode in use is displayed.
  3. Enabling the cue output does not change the measured master round-trip latency by more than 1 ms.
  4. The cue output can be muted and unmuted from the interface and by keyboard shortcut.
- **Verification.** Gerätetest (headphone output on real hardware) plus manuelle Abnahme.
- **Depends on.** AUDIO-007.

### AUDIO-010 — Deterministic rendering
- **Statement.** Given identical input files, identical configuration and identical command sequences, the engine shall produce bit-identical rendered output across runs on the same host and version.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Two offline renders of the same reference session produce identical byte streams; the compared output differs in 0 bytes.
  2. The test is repeated after a restart of the process and after a change of the thread count; the result remains identical.
  3. Any documented floating-point tolerance is limited to the comparison of cross-architecture results; the same-host comparison requires exact equality.
  4. The determinism test runs in CI on every platform of the matrix.
- **Verification.** Unit-Test (golden render comparison).
- **Depends on.** QA-003.

# 4. Decks and transport

### DECK-001 — Deck loading
- **Statement.** Each deck shall load a track from the library or from a file path, replace the currently loaded track, and expose the loaded track's identity, duration and analysis state.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A load command with a valid track starts playback within 200 ms of the command, measured from the command timestamp to the first non-silent rendered frame.
  2. A load command with a missing or unreadable file is rejected with a named error; the previously loaded track keeps playing.
  3. Loading a second track on a deck replaces the first; the engine reports no residual audio from the replaced track.
  4. The deck shows the title, artist, key, BPM, duration and analysis state of the loaded track, and the shown values match the library database row.
- **Verification.** Integrationstest (deck load test) plus Benchmark (time-to-first-sound).
- **Depends on.** AUDIO-001, PERF-005.

### DECK-002 — Transport controls per deck
- **Statement.** Each deck shall provide play, pause, stop, cue (preview and return), restart, and beat-jump controls, each addressable independently per deck from the interface, the keyboard and MIDI.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Each control changes the deck's transport state exactly as specified by the engine state machine; a test asserts the full state transition table for both decks.
  2. The cue control distinguishes press (preview from the cue point) and release (return or stop according to the configured cue mode).
  3. A beat jump moves the play position by exactly one beat of the active beatgrid; the resulting frame error is 0 frames.
  4. The same control can be triggered from the interface, from the keyboard and from a MIDI binding with identical effect.
- **Verification.** Unit-Test (state machine) plus Integrationstest (control path equivalence).
- **Depends on.** AUDIO-002, MIDI-002.

### DECK-003 — Cue points
- **Statement.** Each deck shall support eight cue points per track, each with a position, an optional label and an optional colour, persisted in the library and restored when the track is reloaded.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Eight cue slots exist per track; setting, recalling and clearing a cue works in every slot.
  2. A recalled cue jumps to the stored position within one sample period of the stored frame.
  3. Cue points survive an application restart; the restored values equal the stored values for all eight slots.
  4. Cue positions are marked on the deck waveform.
- **Verification.** Unit-Test (cue store test) plus Integrationstest (persistence round-trip).
- **Depends on.** LIB-009, DECK-007.

### DECK-004 — Loops
- **Statement.** Each deck shall support a loop with an in-point and an out-point, adjustable in beat units, with halving and doubling, and shall return to the in-point at the end of the loop.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Setting a loop in and out and enabling it confines playback to the loop region; the rendered output contains no audio beyond the out-point.
  2. Halving and doubling the loop length are quantised to whole beats; the resulting length is an exact multiple of the beat duration.
  3. The loop survives a track reload and a restart of the application.
  4. A loop length of zero or a negative length is refused with a named error.
- **Verification.** Unit-Test (loop quantisation) plus Integrationstest (loop playback region).
- **Depends on.** BPM-002, DECK-003.

### DECK-005 — Synchronisation between decks
- **Statement.** The engine shall synchronise a deck to the master deck by matching tempo and phase on the beatgrid, shall offer a half-beat and a bar offset, and shall keep both decks phase-aligned over a continuous run.
- **Priority.** Preset
- **Acceptance criteria.**
  1. After enabling sync on a deck whose beatgrid differs from the master deck's, the measured phase difference of the two beatgrids is ≤ 1 ms within 5 s of enabling sync.
  2. The tempo difference between the synchronised deck and the master deck is ≤ 0.1 BPM in steady state.
  3. Over a 5-minute continuous run with sync enabled, the accumulated phase drift is ≤ 10 ms.
  4. Disabling sync restores the deck's independent tempo control without a discontinuity in the audio.
- **Verification.** Benchmark (long-run sync drift) plus Integrationstest (phase alignment).
- **Depends on.** BPM-007, AUDIO-002.

### DECK-006 — Pitch control and key lock
- **Statement.** Each deck shall provide a pitch control with selectable ranges (±8 %, ±16 %, ±100 %) and a key-lock mode that changes tempo while preserving the musical key as far as the algorithm permits.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The three pitch ranges are selectable and the effective range is displayed; the applied playback rate matches the selected value within 0.1 % at range ends.
  2. With key lock enabled, a pitch change of +8 % alters the track's perceived key by at most one semitone, measured by the key estimator on the rendered output.
  3. With key lock disabled, a pitch change of +8 % alters the perceived key by 1 to 2 semitons.
  4. Pitch changes are applied without an audible click: the measured discontinuity is ≤ 1 sample period.
- **Verification.** Unit-Test (rate/key analysis on rendered output) plus manuelle Abnahme.
- **Depends on.** MIXER-006, BPM-005.

### DECK-007 — Waveform display
- **Statement.** Each deck shall display an overview waveform of the whole track and a zoomed waveform of the current region, with beat markers, cue markers and the play position.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The overview waveform covers the complete track with a resolution of at most 1 000 peak samples; the zoomed view shows a window of 4 s ± 1 s with beat lines.
  2. The play position marker is updated at least once per frame and its position corresponds to the engine's reported position within 20 ms.
  3. Waveform computation runs on a worker thread; no waveform computation occurs on the audio thread.
  4. The waveform renders without blocking the interface: the input-to-paint latency for a control change is ≤ 16 ms.
- **Verification.** Integrationstest (waveform pipeline) plus Benchmark (render latency).
- **Depends on.** UI-003, PERF-003.

### DECK-008 — Track information display
- **Statement.** The deck shall display the loaded track's title, artist, album, key, BPM, duration, analysis state and stem state, and shall indicate when information is missing or estimated rather than measured.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Each field shown is either taken from the library database or marked as unavailable; the interface never displays a placeholder value that looks measured.
  2. The BPM shown equals the beatgrid BPM of the active beatgrid, including a manually adjusted value.
  3. The stem state indicator reflects the current state of the stem job for the loaded track (pending, running with progress, ready, failed).
  4. Fields are readable without colour only: every state has a text label in addition to its colour.
- **Verification.** Integrationstest (display/data consistency) plus manuelle Abnahme.
- **Depends on.** LIB-009, UI-005.

---

# 5. Library and persistence

### LIB-001 — Local SQLite database
- **Statement.** The library shall persist its state in a single SQLite database in the application-support directory, opened with write-ahead logging, foreign keys enabled and a busy timeout of 5 s; no part of the library shall be stored in a proprietary or server-side store.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The database file exists at the resolved location after the first import and the pragma state is verified by an automated test (`journal_mode=wal`, `foreign_keys=on`).
  2. The database is a single file that can be copied while the application is running and opened by an external SQLite tool without a schema error.
  3. No network connection is required to open, read or write the database.
  4. A second application instance opening the same database waits for the lock and then proceeds, without a database corruption error.
- **Verification.** Integrationstest (database behaviour test) plus manuelle Abnahme.
- **Depends on.** PLATFORM-007, CORE-003.

### LIB-002 — Files stay in place
- **Statement.** Importing a track shall not copy, move, rename, transcode or rewrite the user's audio file; the database shall store the absolute path and, where the file lies under a configured music root, a path relative to that root.
- **Priority.** Preset
- **Acceptance criteria.**
  1. After import, the audio file's path, size and modification time are unchanged, verified by an automated test.
  2. When the music root is configured, the relative path is stored and resolves back to the same file.
  3. Moving the music root directory and updating the configuration makes all tracks resolvable again without re-importing.
  4. No audio data is copied into the application-support directory during import.
- **Verification.** Integrationstest (file-integrity test) plus manuelle Abnahme.
- **Depends on.** LIB-001, CORE-003.

### LIB-003 — Import and scanning
- **Statement.** The library shall support importing tracks by drag and drop, by manual selection of a file or folder, and by a recursive folder scan; an optional folder watcher shall detect new files in user-selected directories.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A recursive scan of a directory containing 1 000 files reports exactly the number of supported audio files found and inserts exactly that many rows.
  2. Importing the same file twice does not create a second row; the duplicate is detected by canonical path.
  3. A moved file that was imported before is re-associated with the existing row by content signature rather than duplicated.
  4. The folder watcher is off by default; when enabled, a file added to the watched directory appears in the library within 5 s.
  5. Unsupported file types are skipped with a counted report, not silently ignored and not imported.
- **Verification.** Integrationstest (import and scan test) plus manuelle Abnahme.
- **Depends on.** LIB-001, AUDIO-006.

### LIB-004 — Schema versioning and migrations
- **Statement.** The library schema shall be versioned, migrations shall be applied automatically and atomically at start-up, and the application shall refuse to open a database whose schema version is newer than the binary supports.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The database stores its schema version; opening a database with a higher version fails with a named error and a message naming both versions.
  2. Applying the migration chain to a database of version n−1 results in a database of version n whose content is preserved; a row count comparison before and after shows 0 lost rows.
  3. A migration interrupted by a forced process kill leaves the database readable after the next start-up (rollback or forward recovery, not a half-migrated state).
  4. Every migration file is numbered and applied in ascending order; the applied set is reproducible from the file list.
- **Verification.** Integrationstest (migration chain test with interruption).
- **Depends on.** LIB-001.

### LIB-005 — Search and filtering
- **Statement.** The library shall provide full-text search over title, artist and album, range filters over BPM, duration and energy, and equality filters over key, all evaluated in the database.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A text query returns only tracks matching the query in one of the three searched fields; a non-matching term yields 0 rows.
  2. A BPM range filter returns only tracks whose BPM lies within the bounds, including the bounds.
  3. A key filter returns only tracks with the selected key; the Camelot mapping is applied so that a relative key filter returns the harmonically compatible set defined by the wheel.
  4. The measured query time at the reference dataset size of 10 000 tracks is ≤ 50 ms at the 99th percentile.
  5. Combined filters (text plus range plus equality) intersect correctly; the result set is a subset of each individual filter's result.
- **Verification.** Benchmark (search benchmark) plus Integrationstest (filter correctness).
- **Depends on.** LIB-001, BPM-005, PERF-006.

### LIB-006 — Crates and smart crates
- **Statement.** The library shall support manual crates (a named, ordered collection of tracks the user fills by hand) and smart crates (a saved query that is evaluated when the library is opened or refreshed).
- **Priority.** Optional
- **Acceptance criteria.**
  1. A track can be added to and removed from a manual crate; the membership is persisted, restored and keeps the order the user gave it.
  2. A smart crate stores its filter definition and evaluates it to a member list at open time and after an import.
  3. A smart crate's stored query, parsed and serialised again, yields an equivalent query (round-trip test).
  4. Deleting a track removes it from all crates without leaving dangling references.
- **Verification.** Unit-Test (query round-trip) plus Integrationstest (crate membership).
- **Depends on.** LIB-001, LIB-005.

### LIB-010 — Preview and drag-to-crate in the library
- **Statement.** The library panel shall let the DJ audition a track of the library on the cue bus of the engine and shall let the DJ drag a track of the library into a manual crate.
- **Priority.** Optional
- **Acceptance criteria.**
  1. The row of a track carries a button that previews the track on the cue bus; the preview never reaches the house output.
  2. The button of the track that is previewed stops the preview; the second click on the same button ends it.
  3. A preview stops when a track is loaded onto a deck and when the window leaves the panel of the library.
  4. A preview that ends by itself clears the state of the interface: the button of the track wears no accent any more.
  5. A track can be taken in the hand with the grip of its row and dropped onto a manual crate; the crate holds the track afterwards.
  6. A drag that is released anywhere else writes nothing: the library stays as it was.
- **Verification.** Integrationstest (preview on the cue bus against the real engine) plus Unit-Test (drag state and crate membership).
- **Depends on.** LIB-001, LIB-006.

### LIB-007 — Backup and integrity
- **Statement.** The library shall provide a scheduled snapshot backup with a rolling retention of seven copies, and an integrity check that verifies the database and the existence of every referenced file, flagging missing files without deleting their rows.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A backup snapshot is created on the configured schedule and seven snapshots are retained; the eighth oldest is removed.
  2. The integrity check reports the number of rows whose file no longer exists; the reported number equals the number of files deleted in a controlled test, and no row is deleted by the check.
  3. After a deliberate corruption of the database, the next start-up detects the failure and offers restoration from the most recent snapshot.
  4. A restored snapshot contains the same track rows as the backup taken before the corruption.
- **Verification.** Integrationstest (backup and integrity test).
- **Depends on.** LIB-001, LIB-004.

### LIB-008 — Scale
- **Statement.** The library shall remain usable at the reference scale of 100 000 tracks without degradation of the search and browse experience.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A synthetic library of 100 000 tracks is created and the application opens it without error.
  2. The measured search latency at 100 000 tracks is ≤ 200 ms at the 99th percentile.
  3. Scrolling the library list of 100 000 entries stays above 30 frames per second, measured over a 5-second scroll.
  4. The database file size at 100 000 tracks remains below 200 MB.
- **Verification.** Benchmark (large-library benchmark).
- **Depends on.** LIB-005, PERF-006.

### LIB-009 — Analysis state persistence
- **Statement.** The library shall persist the analysis state of each track (raw, beatgrid present, fully analysed, failed), the stem state, the lyrics state, the cue points and the manual metadata edits, and shall restore them on the next start-up.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Each state value is stored as an explicit enumerated column; no state is encoded in a free-text field.
  2. A track's states, cue points and edits are equal before and after a restart of the application.
  3. A failed analysis is stored with a reason string and is retried only when the user requests it or when the retry policy allows.
  4. A manual BPM or beatgrid edit survives a restart and takes precedence over the detected value.
- **Verification.** Integrationstest (state persistence round-trip).
- **Depends on.** LIB-001, BPM-003, STEM-006.

---

# 6. Tempo, beatgrid and analysis

### BPM-001 — Tempo detection
- **Statement.** The application shall estimate the tempo of every imported track locally, without network access, and shall store the result with the track.
- **Priority.** Preset
- **Acceptance criteria.**
  1. For the reference track set with known constant tempi, the median relative error of the detected BPM is ≤ 1 %; no reference track deviates by more than 5 %.
  2. Detection runs on the local machine; no network request is issued during analysis (verified by the connection counter).
  3. The estimated BPM is stored with the analysis state and is displayed on the deck.
  4. A track that cannot be analysed ends in the failed state with a reason, and the application remains usable.
- **Verification.** Integrationstest (tempo accuracy test) plus Benchmark (analysis throughput).
- **Depends on.** LIB-009, STEM-003.

### BPM-002 — Beatgrid
- **Statement.** The application shall store a beatgrid per track consisting of a first-beat position and a tempo, and shall support beat-aligned navigation on that grid.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The stored beatgrid contains a first-beat frame and a BPM value; both are read back unchanged after a restart.
  2. A beat-jump command lands on a grid position with an error of ≤ 1 sample period.
  3. The grid can be exported as a standard beatgrid annotation file that another tool can read.
  4. For a track with a tempo change, the grid shall be representable as the base grid plus explicit region overrides; the region model is exercised by a test fixture.
- **Verification.** Unit-Test (grid model) plus Integrationstest (persistence and export).
- **Depends on.** BPM-001, DECK-002.

### BPM-003 — Manual beatgrid override
- **Statement.** The user shall be able to correct the detected beatgrid manually by nudging the first beat, adjusting the tempo and dragging the grid in the interface, and the manual value shall override the detected one.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A manual adjustment of the first beat by one beat shifts the grid by exactly one beat duration, measured against the rendered output.
  2. A manual tempo adjustment changes the effective playback rate by the stated percentage within 0.1 %.
  3. The manual value is stored separately from the detected value and survives a restart; the deck shows the manual value.
  4. The user can revert to the detected grid in one action.
- **Verification.** Integrationstest (override behaviour) plus manuelle Abnahme.
- **Depends on.** BPM-002, LIB-009.

### BPM-004 — Phrase and section markers
- **Statement.** The application shall detect musical sections (intro, verse, chorus, drop, break, outro) locally on import and shall mark them on the deck waveform with their confidence.
- **Priority.** Preset
- **Acceptance criteria.**
  1. For the reference track set with annotated sections, the detected section boundaries are within 2 s of the reference for at least 80 % of the annotated sections.
  2. Every detected section is stored with a start time, an end time, a kind and a confidence value in the database.
  3. The markers are visible on the deck waveform and are selectable for macro anchoring.
  4. Detection runs on the local machine; no audio or metadata leaves the device.
- **Verification.** Integrationstest (phrase detection accuracy) plus manuelle Abnahme.
- **Depends on.** BPM-001, DECK-007.

### BPM-005 — Key detection
- **Statement.** The application shall estimate the musical key of every imported track locally and shall present it in both note and Camelot notation, with the confidence of the estimate.
- **Priority.** Optional
- **Acceptance criteria.**
  1. For the reference track set with known keys, the estimated key matches the reference in at least 70 % of the cases.
  2. The key is stored with the track and shown on the deck in both notations; the Camelot value is derived from the note value by the documented mapping.
  3. The estimate carries a confidence value; estimates below the configured threshold are displayed as uncertain.
  4. Detection runs locally without network access.
- **Verification.** Integrationstest (key accuracy test).
- **Depends on.** BPM-001, LIB-009.

### BPM-006 — Energy estimate
- **Statement.** The application shall compute an energy value in the range 0..1 per track, usable as a filter and as a visual aid.
- **Priority.** Optional
- **Acceptance criteria.**
  1. Every analysed track has an energy value in the closed interval [0, 1]; the value is validated by a database constraint.
  2. The value correlates with the measured loudness of the reference tracks with a Pearson correlation coefficient ≥ 0.7.
  3. The energy value can be used as a library filter and returns only tracks within the selected range.
  4. The value is stored with the track and is stable across repeated analyses of the same file.
- **Verification.** Integrationstest (energy correctness) plus Benchmark (correlation check).
- **Depends on.** BPM-001, LIB-005.

### BPM-007 — Synchronisation operates on the beatgrid
- **Statement.** All tempo- and phase-related operations (sync, beat jumps, loops, macro anchoring) shall operate on the beatgrid of the respective deck and never on raw playback time.
- **Priority.** Preset
- **Acceptance criteria.**
  1. With manually corrected beatgrids on both decks, sync aligns the corrected grids; the measured alignment error is ≤ 1 ms.
  2. A beat-jump on a deck with a manually corrected grid moves by the corrected beat duration.
  3. A macro anchored to a phrase marker resolves its bar offset against the deck's beatgrid, and the anchor lands within 10 ms of the intended beat.
  4. A test demonstrates that changing only the beatgrid (not the audio) changes the behaviour of sync and beat jumps.
- **Verification.** Integrationstest (grid-based synchronisation test).
- **Depends on.** BPM-002, BPM-003, DECK-005.

---

# 7. Stem separation

### DECK-009 — Quantize mode per deck
- **Statement.** Every deck shall offer a quantize mode that places the hot cues, the loops and the beat-rolls on the beatgrid of the deck instead of at the position of the press.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The quantize mode can be switched per deck and the state of the deck is visible in the interface.
  2. A hot cue, a loop or a beat-roll that is triggered while the quantize mode is active is placed on the next boundary of the beatgrid of the deck.
  3. With the quantize mode switched off, the action stays at the position of the press.
  4. A controller can switch the quantize mode of a deck.
- **Verification.** Unit-Test (the placement of the action) plus Integrationstest (the switch on the controller).
- **Depends on.** DECK-003, DECK-007, BPM-003.

### STEM-001 — Four-stem local separation
- **Statement.** The application shall separate an imported track into four stems — vocals, drums, bass and other — using a local model, and shall keep the stems aligned with the original track.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Separation of the reference track produces exactly four stem files, each with the same duration as the source within 50 ms.
  2. The sum of the four stems reproduces the source with an RMS error of at most −40 dB relative to the source.
  3. The vocals stem has a higher spectral centroid than the bass stem on the reference track, measured by the quality-gate test.
  4. Stem playback in the deck is sample-aligned with the original track: an impulse in the source appears in the corresponding stem within 1 sample period.
- **Verification.** Unit-Test (fidelity quality gate) plus Integrationstest (separation pipeline test).
- **Depends on.** STEM-002, STEM-003.

### STEM-002 — Audio never leaves the device
- **Statement.** Stem separation shall run entirely on the local machine; no audio, no metadata derived from audio, and no model input shall be transmitted to any remote service.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The connection counter stays at 0 for a complete separation run of the reference track.
  2. The separation path is executed by a local inference backend (accelerated backend on Apple Silicon, portable CPU backend elsewhere) with no network-capable component in its dependency closure.
  3. A network-isolated run produces the same four stems as an online run, byte-identical for the same backend and host.
  4. The model weights are read from the local installation; no download is triggered by the separation run.
- **Verification.** Integrationstest (isolated separation run).
- **Depends on.** CORE-002, STEM-003.

### STEM-003 — Model weights are shipped and verified
- **Statement.** The stem model weights shall be part of the repository or the shipped application artefact, and their integrity shall be verified against a recorded hash before use; a failed verification shall abort the job with a named error.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The weight file's SHA-256 hash equals the hash recorded in the shipped configuration; the check runs before the first inference.
  2. A modified weight file is detected before inference starts; the job ends in the failed state with a named error and no stem is written.
  3. The model version used for a produced stem is stored with the track and shown in the diagnostic view.
  4. The weight file and the licence under which it is redistributed are both present in the repository, and the licence is compatible with AGPL-3.0-or-later distribution.
- **Verification.** Unit-Test (hash verification) plus manuelle Abnahme (licence file).
- **Depends on.** CORE-001.

### STEM-004 — Separation performance budget
- **Statement.** Separating a 7-minute reference track shall complete within 20 s on the reference Apple Silicon class host and within 3 minutes on a 64-bit CPU-only host.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured wall-clock time for the reference track is ≤ 20 s on the reference Apple Silicon host and ≤ 180 s on the reference CPU-only host.
  2. The measurement includes decoding, inference, stitching and writing of the four stem files.
  3. The measured time is reported per stage so that a regression can be attributed.
  4. The benchmark runs in CI on the reference hosts and a regression beyond the budget fails the job.
- **Verification.** Benchmark (separation end-to-end benchmark).
- **Depends on.** PERF-008, STEM-001.

### STEM-005 — Stem cache and its budget
- **Statement.** Stem files shall be stored in a documented cache directory under the application-support directory, one directory per track, and the cache shall respect a configurable size budget with least-recently-used eviction.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The cache path is deterministic per track and the four stems of a track are stored in one directory named after the track identifier.
  2. The measured cache size never exceeds the configured budget (default 50 GB) after an eviction run.
  3. When an eviction removes a track's stems, the track's stem state is reset to pending and the library reflects it.
  4. The user can clear the cache explicitly; afterwards no stem file of the cleared range remains on disk.
- **Verification.** Integrationstest (cache eviction test) plus manuelle Abnahme.
- **Depends on.** STEM-001, PLATFORM-007.

### STEM-006 — Background job queue
- **Statement.** Stem separation shall run as a background job with visible progress, shall be cancellable, and shall throttle its resource use so that playback is not degraded by analysis work.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The reported progress is monotonically non-decreasing and ends at 100 % for a successful job; a cancelled job ends with a cancelled state and no partial stem set is marked as ready.
  2. The concurrency of separation jobs is limited to (physical core count − 1), with a minimum of one.
  3. While a separation job runs, the audio callback's measured CPU load stays below the budget defined in PERF-002 and no underrun occurs.
  4. Cancelling a running job stops it within 2 s and releases the resources.
- **Verification.** Integrationstest (queue behaviour) plus Benchmark (load interaction).
- **Depends on.** STEM-004, PERF-002.

### STEM-007 — Stems are optional for playback
- **Statement.** A track without separated stems shall remain fully playable, and the interface shall state that stems are not yet available instead of blocking the deck.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A track in state "raw" loads and plays on a deck within 200 ms, as measured for an analysed track.
  2. The stem mixer is disabled with a readable reason while the stems are pending, running or failed.
  3. No error dialog or modal blocks playback in any stem state.
  4. The stem state of the loaded track is shown in the deck information area.
- **Verification.** Integrationstest (unanalysed playback) plus manuelle Abnahme.
- **Depends on.** STEM-006, DECK-008.

### STEM-008 — Deterministic separation
- **Statement.** For the same model, backend and input file, separation shall produce the same stem bytes on repeated runs.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Two consecutive runs of the reference track on the same host produce identical stem files; the compared bytes differ in 0 positions.
  2. The determinism holds across a process restart.
  3. Where a backend is documented as non-deterministic across different hardware, the difference is documented and bounded by an agreed tolerance; no undocumented drift is accepted.
  4. The determinism check runs in CI on the reference hosts.
- **Verification.** Unit-Test (golden stem comparison).
- **Depends on.** STEM-001, QA-003.

# 8. Mixer and master chain

### MIXER-001 — Per-deck equaliser
- **Statement.** Each deck shall provide a three-band equaliser (low, mid, high) with independently adjustable gain per band and a kill function per band, applied to the deck's output before the crossfader.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Each of the three bands applies the configured gain to its frequency range; a test measures the band level in the rendered output within ±1 dB of the setting at the band centre frequency.
  2. The band gain range covers at least −40 dB to +10 dB and the end positions are reachable and exact.
  3. A band kill mutes the band; the measured level in the killed range is at least 30 dB below the unprocessed signal.
  4. The equaliser state per deck is persisted and restored after a restart.
- **Verification.** Unit-Test (offline render measurement) plus Integrationstest (persistence).
- **Depends on.** MIXER-006, CORE-006.

### MIXER-002 — Filter
- **Statement.** Each deck shall provide a filter with high-pass and low-pass sections, an adjustable cutoff frequency and a resonance control, usable as a transition sweep.
- **Priority.** Preset
- **Acceptance criteria.**
  1. At the default cutoff, the measured attenuation outside the pass band is at least 12 dB relative to the pass band.
  2. The cutoff frequency is adjustable over the documented range and the resulting −3 dB point matches the setting within one octave of resolution in the measurement.
  3. A cutoff sweep executed during playback produces no click; the measured discontinuity is ≤ 1 sample period.
  4. The filter can be automated by a macro and by MIDI in the same way as a fader.
- **Verification.** Unit-Test (frequency response measurement) plus Integrationstest (automation path).
- **Depends on.** MIXER-006, MACRO-004.

### MIXER-003 — Crossfader
- **Statement.** The mixer shall provide a crossfader that blends the two decks with a selectable curve, and shall expose the position of both deck faders relative to the crossfader in the interface.
- **Priority.** Preset
- **Acceptance criteria.**
  1. At the centre position, both decks are audible at their nominal relative level; a test measures the level ratio of the two deck contributions.
  2. At either end position, the opposite deck's contribution is at least 40 dB below the active deck's contribution.
  3. The selectable curves (linear, fast cut, slow cut) are applied, and the measured crossfade response differs between them by at least 6 dB at the quarter-point of the travel.
  4. The crossfader position is persisted and restored after a restart.
- **Verification.** Unit-Test (crossfade response measurement) plus Integrationstest (persistence).
- **Depends on.** MIXER-006, LIB-009.

### MIXER-004 — Stem mixer
- **Statement.** When stems are available, each deck shall expose four stem gain controls (vocals, drums, bass, other) with mute and solo, in addition to the deck fader.
- **Priority.** Optional
- **Acceptance criteria.**
  1. Four stem controls per deck exist and are enabled only when the loaded track has stems available.
  2. Setting a stem gain to zero mutes that stem in the rendered output; the measured level of that stem is at least 40 dB below its unmuted level.
  3. Solo isolates the selected stem(s); with one stem soloed, the measured level of the other stems is at least 40 dB below.
  4. Stem gain changes produce no click; the measured discontinuity is ≤ 1 sample period.
- **Verification.** Unit-Test (stem gain measurement) plus manuelle Abnahme.
- **Depends on.** STEM-001, MIXER-006.

### MIXER-005 — Master gain and limiter
- **Statement.** The mixer shall provide a master gain control and a true-peak limiter at a configurable ceiling (default −0.3 dBFS), applied as the last processing stage before the output device.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The master gain attenuates the output by the configured amount within ±0.2 dB at a mid-scale setting.
  2. The measured true peak of the master output does not exceed the configured ceiling by more than 0.1 dB for any input level up to full scale.
  3. The limiter is the last processing stage before the device; a test verifies the order of the chain.
  4. The ceiling and the master gain are persisted and restored after a restart.
- **Verification.** Unit-Test (offline render measurement) plus Integrationstest (persistence).
- **Depends on.** AUDIO-008, MIXER-006.

### MIXER-006 — Click-free parameter changes
- **Statement.** Every continuous mixer parameter (fader, EQ band, filter cutoff, crossfader, stem gain, pitch) shall be ramped over a bounded interval so that a parameter change never produces a discontinuity larger than one sample period.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A parameter step change applied while audio is playing produces a measured discontinuity of ≤ 1 sample period in the rendered output; the check runs for each listed parameter.
  2. The ramp duration is configurable and lies within the documented range (default ≤ 20 ms for faders).
  3. A ramp never exceeds the target value by more than 0.1 dB of overshoot.
  4. The check runs in CI as part of the audio safety suite.
- **Verification.** Unit-Test (discontinuity measurement).
- **Depends on.** AUDIO-005, QA-002.

### MIXER-007 — Panic mute
- **Statement.** The mixer shall provide a panic action that mutes both decks immediately and fades the master output within 200 ms, reachable by a single keyboard shortcut.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Triggering panic mute reduces the measured master output level by at least 30 dB within 200 ms.
  2. The action is reachable from any interface state, including while a modal is open, by a global shortcut.
  3. The action is not triggered by a plain key press held for more than 500 ms without release-and-press semantics (a documented behaviour that avoids accidental triggering).
  4. The panic state is indicated visibly and can be cleared by an explicit action.
- **Verification.** Integrationstest (panic response measurement) plus manuelle Abnahme.
- **Depends on.** MIXER-005, MIDI-002.

### MIXER-008 — Channel trim and loudness based auto gain
- **Statement.** Each deck shall provide a channel trim — a gain of the whole channel in front of the equaliser, the filter and the pre-fader listen — and the application shall measure the integrated loudness of a track according to ITU-R BS.1770-4 and offer an auto gain that brings a measured track to a configured target loudness by moving that trim. The auto gain shall never exceed the configured peak headroom and shall never guess a level for a track that was not measured.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The trim is a linear gain of the channel in front of the equaliser, the filter and the pre-fader listen; its accepted range is 0.25 … 2.0 (about −12 dB … +6 dB), a value outside the range is clamped rather than refused, and the default of a deck is 1.0 (0 dB).
  2. A change of the trim is ramped inside the engine: the measured discontinuity of the rendered output is ≤ 1 sample period (MIXER-006).
  3. The trim is reachable from the interface, from a MIDI binding and from a macro, and the three paths produce the same value; the value the interface shows is the value the engine holds.
  4. The measurement reports the K-weighted integrated loudness in LUFS, the sample peak and the true peak, and it follows ITU-R BS.1770-4; a measurement of a known test signal agrees with the reference value within 0.1 LU.
  5. The auto gain moves the trim of a deck to the gain that brings the measured track to the configured target loudness: with the default target of −14 LUFS, a track measured at −20 LUFS receives the linear gain of +6 dB and a track measured at −10 LUFS receives the linear gain of −4 dB.
  6. The gain is limited by the configured headroom: the true peak of the track after the applied gain never exceeds the configured ceiling (default −1 dBFS); a quiet track with a loud peak stays below the target instead of being pushed up.
  7. A track that was never measured keeps the trim of the deck; the auto gain estimates no level, and the interface states that no measurement is available for the track.
  8. The measurement is stored with the track in the library, survives a restart, and the measured loudness is visible in the track list and on the deck.
  9. The measurement and the gain are computed outside the audio callback; neither the measurement nor the auto gain blocks the audio path.
- **Verification.** Unit-Test (trim range, ramp and loudness measurement) plus Integrationstest (measurement → library → trim path) plus manuelle Abnahme.
- **Depends on.** MIXER-006, AUDIO-008, LIB-009, CORE-006.

### MIXER-009 — Per-deck DJ effect rack
- **Statement.** Each deck shall carry a DJ effect rack behind its equaliser and its filter and in front of its channel fader, holding a stereo echo, a stereo reverb, a stereo flanger and a stereo phaser whose wet shares are scaled by a common mix control; the delay of the echo shall be lockable to the beat of the deck; the flanger and the phaser shall carry a selectable low frequency modulation with a selectable rate, depth and feedback.
- **Priority.** Optional
- **Acceptance criteria.**
  1. The rack holds a stereo echo, a stereo reverb, a stereo flanger and a stereo phaser; all four are reachable per deck, and the state of one deck does not change the other deck.
  2. The rack sits behind the equaliser and the filter and in front of the channel fader: the pre-fader listen and the master output both carry the effects, which is verified by the order of the chain.
  3. The mix control scales the wet share of every effect between 0 (the deck is dry) and 1 (the wet mix of the effect itself); the change is ramped and produces a discontinuity of ≤ 1 sample period.
  4. The delay of the echo can be locked to a beat division of the deck (quarter, half, dotted quarter, whole beat); with the lock active the delay follows the effective tempo of the deck, and the lock holds itself when the tempo of the deck changes.
  5. The parameters of the rack are automatable by MIDI and by a macro in the same way as a fader.
  6. All four effects are covered by unit tests of their processing behaviour: the length of the delay line, the bound of the feedback and the bound of the decay.
  7. The flanger and the phaser modulate their signal: with a modulation depth above zero and a rate above the lower bound, the wet signal differs measurably from the dry signal and from the same effect with a depth of zero; a wet share of 0.0 leaves the signal bit-for-bit unchanged.
  8. The flanger and the phaser are realtime-safe: their buffers are allocated before the audio callback runs, their processing allocates nothing, takes no lock and calls no system function; they are listed in the audited realtime functions of `scripts/check-rt-safety.sh`.
  9. The rate, the depth and the feedback of the flanger and of the phaser are clamped into their accepted ranges instead of being refused, and a value that is not finite becomes the lower end of its range.
  10. The read-back of the mixer state reports the wet share of the flanger and of the phaser next to the wet share of the echo and of the reverb, so the interface holds no second copy of the rack.
- **Verification.** Unit-Test (effect behaviour) plus Integrationstest (chain order and tempo lock) plus Integrationstest (read-back of the four wet shares).
- **Depends on.** MIXER-006, BPM-002, BPM-007.

### MIXER-010 — Headphone split cue
- **Statement.** The cue bus shall be able to play the cued signal on the left channel of the headphones and the master output on the right channel: with the split engaged the left channel carries the cue bus — the cued decks and the audition of the library — folded to mono, the right channel carries the master bus folded to mono. The switch shall be reachable from the studio, from a MIDI controller and from the keyboard, and the studio shall hold no second copy of the state: the value the interface shows is the value the engine holds.
- **Priority.** Preset
- **Acceptance criteria.**
  1. With the split engaged the left channel of the headphone output carries the cue bus and the right channel the master bus; the audition of the library belongs to the cue bus and never reaches the master bus.
  2. Both channels are folded to mono, so a difference between the channels of a source never reaches the other ear; the gain of the cue bus scales both sides, so the switch does not change the loudness of the headphones.
  3. The switch is reachable from the studio (a button of the mixer), from a MIDI controller (a learnable target that carries no value) and from the keyboard (`Ctrl+Shift+M`); the three paths reach the same state of the engine.
  4. The state is read back from the engine: the value the interface shows is the value the engine holds, and the split survives the reopening of a deck.
  5. The switch is a decision and not a movement: it is written into the settings of the user right away, without waiting for a window (MIXER-011).
  6. The split is a part of the session of the mixer: it survives the restart of the application (MIXER-011).
- **Verification.** Unit-Test (the routing of the split on the left and the right channel) plus Integrationstest (the read-back, the three paths and the restore) plus manuelle Abnahme (the headphones of the DJ).
- **Depends on.** AUDIO-009, MIXER-006, MIDI-002.

### MIXER-011 — Mixer session persistence
- **Statement.** The controls of the mixer — the split of the cue bus, the blend of the cue bus, the gain of the cue bus and the gain of the master output — shall be settings of the user: they shall live in the section `[mixer]` of the settings, they shall be written back without the DJ asking for it, and the next start of PhairDJ shall begin with the mixer the DJ left.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The section `[mixer]` of the defaults and of the schema of the product carries `cue_split_enabled`, `cue_mix`, `cue_gain` and `master_gain`; a settings file without the section starts with the defaults of the product.
  2. A continuous control is written automatically: the faders wait for the window of the studio (500 ms) before the file of the user is written, so a burst of steps becomes a single write; a switch is written right away.
  3. The file of the user is written as a whole and atomically — a temporary file and a rename — and is never edited in place; the file stays readable for its owner alone.
  4. A control that changed in the last moments of the session is written before the application ends: the wait of the faders never takes the change of the DJ with it.
  5. The next start of the application reads the values back and hands them to the engine: the mixer of the next session is the mixer of the last session, the split of the cue bus included.
  6. The studio holds no second copy of the values: the controls of the panel are read from the engine.
- **Verification.** Unit-Test (the read-back, the write and the flush at the end of the session) plus Integrationstest (the restart) plus manuelle Abnahme (the mixer of the next session).
- **Depends on.** CORE-006, MIXER-005, MIXER-010.

---

# 9. Transition macros

### MACRO-001 — Recording of control events
- **Statement.** The application shall record the user's control changes (from interface, keyboard or MIDI) with monotonic timestamps while the macro recorder is active, and shall convert the recording into a beat-relative event list when recording stops.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Every control change made during an active recording is present in the recorded event list with its channel, its value and its time.
  2. The event timestamps are monotonically non-decreasing and are taken from a monotonic clock.
  3. The converted event list expresses each event's time in bars relative to the deck's beatgrid.
  4. Starting and stopping the recorder is visible in the interface and produces exactly one macro per recording session.
- **Verification.** Integrationstest (record and convert test).
- **Depends on.** BPM-002, MACRO-003.

### MACRO-002 — Macro storage format
- **Statement.** Macros shall be stored as human-readable JSON documents with a version field, an identifier, a name, the referenced track identifiers, an anchor and the event list, in a documented directory of the application-support area.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A stored macro file parses as JSON and contains the fields identifier, name, version, tracks, anchor, duration and events.
  2. The schema version is present and incrementing it triggers a defined migration path; a macro with an unknown future version is refused with a named error.
  3. The file can be read, edited and rewritten by an external text editor and is re-imported without loss.
  4. A macro is bound to a track pair; the stored identifiers resolve to library entries or are marked as unresolved.
- **Verification.** Unit-Test (schema parse and migration) plus Integrationstest (store round-trip).
- **Depends on.** CORE-003, LIB-009.

### MACRO-003 — Beat-relative anchoring
- **Statement.** A macro shall be anchored to a position on a deck's beatgrid — either a bar offset or a phrase marker with an offset — so that it stays musically aligned at a different tempo.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The anchor is stored as a deck reference plus a bar offset or a phrase reference with an offset.
  2. Replaying the same macro at a playback tempo 10 % different from the recording tempo keeps the anchor at the same musical position; the measured anchor deviation is ≤ 10 ms.
  3. A macro anchored to a phrase marker resolves the marker from the current analysis of the loaded track.
  4. An anchor that cannot be resolved is refused at replay time with a named error and the playback state is unchanged.
- **Verification.** Integrationstest (anchor resolution at varied tempo).
- **Depends on.** BPM-002, BPM-004, BPM-007.

### MACRO-004 — Sample-accurate replay
- **Statement.** Replaying a macro shall schedule its events on the engine clock with sample-accurate timing relative to the anchor, using pre-computed easing curves so that the realtime path stays branch-free.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Each event of a replayed macro reaches the engine within 1 sample period of its scheduled time.
  2. The easing curve of an event matches the recorded curve within 0.5 % of the value range at every sampled point.
  3. The replay path performs no allocation and takes no lock; the allocation trap of AUDIO-005 reports zero events during a macro replay.
  4. A macro can be paused, cancelled and trimmed while it runs; the engine state reflects the action within one buffer period.
- **Verification.** Unit-Test (easing and timing) plus Integrationstest (replay under allocation trap).
- **Depends on.** AUDIO-005, MACRO-002.

### MACRO-005 — Transition modes
- **Statement.** The application shall offer a half-automatic mode (the user triggers the macro and it runs to completion) and a full-automatic chaining mode (the next track is started by the macro itself), and shall offer a non-intrusive suggestion when a good moment to fire a macro is approaching.
- **Priority.** Optional
- **Acceptance criteria.**
  1. In half-automatic mode, the macro runs to completion after a single user trigger and can be cancelled by the user.
  2. In chaining mode, the macro starts the next track at the point defined in the macro and the transition completes without user input.
  3. The suggestion cue is a non-blocking visual hint, appears no earlier than the configured lead time, and disappears when it no longer applies.
  4. No mode is enabled by default; the user selects the mode explicitly.
- **Verification.** Integrationstest (mode behaviour) plus manuelle Abnahme.
- **Depends on.** MACRO-004, UI-006.

### MACRO-006 — Macro editing
- **Statement.** The application shall provide a beat-aligned timeline editor in which the recorded events of a macro can be retimed, re-valued, deleted, re-eased and quantised to bars, beats or sixteenth notes.
- **Priority.** Preset
- **Acceptance criteria.**
  1. An event can be dragged to a new time, and the new time snaps to the selected quantisation grid; the stored value equals the snapped position.
  2. An event can be deleted and its easing changed; the stored macro reflects both changes after a reload.
  3. The editor shows lanes for the most-used channels automatically, and every channel of the macro is reachable.
  4. The editor operates on a beat-aligned grid whose spacing follows the deck's beatgrid.
- **Verification.** Integrationstest (edit and reload test) plus manuelle Abnahme.
- **Depends on.** MACRO-002, UI-006.

### MACRO-007 — Live user override
- **Statement.** While a macro is replaying, a user action on a channel that the macro drives shall take precedence over the macro for that channel until the macro ends.
- **Priority.** Preset
- **Acceptance criteria.**
  1. During a replay, moving the deck A fader takes effect immediately and the macro no longer drives that channel afterwards.
  2. Channels not touched by the user continue to be driven by the macro.
  3. The override state is visible in the macro editor while the macro runs.
  4. After the macro ends, the overridden channel retains the user's value.
- **Verification.** Integrationstest (override behaviour) plus manuelle Abnahme.
- **Depends on.** MACRO-004.

### MACRO-008 — Macro fidelity and portability
- **Statement.** A recorded macro shall replay with a trajectory equal to the recorded one, and a macro file shall be importable and exportable independently of the application's internal storage.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The replayed fader trajectory of the reference macro differs from the recorded trajectory by at most 0.5 % of the value range at every sampled point.
  2. Exporting a macro produces a JSON file that can be imported into a fresh installation and replayed, with the same trajectory as the original.
  3. On import, the referenced tracks are resolved by ISRC first, then by title, artist and duration; unresolved references are reported, not silently dropped.
  4. A macro whose duration exceeds the remaining track length is refused at replay time with a warning naming both durations.
- **Verification.** Integrationstest (round-trip fidelity test) plus manuelle Abnahme.
- **Depends on.** MACRO-002, MACRO-004.

---

# 10. Lyrics

### LYR-001 — Lyrics resolution chain
- **Statement.** Lyrics shall be resolved for a track by trying, in order: embedded lyrics tag, sidecar `.lrc` file, cached lyrics, the optional online lookup, and local forced alignment; the first successful source wins.
- **Priority.** Preset
- **Acceptance criteria.**
  1. For a track carrying an embedded tag, the resolved source is the tag; for a track with only a sidecar file, the source is the sidecar file.
  2. A successful resolution writes the result to the cache; a second resolution of the same track reads from the cache and issues no network request.
  3. When the online lookup returns no result, the resolver continues with the local alignment step and the resolved source is reported as such.
  4. The resolver never blocks playback: the deck remains playable while a resolution is in progress.
- **Verification.** Integrationstest (resolver chain test with mocked lookup).
- **Depends on.** CORE-002, LYR-003.

### LYR-002 — Source disclosure
- **Statement.** The interface shall always show which source the displayed lyrics came from, and shall distinguish a source that involved a network call from a purely local one.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The lyrics panel shows a source label (tag, sidecar file, cache, network, local alignment) for every displayed lyric set.
  2. A source that involved a network call is marked as such in text and not only by colour.
  3. The label reflects the actual source of the current lyrics, verified by an automated test that renders each source state.
  4. The label is readable at the default interface scaling and by a screen reader.
- **Verification.** Integrationstest (source label test) plus manuelle Abnahme.
- **Depends on.** LYR-001, UI-005.

### LYR-003 — Network lookup is opt-in and audio-free
- **Statement.** The online lyrics lookup shall be disabled by default, shall require an explicit user consent that names the service and the transmitted data, shall never transmit audio, and shall be reversible at any time.
- **Priority.** Preset
- **Acceptance criteria.**
  1. On a fresh installation the online lookup is disabled; the connection counter stays at 0 while tracks without local lyrics are played.
  2. The consent dialog names the service, the transmitted fields (artist, title, album, duration) and states that no audio is transmitted; the user can choose to allow once, to allow always or to refuse.
  3. A request body captured during the lookup contains no audio data and none of the audio file's content.
  4. After the user revokes the consent, no further request is issued and the setting is off after a restart.
- **Verification.** Integrationstest (consent and request inspection) plus manuelle Abnahme.
- **Depends on.** SEC-002, LYR-001.

### LYR-004 — Network request discipline
- **Statement.** Every outbound lyrics request shall have a timeout of 5 s and at most two retries with exponential backoff, shall not retry on a 4xx response, and shall fail into the local fallback rather than propagate an error to the interface.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A request against a non-responsive host is abandoned after ≤ 15 s in total and the resolver continues with the local step.
  2. A 404 response is answered with exactly one request attempt.
  3. No lyrics-related error is presented as a blocking error; the panel states that no lyrics are available and names the reason.
  4. Every outbound request and its outcome is recorded in the network log with the timestamp, the host and the result.
- **Verification.** Integrationstest (timeout and retry test).
- **Depends on.** LYR-003, SEC-003.

### LYR-005 — Local forced alignment
- **Statement.** The application shall be able to produce timed lyrics locally by transcribing the separated vocals stem on the device and aligning the words to the audio, and shall use an existing plain-text lyric as a transcript hint when one is available.
- **Priority.** Optional
- **Acceptance criteria.**
  1. Alignment of the reference track produces an LRC document with a timestamp per line; the timestamps are monotonically non-decreasing.
  2. The alignment runs on the device; the connection counter stays at 0 during the run.
  3. When a plain-text lyric exists, it is used as the transcript hint and the alignment uses it.
  4. The alignment result is deterministic for the same input: two runs produce identical timestamps within 50 ms.
- **Verification.** Integrationstest (alignment determinism and format test).
- **Depends on.** STEM-001, LYR-001.

### LYR-006 — Lyrics display modes
- **Statement.** The application shall offer three lyrics display modes — inline, karaoke overlay and off — switchable by a single control, and shall highlight the active line in text as well as by brightness.
- **Priority.** Optional
- **Acceptance criteria.**
  1. All three modes are selectable and the current mode is persisted across restarts.
  2. In karaoke mode the active line is highlighted, and the active line is identifiable without colour perception.
  3. The active line corresponds to the playback position within 250 ms.
  4. The lyrics panel can be hidden with one action, and hiding it does not interrupt playback.
- **Verification.** Integrationstest (mode and timing test) plus manuelle Abnahme.
- **Depends on.** LYR-002, UI-005.

### LYR-007 — Lyrics never block playback
- **Statement.** The absence of lyrics shall never prevent a track from being played, and an instrumental track shall be reported as having no lyrics rather than as an error.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A track without any lyrics source loads and plays normally; the panel states that no lyrics are available.
  2. The resolution process runs on a worker thread; the interface remains responsive during it.
  3. Cancelling a pending resolution leaves the deck in its previous, playable state.
  4. A lyrics export writes a standard LRC file that another tool can read.
- **Verification.** Integrationstest (no-block test) plus manuelle Abnahme.
- **Depends on.** LYR-001.

---

# 11. MIDI, keyboard and mouse

### MIDI-001 — Complete operation without a controller
- **Statement.** Every function required for a live set — loading a track, transport, cue, sync, loop, pitch, EQ, filter, crossfader, panic, lyrics display — shall be reachable from the keyboard alone, without any MIDI controller being connected.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The manual QA checklist for a release can be completed entirely with the keyboard; each checklist step names the key or key combination used.
  2. Global shortcuts work when no particular interface element has focus.
  3. Every action reachable by a mouse gesture has a keyboard equivalent.
  4. No function is reachable only through a pointer device.
- **Verification.** manuelle Abnahme (keyboard-only run of the release checklist).
- **Depends on.** MIDI-002, QA-007.

### MIDI-002 — Configurable key map
- **Statement.** Keyboard bindings shall be defined in an editable, human-readable configuration file with a documented format, with a shipped default map and a user copy that overrides it.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The default map defines bindings for all functions listed in MIDI-001, and the shipped file is valid against the documented schema.
  2. A binding changed in the user file takes effect after the next start (or after an explicit reload action) and the old binding is no longer active.
  3. The format supports modifier combinations and physical-key fallback for non-Latin keyboard layouts.
  4. An invalid binding entry is rejected with a named error naming the entry, and the remaining bindings stay active.
- **Verification.** Unit-Test (schema validation) plus Integrationstest (override behaviour).
- **Depends on.** CORE-006, MIDI-001.

### MIDI-003 — MIDI input and device management
- **Statement.** The application shall enumerate connected MIDI devices, open a device for input, and handle hot-plug: a connected device appears without a restart and a disconnected device is closed without an error dialog.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A connected device appears in the device list within 2 s of being connected.
  2. A device can be selected as input; the selection is persisted and restored after a restart.
  3. Disconnecting a device during playback closes the session and raises at most a non-blocking notice.
  4. Two devices of the same model can be connected simultaneously and are distinguished by name and port.
- **Verification.** Gerätetest (real controller) plus Integrationstest (hot-plug simulation).
- **Depends on.** PLATFORM-002.

### MIDI-004 — MIDI learn
- **Statement.** The user shall be able to bind any MIDI control to any application function by selecting the control in the interface and moving a physical control, and the learned binding shall be stored in the user's binding file.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Starting MIDI learn on a control captures the next incoming message of an absolute type and binds that control to it.
  2. The learned binding is written to the user binding file with a comment recording its origin, and survives a restart.
  3. An existing binding for that control can be replaced or removed; after removal the control is no longer driven by MIDI.
  4. Starting MIDI learn and never moving a control can be cancelled without any change to the existing bindings.
- **Verification.** Integrationstest (learn and persist test) plus manuelle Abnahme.
- **Depends on.** MIDI-002, LIB-009.

### MIDI-005 — MIDI latency
- **Statement.** The time from a MIDI event being received by the operating system to the corresponding engine setter being applied shall stay at or below 5 ms.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured event-to-setter latency at the 99th percentile is ≤ 5 ms over a 10 000-event synthetic stream.
  2. The measurement is taken on the reference host and reported with the method.
  3. No event is dropped in the measured stream; the received count equals the applied count.
  4. The latency check runs in CI on the reference hosts.
- **Verification.** Benchmark (MIDI latency benchmark).
- **Depends on.** MIDI-003, AUDIO-002.

### MIDI-006 — Controller profiles
- **Statement.** The application shall ship profiles for common controllers that map their controls to the application's functions, and the profile format shall be documented.
- **Priority.** Optional
- **Acceptance criteria.**
  1. Profiles are provided for at least three common controller models and each profile is validated against the schema in CI.
  2. Loading a profile binds its controls; the bound controls are listed in the settings view.
  3. A profile that does not match the connected device is refused with a named error.
  4. A user profile can be added without modifying the application.
- **Verification.** Unit-Test (profile schema validation) plus Gerätetest (profile on real controller).
- **Depends on.** MIDI-002, MIDI-004.

### MIDI-007 — Soft takeover
- **Statement.** When a hardware fader is bound to a software parameter, the hardware value shall be ignored until it crosses the software parameter's current position, so that the software and hardware controls do not fight.
- **Priority.** Preset
- **Acceptance criteria.**
  1. After the software fader is moved, moving the hardware fader does not change the parameter value until the hardware value passes the software value.
  2. Once the takeover is completed, the hardware fader drives the parameter again.
  3. The takeover state is visible in the interface for the affected control.
  4. The behaviour is asserted for every bound continuous control of the reference controller profile.
- **Verification.** Integrationstest (takeover state machine) plus Gerätetest.
- **Depends on.** MIDI-004, MIXER-006.

### MIDI-008 — Mouse gestures with alternatives
- **Statement.** Mouse gestures shall be supported for scrubbing, filter control and knob adjustment, and every gesture shall have a keyboard or menu alternative; gestures shall be configurable.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A vertical drag on a deck waveform applies the configured function (default: filter), a horizontal drag scrubs, and the wheel adjusts a focused knob in the configured step (default 1 %, with a coarse modifier of 10 %).
  2. Every gesture has a documented alternative that is not a gesture; the manual QA checklist names the alternative for each gesture.
  3. A double click on a knob resets it to its default value.
  4. Gestures can be disabled or remapped in the settings, and the new mapping takes effect without a restart.
- **Verification.** Integrationstest (gesture mapping test) plus manuelle Abnahme.
- **Depends on.** MIDI-001, CORE-006.

# 12. Plugins and external agents

### PLUG-001 — CLAP plugin host
- **Statement.** The application shall host CLAP audio plugins on the master, deck and stem channels, discovering them in the bundled plugin directory, in the user plugin directory and in the system plugin directory.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A plugin placed in each of the three documented locations is discovered and can be inserted on a channel.
  2. The plugin's parameters are exposed as automatable parameters and can be driven by MIDI and by macros like built-in controls.
  3. Inserting and removing a plugin during playback produces no discontinuity larger than one sample period.
  4. The list of discovered plugins, with their version and vendor, is visible in the interface.
- **Verification.** Integrationstest (discovery and loading test with a reference plugin) plus manuelle Abnahme.
- **Depends on.** MIXER-006, CORE-005.

### PLUG-002 — Plugin watchdog
- **Statement.** A plugin that exceeds its CPU budget in the audio thread shall be muted automatically and the user shall be informed; the budget shall be configurable.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A plugin that blocks the callback for more than the configured budget (default 200 ms) is muted automatically and the mute is observable in the host status.
  2. The user receives a notice naming the plugin and the measured overrun.
  3. The audio output remains uninterrupted while the offending plugin is muted; no additional underrun occurs.
  4. The default budget is documented in the user documentation.
- **Verification.** Integrationstest (watchdog test with a deliberately blocking plugin).
- **Depends on.** AUDIO-005, PLUG-004.

### PLUG-003 — Built-in effect plugins
- **Statement.** The application shall ship built-in plugins for three-band equaliser, filter, echo/delay, reverb, beat-roll and limiter, each usable on any insertable channel.
- **Priority.** Optional
- **Acceptance criteria.**
  1. Each of the six plugins loads on every insertable channel and can be removed again.
  2. Each plugin has at least one automatable parameter that can be driven by a macro.
  3. Each plugin is covered by at least one unit test of its processing behaviour.
  4. The built-in limiter is the same implementation as the master limiter of AUDIO-008.
- **Verification.** Unit-Test (per-plugin behaviour) plus Integrationstest (insert and remove).
- **Depends on.** PLUG-001, MIXER-005.

### PLUG-004 — Failure isolation
- **Statement.** A failing plugin, script or agent call shall not crash or degrade the host: the failing component is bypassed, a notice is raised, and the rest of the application continues to function.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A plugin that throws during processing is bypassed, the audio path continues dry, and the application remains running.
  2. A script that throws is suspended after the first failure and the error is shown; the rest of the application remains usable.
  3. The user can remove the failing component from the chain and continue the session.
  4. The failure and its cause are recorded in the log with the component identity.
- **Verification.** Integrationstest (fault injection test per component type).
- **Depends on.** PLUG-002.

### PLUG-005 — Script sandbox
- **Statement.** The scripting engine shall run scripts in a sandbox with no access to the filesystem, the network, or process execution; a script may reach only the API surface explicitly granted by its manifest.
- **Priority.** Optional
- **Acceptance criteria.**
  1. A script that attempts a filesystem, network or process call fails with a sandbox violation error and cannot perform the action.
  2. The API surface reachable by a script is exactly the set declared in its manifest; an undeclared call is refused.
  3. The sandbox test suite proves the absence of the forbidden capabilities; the test runs in CI.
  4. A script that exceeds its execution time budget is suspended and reported.
- **Verification.** Unit-Test (sandbox capability tests).
- **Depends on.** PLUG-004.

### PLUG-006 — Script manifest and permissions
- **Statement.** Each script shall declare a manifest with identifier, name, version, requested permissions and an entry point; the user shall approve the permissions at installation time and be able to revoke them afterwards.
- **Priority.** Optional
- **Acceptance criteria.**
  1. A script without a valid manifest is refused with a named error.
  2. Requested permissions are listed to the user in plain language before the script is enabled.
  3. The granted permissions are stored in the user's settings and are visible in the settings view.
  4. Revoking a permission takes effect at the next script start and the script receives a permission error.
- **Verification.** Integrationstest (manifest and permission test).
- **Depends on.** PLUG-005, CORE-006.

### PLUG-007 — MCP bridge for external agents
- **Statement.** The application shall expose a curated tool set to external agents over the Model Context Protocol on a local transport (standard input/output by default, a local socket as an option), and the bridge shall be disabled by default.
- **Priority.** Optional
- **Acceptance criteria.**
  1. On a fresh installation the bridge is inactive; no local socket is opened and no agent can connect.
  2. Enabling the bridge requires an explicit user action and a visible indicator states that an agent is connected.
  3. The exposed tool set covers library search, track loading, deck state, tempo ratio, hot cue trigger (the eight pads of a deck), macro listing, macro creation and macro application, and exposes no other capability.
  4. The bridge listens only on the local transport; it does not accept connections from the network.
  5. The bridge speaks the JSON-RPC dialect of the Model Context Protocol over standard input/output; a tool call is answered with a result or with an error that names the reason, and a malformed message does not stop the bridge.
- **Verification.** Integrationstest (bridge lifecycle and tool surface test) plus manuelle Abnahme.
- **Depends on.** SEC-005.

### PLUG-008 — Agent tool audit and rate limiting
- **Statement.** Every call to an agent tool shall be recorded in an audit log with its name, its arguments summary and its outcome, and the bridge shall limit the call rate to at most 10 requests per second per client.
- **Priority.** Optional
- **Acceptance criteria.**
  1. The audit log contains one entry per call, including rejected and rate-limited calls.
  2. A client exceeding the limit receives an overload error and the application stays responsive; the limit is configurable.
  3. The audit log can be exported by the user as a plain text file.
  4. The audit log contains no audio content and no full track path.
- **Verification.** Integrationstest (audit and rate-limit test).
- **Depends on.** PLUG-007, SEC-005.

---

# 13. User interface

### UI-001 — The interface is Rust only
- **Statement.** The desktop interface shall be implemented entirely in Rust with the iced toolkit; the project shall contain no TypeScript, no JavaScript bundle, no web view and no browser runtime dependency.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A repository scan finds zero `.ts`, `.tsx`, `.js` or `.jsx` sources and no web-view dependency in the workspace manifests.
  2. The application binary contains no embedded browser engine and no JavaScript runtime.
  3. The user interface crate depends only on the iced toolkit and on the workspace crates; the dependency check reports no unexpected runtime dependency.
  4. The build of the desktop application requires no Node.js toolchain.
- **Verification.** Integrationstest (repository policy check) plus Gerätetest (application start).
- **Depends on.** CORE-005.

### UI-002 — Quiet default surface
- **Statement.** The interface shall follow a dark, low-saturation default theme in which colour conveys state only, and each panel shall answer exactly one question; no panel shall present information that is not used in the current task.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The default theme is dark; the token set is defined once and referenced by the implementation.
  2. Every colour used in the interface comes from the token set; a check reports zero hard-coded colours outside the token module.
  3. Each panel has a documented single question, and the review checklist confirms that no panel duplicates another's content.
  4. The interface offers no onboarding tour, no red-dot badge, no tip of the day and no upsell prompt.
- **Verification.** Integrationstest (token and policy check) plus manuelle Abnahme.
- **Depends on.** CORE-004.

### UI-003 — Three working modes
- **Statement.** The interface shall offer the modes Classic (three-band equaliser per deck), Stem (four stem faders per deck) and Macro (transition timeline), switchable at any time without interrupting playback.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The three modes are selectable and the current mode is visible at all times.
  2. Switching a mode during playback does not stop the audio; the output continues without an interruption longer than 200 ms.
  3. Each mode shows the controls it is responsible for and hides the others; the hidden controls are not reachable by keyboard in that mode.
  4. The selected mode is persisted and restored after a restart.
- **Verification.** Integrationstest (mode switch test) plus manuelle Abnahme.
- **Depends on.** UI-002, DECK-007.

### UI-004 — Non-blocking rendering
- **Statement.** No computation that can take longer than one frame shall run on the interface thread; such work shall run on a worker and publish only the finished result.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Waveform computation, analysis progress handling and library queries all execute on worker threads; an instrumented run shows no such call on the interface thread.
  2. The interface remains responsive (frames continue to be produced) while a 100 000-track library is searched.
  3. A result that has been superseded by a newer request is discarded rather than displayed.
  4. The interface thread performs no blocking wait longer than 16 ms during a normal session; the longest observed block is recorded by the frame-time instrumentation.
- **Verification.** Integrationstest (thread-affinity check) plus Benchmark (frame time).
- **Depends on.** PERF-003, UI-002.

### UI-005 — Accessible controls
- **Statement.** Every interactive control shall be reachable by keyboard, shall carry an accessible name and a description, and shall never convey state by colour alone.
- **Priority.** Preset
- **Acceptance criteria.**
  1. An automated traversal reaches every interactive control of the main surfaces using the keyboard only and reports zero unreachable controls.
  2. Every interactive control exposes an accessible name; the automated check reports zero unnamed controls.
  3. Every state that is shown by colour is also shown by a text label, an icon or a shape; the review checklist confirms this for the deck, mixer, library and lyrics surfaces.
  4. The focus order follows the visual order and the focus indicator is visible against every surface.
- **Verification.** Integrationstest (accessibility traversal) plus manuelle Abnahme.
- **Depends on.** UI-002.

### UI-006 — Screen reader support
- **Statement.** The application shall expose its state to screen readers: the focused control, its value, the deck state and the lyrics position shall be announced as state changes.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The platform screen reader announces the name and value of every control when it receives focus.
  2. Changes to the deck state (playing, paused, cued) and to the active lyrics line are announced within 500 ms of the change.
  3. The application provides no focus trap and no element that is announced as a button but is not operable.
  4. The screen reader check is executed on macOS and on Linux with the platform screen reader.
- **Verification.** Gerätetest (screen reader on both platforms) plus manuelle Abnahme.
- **Depends on.** UI-005.

### UI-007 — Appearance and motion preferences
- **Statement.** The interface shall respect the operating system's contrast, colour-scheme, text-size and reduced-motion preferences, and shall offer a light theme as an option.
- **Priority.** Optional
- **Acceptance criteria.**
  1. The interface switches to the light or dark scheme according to the system preference and the explicit user choice wins over it.
  2. Text scaling of 150 % does not clip any control label or truncate a value; a check reports zero clipped labels.
  3. With reduced motion enabled, no animation longer than 100 ms is triggered.
  4. With increased contrast enabled, the focus indicator and all state indicators remain distinguishable.
- **Verification.** Integrationstest (scaling and motion checks) plus manuelle Abnahme.
- **Depends on.** UI-005.

### UI-008 — Settings, library browser and macro editor surfaces
- **Statement.** The interface shall provide a library browser with search and filters, a settings editor that writes through the core configuration loader, and a macro editor on a beat-aligned timeline, each as its own surface reachable in one action.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The library browser offers search and the filters of LIB-005 and shows the result count; a filter change updates the list within 200 ms.
  2. The settings editor writes through the core configuration loader; the file on disk is complete and valid after every change (no intermediate invalid state is observable).
  3. The macro editor shows the events of the selected macro on a beat-aligned timeline and supports the edits of MACRO-006.
  4. Each of the three surfaces can be opened and closed in one action, and closing returns to the previous view.
- **Verification.** Integrationstest (surface behaviour test) plus manuelle Abnahme.
- **Depends on.** LIB-005, MACRO-006, CORE-006.

---

# 14. Performance budgets

### PERF-001 — Audio round-trip latency
- **Statement.** The end-to-end audio round-trip latency shall be at most 10 ms in the default configuration and shall be reported by a benchmark on the reference host.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured round-trip latency on the reference host with the default configuration (44 100 Hz, 128 frames) is ≤ 10 ms.
  2. The benchmark reports the sample rate, the buffer size and the measurement method alongside the value.
  3. The value is reproducible over 10 runs with a spread of ≤ 1 ms.
  4. A regression beyond the budget fails the benchmark job.
- **Verification.** Benchmark (audio latency benchmark).
- **Depends on.** AUDIO-003.

### PERF-002 — Audio callback CPU budget
- **Statement.** The audio callback shall consume at most 30 % of the buffer duration on the reference host while two decks and eight stem streams are active.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured callback duration is ≤ 30 % of the buffer duration at the 99th percentile over a 10-minute run with two decks and eight stems.
  2. The measurement covers the complete callback including all processors and the output write.
  3. No underrun occurs during the run; the underrun counter remains at 0.
  4. The measurement runs in CI on the reference hosts and a regression beyond the budget fails the job.
- **Verification.** Benchmark (callback load benchmark).
- **Depends on.** AUDIO-001, STEM-001.

### PERF-003 — Interface frame time
- **Statement.** The interface shall render at a frame time of at most 16 ms (60 frames per second) with two decks loaded, a visible library list and the macro editor open.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured frame time is ≤ 16 ms at the 99th percentile over a 60-second session in the described state.
  2. The measurement covers the complete scene, not only the decks.
  3. The interface never blocks the interface thread for more than one frame; the longest block observed is ≤ 16 ms.
  4. A regression beyond the budget fails the benchmark job.
- **Verification.** Benchmark (frame-time benchmark).
- **Depends on.** UI-004.

### PERF-004 — Start-up time
- **Statement.** The application shall reach a ready-to-play state within 2 s from process start on the reference host with a library of 10 000 tracks.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured time from process start to the first rendered, interactive frame is ≤ 2 s.
  2. The measurement includes opening the database and reading the settings; no separate warm-up phase is excluded.
  3. The measurement is repeated 5 times; the median is ≤ 2 s and the spread is ≤ 500 ms.
  4. The value is reported in the diagnostic view.
- **Verification.** Benchmark (cold start benchmark) plus Gerätetest.
- **Depends on.** LIB-001, PLATFORM-005.

### PERF-005 — Time to first sound
- **Statement.** A track shall produce its first audible sample within 200 ms of the load command on the reference host.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured interval between the load command and the first non-silent rendered frame is ≤ 200 ms for the reference track set.
  2. The measurement covers decoding of the first section, not only the command dispatch.
  3. The measurement is reported per track in the diagnostic view for the loaded deck.
  4. A regression beyond the budget fails the benchmark job.
- **Verification.** Benchmark (time-to-first-sound benchmark).
- **Depends on.** DECK-001, AUDIO-006.

### PERF-006 — Library search latency
- **Statement.** A library search over a dataset of 10 000 tracks shall answer within 50 ms at the 99th percentile.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured p99 search latency over 1 000 queries is ≤ 50 ms at 10 000 tracks.
  2. The same measurement at 100 000 tracks is ≤ 200 ms at the 99th percentile.
  3. The measurement uses prepared statements and reports the query plan used.
  4. A regression beyond the budget fails the benchmark job.
- **Verification.** Benchmark (search latency benchmark).
- **Depends on.** LIB-005, LIB-008.

### PERF-007 — Memory budget
- **Statement.** The application shall keep its resident memory below 600 MB with two decks loaded and below 1.5 GB while a stem analysis is running.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The measured resident memory with two decks loaded and the interface idle is ≤ 600 MB.
  2. The measured peak resident memory during a stem analysis of the reference track is ≤ 1.5 GB.
  3. The pre-decoded PCM per track is bounded by the configured limit (default 200 MB).
  4. The measurements are repeated 3 times and the maximum is reported.
- **Verification.** Benchmark (memory benchmark).
- **Depends on.** STEM-006, AUDIO-001.

### PERF-008 — Benchmark gate
- **Statement.** A tracked benchmark suite shall exist, shall run in CI on the reference hosts, and shall fail the build when a tracked metric regresses by more than 5 % against the stored baseline.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The suite covers at least the metrics of PERF-001 to PERF-007 and stores its baseline with the repository.
  2. A deliberately introduced regression of 6 % in a tracked metric is detected and fails the benchmark job; a regression of 3 % does not fail it.
  3. The benchmark job records the measured values and the comparison against the baseline as an artefact.
  4. The benchmark suite is runnable locally with a single documented command.
- **Verification.** Integrationstest (benchmark gate test).
- **Depends on.** —

### PERF-009 — Long-running stability
- **Statement.** The application shall sustain a four-hour continuous session with two decks playing and the interface active without a crash, an audio underrun or unbounded memory growth.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A four-hour automated session (playlist playback with cue jumps, scratch gestures, macro firings and library browsing) completes without a process crash or an audio underrun; the underrun counter remains at 0.
  2. The resident memory at the end of the session is not more than 10 % above the value measured at the 10-minute mark.
  3. The audio output continues without a gap longer than 100 ms during the session, as measured by the loopback capture.
  4. The session runs on the reference hosts and is executed before a release candidate is accepted.
- **Verification.** Gerätetest (four-hour session on the reference host).
- **Depends on.** PERF-002, QA-007.

---

# 15. Quality assurance

### QA-001 — Test layers and coverage targets
- **Statement.** Every crate shall ship unit tests for its modules, cross-crate behaviour shall be covered by integration tests, and the measured coverage shall reach at least 70 % for the core crates and 60 % for the desktop shell.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The coverage report of the workspace shows ≥ 70 % line coverage for `core/` crates and ≥ 60 % for `apps/desktop`.
  2. Every public function of every crate has either a direct unit test or is covered by an integration test; the coverage check reports no uncovered public function outside the documented exception list.
  3. The exception list is explicit, short, and each entry names a reason and a follow-up.
  4. The coverage gate runs in CI and fails the build when the target is missed.
- **Verification.** Integrationstest (CI coverage gate).
- **Depends on.** CORE-005.

### QA-002 — Audio safety test suite
- **Statement.** The test suite shall prove the realtime guarantees of the engine: no allocation, no lock and no blocking system call inside the audio callback, and no unbounded loop in the realtime path.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A test that traps the allocator during a one-second callback run reports zero allocation events.
  2. The same run reports zero lock acquisitions and zero blocking system calls in the callback.
  3. The static check over the realtime path reports zero unbounded loops.
  4. The suite runs in CI on every platform of the matrix and takes no longer than 60 s.
- **Verification.** Unit-Test (allocator and lock traps) plus Integrationstest (static check).
- **Depends on.** AUDIO-005, MIXER-006.

### QA-003 — Determinism and golden-output tests
- **Statement.** The engine shall be covered by golden-output tests that compare rendered audio against stored reference renders within a documented tolerance, and the same-input/same-output property shall hold on the same host.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Every reference render used by the suite is stored with its licence and its generation command.
  2. The same-host comparison is exact; where cross-hardware comparison is documented as approximate, the tolerance is stated in the reference file and is not larger than the documented bound.
  3. A change of the engine that alters the rendered output by more than the stored tolerance fails the test and requires an explicit update of the reference.
  4. The golden files are regenerated only through the documented command; a manual edit is rejected by the check.
- **Verification.** Unit-Test (golden comparison).
- **Depends on.** AUDIO-010, STEM-008.

### QA-004 — Continuous integration gates
- **Statement.** The continuous integration pipeline shall run formatting, linting, the test suite, the build, the coverage check, the file-length check and the licence audit on every push, and shall block the merge when a gate fails.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Every gate listed runs on each push and reports an individual pass/fail result.
  2. A deliberately introduced failure in any gate causes the pipeline to fail; a green pipeline corresponds to a green result in every gate.
  3. The pipeline builds the desktop application on macOS and on Linux.
  4. The pipeline configuration is documented in the repository.
- **Verification.** Integrationstest (pipeline gate check).
- **Depends on.** QA-001, CORE-007.

### QA-005 — Acceptance records per milestone
- **Statement.** Every milestone shall be backed by an acceptance record under `docs/acceptance/`, following the format defined in `docs/acceptance/README.md`, citing the requirement identifiers it proves and stating the decision taken.
- **Priority.** Preset
- **Acceptance criteria.**
  1. For every milestone listed in the project plan there exists exactly one acceptance record naming the requirement identifiers it covers.
  2. Each record states its status (accepted, rejected, accepted with documented limitation) and the roles that signed it off.
  3. Each record lists the measurements that were taken, with the reference hardware or environment, and contains no claimed measurement that was not executed.
  4. The coverage table `docs/acceptance/REQUIREMENT-COVERAGE.md` reflects the status of every requirement in the record.
- **Verification.** manuelle Abnahme (document review).
- **Depends on.** QA-006.

### QA-006 — Requirement coverage is maintained
- **Statement.** The coverage table shall list every requirement identifier of this document exactly once, with its area, its priority, the acceptance record that covers it, its status and the kind of evidence; no identifier shall be invented, duplicated or missing.
- **Priority.** Preset
- **Acceptance criteria.**
  1. An automated check extracts the identifiers from this document and from the coverage table and reports that the two sets are identical, with 0 differences.
  2. Every row of the table carries a status from the fixed set {accepted, pending, later}; no other value appears.
  3. Every row with status "accepted" names an existing acceptance record that cites the identifier.
  4. The check runs in CI and fails the build when the sets differ.
- **Verification.** Integrationstest (coverage consistency check).
- **Depends on.** QA-005.

### QA-007 — Manual release checklist and test data
- **Statement.** A manual QA checklist shall be executed before every release, covering playback, synchronisation, stems, macros, lyrics sources, MIDI bindings, plugin host, network interruption and audio device interruption; all test fixtures shall be redistributable.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The checklist exists in the repository, is versioned with the release, and every item names the expected observable outcome.
  2. The checklist is executed for the release candidate; each item has a recorded pass/fail result and the failing items are listed in the acceptance record.
  3. Every audio fixture in the repository carries a licence file naming its source and its redistribution licence; the licence check reports zero missing licences.
  4. The checklist covers a network interruption during a lyrics fetch and an audio device interruption during a set, and asserts that the application neither hangs nor loses the session.
- **Verification.** manuelle Abnahme (checklist execution) plus Integrationstest (fixture licence check).
- **Depends on.** PERF-009, QA-005.

---

# 16. Security and privacy

### SEC-001 — No telemetry, no analytics
- **Statement.** The application shall contain no telemetry, no usage analytics, no crash reporting to a remote service and no A/B testing; no component of the baseline shall open a network connection other than as defined in SEC-002.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A repository scan for telemetry and analytics integrations reports zero matches in implementation code.
  2. The connection counter stays at 0 for a 4-hour session containing all core workflows, on a machine with the network reachable but unused.
  3. No identifier of the machine, the user or the library is derived or transmitted anywhere.
  4. The release artefacts contain no crash-uploader component; the check runs in CI.
- **Verification.** Integrationstest (network counter test) plus Gerätetest (4-hour session).
- **Depends on.** CORE-004, SEC-002.

### SEC-002 — Single documented network exception
- **Statement.** The only network capability of the baseline shall be the optional online lyrics lookup; it shall be disabled by default, shall require explicit consent, and every request shall be logged with the timestamp, the host and the result.
- **Priority.** Preset
- **Acceptance criteria.**
  1. With the lookup disabled, the connection counter stays at 0 during a full session; the audit of the network-capable code paths lists exactly one user-triggered feature.
  2. The consent dialog names the service, the transmitted fields and the retention of the response in the local cache.
  3. The network log contains one entry per request with timestamp, host and result, and can be exported by the user.
  4. A panic-kill switch stops all in-flight requests and prevents new ones until it is released.
- **Verification.** Integrationstest (network audit test) plus manuelle Abnahme.
- **Depends on.** LYR-003, SEC-001.

### SEC-003 — Network transparency
- **Statement.** The application shall keep a local, user-readable log of every outbound request, and shall expose it in the interface and as an exportable file.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The log file exists after the first outbound request and contains the fields timestamp, host, purpose and outcome.
  2. The number of log entries equals the number of requests made, plus the number of requests aborted by the panic-kill switch.
  3. The user can export the log as a plain-text file from the settings view.
  4. The log contains no audio content and no credentials.
- **Verification.** Integrationstest (log completeness test).
- **Depends on.** SEC-002, LYR-004.

### SEC-004 — Least privilege for local data
- **Statement.** User data written by the application shall be readable and writable by the owning user only: files shall be created with mode 0600 and directories with mode 0700, and no file shall be created world-readable.
- **Priority.** Preset
- **Acceptance criteria.**
  1. After a first start and an import, the settings file, the database, the macro directory, the stem cache and the log file have mode 0600 and their parent directories have mode 0700.
  2. A test verifies that no artefact is created with mode 0644 or wider.
  3. A symbolic link placed in the place of a data file is refused, and the target of the link is not written through.
  4. The check runs in CI on both supported platforms.
- **Verification.** Unit-Test (file mode and link tests) plus Gerätetest.
- **Depends on.** PLATFORM-007.

### SEC-005 — Agent access is explicit, bounded and audited
- **Statement.** The MCP bridge shall be disabled by default, shall require explicit activation by the user, shall expose only the curated tool set, and shall record every call in an audit log.
- **Priority.** Preset
- **Acceptance criteria.**
  1. No agent can connect before the user activates the bridge; the activation is a deliberate, reversible action.
  2. The exposed tool set is exactly the curated set; an attempt to call an unlisted tool is refused and logged.
  3. Every call, including refusals and rate-limited calls, appears in the audit log.
  4. The bridge does not listen on any network interface.
- **Verification.** Integrationstest (bridge contract test) plus manuelle Abnahme.
- **Depends on.** PLUG-007, PLUG-008.

### SEC-006 — Sandbox and safe mode
- **Statement.** Scripts and plugins shall execute inside their sandbox or with the documented restrictions, and a safe start mode shall launch the application with all third-party components disabled.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A script cannot reach the filesystem, the network or process execution (see PLUG-005); the test suite proves the absence of those capabilities.
  2. Starting the application in safe mode loads no third-party plugin and no script and states this in the interface.
  3. A plugin that blocks or crashes is bypassed according to PLUG-004 and the application stays usable.
  4. No credential, token or private key is stored in the repository; the secret scan in CI reports zero findings.
- **Verification.** Integrationstest (sandbox and safe-mode test) plus Gerätetest.
- **Depends on.** PLUG-005, PLUG-004.

### SEC-007 — Dependency supply chain
- **Statement.** Every third-party dependency shall be pinned in the committed lockfile, shall carry a licence compatible with AGPL-3.0-or-later, and shall be covered by an automated software bill of materials.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The lockfile is committed and the build with it is reproducible; the build fails when the lockfile is missing and no network is available.
  2. The generated SBOM lists every direct and transitive dependency with its version and its licence; the licence check reports zero incompatible entries.
  3. A dependency added without an entry in the third-party notice file fails the licence check.
  4. The SBOM is attached to each release artefact.
- **Verification.** Integrationstest (SBOM and licence check in CI).
- **Depends on.** CORE-001, PLATFORM-006.

---

# 17. Documentation

### DOC-001 — English documentation set
- **Statement.** The repository shall ship a documentation set in English covering installation, first use, the working modes, the library, macros, lyrics, MIDI, plugins and the privacy model, and every page shall state the version it describes.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The documentation set contains the pages listed above; each page names the product version it describes.
  2. Every documented path through the interface exists in the implementation; a link and action check reports zero dead references.
  3. The documentation contains no statement contradicting a requirement of this document; the contradiction check is performed during the baseline review.
  4. The documentation is written in English and passes the language check of CORE-008.
- **Verification.** Integrationstest (documentation link check) plus manuelle Abnahme.
- **Depends on.** CORE-008.

### DOC-002 — Architecture decision records
- **Statement.** Every decision that shapes the architecture, the platform order, the licence, the dependency direction or the data model shall be recorded as an architecture decision record with its context, the considered alternatives, the decision and its consequences.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The repository contains an ADR directory with one record per decision of the kinds listed, and each record carries a status (proposed, accepted, superseded).
  2. Each record names the requirement identifiers that constrain or justify it.
  3. A superseded record names its successor.
  4. The ADR index lists every record with its title and status.
- **Verification.** manuelle Abnahme (document review).
- **Depends on.** DOC-001.

### DOC-003 — API documentation
- **Statement.** The public API of every crate shall be documented with rustdoc, including the contract, the error behaviour, the thread-safety expectation and, for the engine facade, the realtime-safety classification.
- **Priority.** Preset
- **Acceptance criteria.**
  1. `cargo doc` builds warning-free for the whole workspace.
  2. The documentation lint reports no public item without a doc comment.
  3. Every function of the audio facade is classified as realtime-safe or not, and the classification is verified by the allocation-trap test.
  4. The generated documentation is attached to each release.
- **Verification.** Integrationstest (rustdoc lint and documentation build).
- **Depends on.** CORE-007, QA-002.

### DOC-004 — Diagnostics and support information
- **Statement.** The application shall provide a diagnostic view showing the version, the platform, the audio backend, the effective audio configuration, the selected inference backend, the resolved data paths and the library counts, and shall export a diagnostic dump that contains no track paths and no audio data.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Every item listed is present in the diagnostic view and reflects the running configuration.
  2. The exported dump contains the listed items plus the recent log, and contains no absolute path to a track file and no audio content.
  3. The dump is written as a plain-text file the user can attach to a bug report.
  4. The dump export does not require a network connection.
- **Verification.** Integrationstest (dump content check) plus manuelle Abnahme.
- **Depends on.** PLATFORM-007, SEC-003.

### DOC-005 — Changelog and release notes
- **Statement.** The project shall keep a changelog in the Keep a Changelog format with one entry per user-visible change, grouped into Added, Changed, Fixed, Removed and Security, and shall publish it with each release.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The changelog contains an entry for every released version, with the version's release date.
  2. Every user-visible change in a release is represented by an entry; the release job checks that the version bump and the changelog entry occur together.
  3. The changelog is in English.
  4. The changelog is attached to the release artefact.
- **Verification.** Integrationstest (release checklist check) plus manuelle Abnahme.
- **Depends on.** CORE-008.

### DOC-006 — Contribution guide and third-party notices
- **Statement.** The repository shall ship a contribution guide describing the development workflow, the required tests, the code conventions and the requirement-identifier discipline, and a third-party notice file listing every bundled or redistributed third-party component with its licence.
- **Priority.** Preset
- **Acceptance criteria.**
  1. The contribution guide states that every change touching behaviour names the requirement identifiers it implements or changes.
  2. The third-party notice file lists every bundled component — including the model weights and any bundled native library — with its version and its licence.
  3. The licence check compares the dependency list and the notice file and reports zero unlisted components.
  4. Both documents are in English and pass the language check.
- **Verification.** Integrationstest (notice-file consistency check) plus manuelle Abnahme.
- **Depends on.** SEC-007, CORE-001.

---

# 18. Performance sampler

### SAMPLER-001 — Four pads with a persistent kit
- **Statement.** The application shall provide a performance sampler of four pads, each of which holds one short audio file with its gain, its loop and its choke, shall mix the pads into the master bus before the peak limiter, and shall restore the pads of the user when the application starts again.
- **Priority.** Preset
- **Acceptance criteria.**
  1. Four pads are available; a pad holds one audio file, a linear gain between 0 and 2, a loop switch and a choke switch.
  2. Loading a file into a pad and switching the gain, the loop or the choke write the kit of the user into the file `sampler_kit.json` of the configuration directory of the user.
  3. The file of the kit is written with the permissions of a private file (0600 on the platforms that have them), is replaced in one step so that a half written kit can never be read, and a symbolic link in its place is refused.
  4. After a restart the gain, the loop and the choke of every pad are the ones of the kit, and the file of a pad whose file is on the disk is decoded in the background while the window keeps drawing.
  5. A kit that is damaged is reported and never guessed: the pads start empty and the file of the user is not overwritten.
  6. A pad whose file is not on the disk any more is reported by name and file; the other pads of the kit are restored unchanged.
  7. The pads of the choke group take the sample away from each other: a pad that chokes stops the other choking pads before it is triggered.
  8. A pad that holds no file makes no sound: the studio says so instead of pretending that a pad was played.
- **Verification.** Integrationstest (kit round trip, file permissions, restore after a restart) plus manuelle Abnahme (choke group on a device).
- **Depends on.** AUDIO-001, SEC-004, UI-005.

---

# 19. Master mix recording

### RECORD-001 — Recording of the master mix
- **Statement.** The application shall record the master output of the engine into a WAV file of the user, on a button of the studio, and shall name the file of every recording after the moment of the recording.
- **Priority.** Preset
- **Acceptance criteria.**
  1. A button of the studio starts and stops the recording of the master mix; the signal behind the peak limiter is recorded, not the signal of a single deck.
  2. The recording is written into the recordings folder of the user — the music folder of the platform, or the data folder of the application when the machine has no music folder — and the folder appears when the first recording starts.
  3. The name of a recording carries the moment of the recording (`PhairDJ-Mix-YYYYMMDD-HHMMSS.wav`, the moment in UTC, so that the recordings of a set sort chronologically on every machine); a second recording in the same second does not overwrite the first one.
  4. The button shows the running time of the recording while it runs; the running time is counted from the frames the engine has captured, not from the clock of the interface.
  5. Stopping the recording names the file that was written and the duration of the recording in the notice of the studio; a capture that had to drop frames says so in the same notice.
  6. A running recording is closed before the audio streams are opened again, so that a change of the device never truncates the file of the user.
  7. A recording that cannot be started — no engine, no folder, a file that cannot be written — is reported as an error and no file is pretended.
- **Verification.** Integrationstest (a recording writes a readable WAV file, the timer of the button, the reopening of the streams) plus manuelle Abnahme (the mix of a set on a device).
- **Depends on.** AUDIO-008, SEC-004, UI-005.

---

# 20. Requirement lifecycle and change control

1. **Identification.** Every requirement has a permanent identifier of the form `AREA-NNN`. Identifiers are never reused; a withdrawn requirement keeps its identifier and is marked as withdrawn in the coverage table.
2. **Traceability.** The identifier is cited by the architecture documentation, the roadmap, the implementation and the acceptance record that proves it.
3. **Verification.** Each acceptance criterion is proven by exactly one of the verification methods named in the requirement, and the evidence is recorded in an acceptance record under `docs/acceptance/`.
4. **Status.** The status of a requirement is `accepted`, `pending` or `later`, maintained in `docs/acceptance/REQUIREMENT-COVERAGE.md`.
5. **Change.** A change of scope, threshold or priority is made by editing this document, incrementing the baseline version, and updating the coverage table in the same commit. A change that removes a requirement scope is recorded as a decision with a reason.
6. **Deviation.** An implementation that does not meet a threshold is reported as an accepted deviation in the acceptance record, naming the requirement, the measured value, the threshold and the planned remedy. A deviation is never recorded as a fulfilled criterion.

## 20.1 Requirement index

| Area | Count | Identifiers |
|---|---:|---|
| CORE | 8 | CORE-001 … CORE-008 |
| PLATFORM | 8 | PLATFORM-001 … PLATFORM-008 |
| AUDIO | 10 | AUDIO-001 … AUDIO-010 |
| DECK | 9 | DECK-001 … DECK-009 |
| LIB | 10 | LIB-001 … LIB-010 |
| BPM | 7 | BPM-001 … BPM-007 |
| STEM | 8 | STEM-001 … STEM-008 |
| MIXER | 11 | MIXER-001 … MIXER-011 |
| MACRO | 8 | MACRO-001 … MACRO-008 |
| LYR | 7 | LYR-001 … LYR-007 |
| MIDI | 8 | MIDI-001 … MIDI-008 |
| PLUG | 8 | PLUG-001 … PLUG-008 |
| UI | 8 | UI-001 … UI-008 |
| PERF | 9 | PERF-001 … PERF-009 |
| QA | 7 | QA-001 … QA-007 |
| SEC | 7 | SEC-001 … SEC-007 |
| DOC | 6 | DOC-001 … DOC-006 |
| SAMPLER | 1 | SAMPLER-001 … SAMPLER-001 |
| RECORD | 1 | RECORD-001 … RECORD-001 |
| **Total** | **141** | |




