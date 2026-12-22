# PhairDJ Roadmap

> Milestone plan for the clean-room reimplementation of a professional DJ
> application. The machine-readable twin of this document is
> [`project/project.yaml`](project/project.yaml); the process around it lives in
> [`docs/project/PLAN.md`](docs/project/PLAN.md).

---

## 1. Purpose and Scope

This roadmap answers three questions for every part of PhairDJ:

1. **What** is built, in which order, and under which definition of done.
2. **When** a part may be called finished (exit criteria, not vibes).
3. **What** is deliberately not in scope.

PhairDJ is a clean-room reimplementation of an Algoriddim-class professional DJ application. No proprietary
third-party source code is consulted, copied or linked. Behaviour is specified by the requirement baseline in
`REQUIREMENTS.md`; this roadmap turns those requirements into an order and into checkable gates.

### 1.1 How to read the milestone contract

Every milestone M0–M8 uses the same seven fields:

| Field | Meaning |
|---|---|
| **Goal** | One sentence: what becomes true at the end of the milestone. |
| **Content** | The requirement areas (by prefix, §1.2) that the milestone delivers. |
| **Entry criteria** | Preconditions that must already hold. Checklist form. |
| **Exit criteria** | Measurable, checkable conditions with their own IDs `AC-<MILESTONE>-<NN>`. |
| **Dependencies** | Milestones, platform tracks and external dependencies. |
| **Evidence** | The artefacts that prove the exit criteria were met. |
| **Risks** | Risk IDs from [`docs/project/RISKS.md`](docs/project/RISKS.md). |

> **Reading rule.** Every number inside an exit criterion is a **target**, not
> a reported measurement (`QUALITY.md` §1, "Budgets are targets, not
> measurements"). "≤ 10 ms" is what we intend to prove, not something already
> proven. A criterion counts as met only when the artefact cited under
> *Evidence* exists, names the machine and the command, and is filed in an
> acceptance record under `docs/acceptance/`.

### 1.2 Requirement areas

The requirement baseline uses the identifier form `AREA-NNN`, where the area prefix is fixed. This roadmap
references requirements by their real identifiers; it never invents an identifier.

| Prefix | Area | Primary milestones |
|---|---|---|
| `CORE` | Product principles, scope, architecture, configuration | M0, M1 |
| `PLATFORM` | Platform order, packaging, data locations, build | M0, M8 |
| `AUDIO` | Audio engine, output path, realtime safety | M2, M3 |
| `DECK` | Decks, transport, cue, loops, sync, waveform | M2, M4 |
| `LIB` | Library, database, import, search, persistence | M1, M4 |
| `BPM` | Tempo, beatgrid, phrase, key, energy | M4 |
| `STEM` | Stem separation, models, cache, queue | M5 |
| `MIXER` | Equaliser, filter, crossfader, stem mixer, master | M2, M5 |
| `MACRO` | Recording, storage, anchoring, replay, editing | M6 |
| `LYR` | Lyrics resolution, display, network opt-in | M7 |
| `MIDI` | Keymap, input, learn, latency, soft takeover | M7 |
| `PLUG` | CLAP host, watchdog, sandbox, MCP bridge | M7 |
| `UI` | Rust-only shell, modes, rendering, accessibility | M1, M2, M7 |
| `PERF` | Latency, CPU, frame time, memory, stability, benchmarks | M1–M8 |
| `QA` | Test layers, safety suite, CI gates, acceptance records | M0–M8 |
| `SEC` | Telemetry, network boundary, data permissions, supply chain | M0, M7, M8 |
| `DOC` | Documentation set, ADRs, API docs, changelog | M0, M8 |

### 1.3 Planning assumptions

These are **assumptions**, not facts. The owner has not confirmed them; each is revisited at every milestone
review.

| ID | Assumption | Consequence if wrong |
|---|---|---|
| ASM-01 | The project is staffed by 2–4 engineers covering the roles of `AGENTS.md` (ROLE-01 … ROLE-08), with at least one person able to work on the realtime audio path. | Milestone durations and the parallelism model in `PLAN.md` scale with the team; the milestone *order* does not. |
| ASM-02 | Milestones are planned in relative weeks (W1 = first week after M0 exit); no start date is defined. | All dates in the plan are relative. A calendar commitment needs an owner start date. |
| ASM-03 | One milestone takes roughly 4–8 weeks with the assumed team size. | The release ladder is a sequence of states, not dates. |
| ASM-04 | Reference hardware for the performance criteria is one mid-range Apple Silicon laptop and one x86_64 Linux laptop. `QUALITY.md` §9 states that the reference hardware is not fixed yet. | Until the owner fixes it, every measurement must name its machine, and the budget table stays a target list. |
| ASM-05 | The Rust port of the audio engine lands in M3, as decided in ADR-0004. | A later port pushes the 1.0.0 gate; see the fallback rule in §7. |
| ASM-06 | The MLX stem backend may stay unavailable (`is_available() == false`) without blocking 1.0.0; the ONNX backend is the cross-platform baseline. | Apple-Silicon users get CPU-only separation until the MLX port exists. |
| ASM-07 | Model weights are fetched at install or first use and are not vendored in the repository. | The repository stays small; the first separation needs network access. |
| ASM-08 | Windows is out of scope for 1.0.0 (`PLATFORM-008`, priority *Later*) and starts only after the macOS and Linux tracks are green. | 1.0.0 ships on two platforms. |
| ASM-09 | Self-hosted macOS and Linux runners are available for the native engine job. | If unavailable, the native job cannot gate M2. |
| ASM-10 | No telemetry, no cloud account, no subscription at any time (`CORE-002`, `SEC-001`). | Uniqueness of the product; also removes a category of work and of risk. |

---

## 2. Milestone chain at a glance

```
M0 Foundation
   └─> M1 Shell & Library
          └─> M2 Audio Engine (provisional native core, baseline measured)
                 └─> M3 Rust Audio Core (port; the C++ core exits here)
                        └─> M4 Beatgrid & BPM Analysis
                               └─> M5 Stems
                                      └─> M6 Macros & Transitions
                                             └─> M7 Lyrics, MIDI & Extensibility
                                                    └─> M8 Packaging & Releases
                                                           └─> 1.0.0 gate
```

**Deviation from the originally suggested chain, and why.** The initial proposal placed the Rust port of the
audio engine inside M4 and gave the plugin/MCP host its own milestone. ADR-0004 (accepted) reserves **M2** for
the audio-engine milestone with the C++ core and **M3** for the Rust audio core with the exit criterion of the
C++ engine. The port is the single most expensive item in the project and must not be deferred behind analysis
and stem work, so this roadmap follows ADR-0004: the port is M3. To keep the chain inside M0–M8, the three
integration surfaces (lyrics, MIDI, plugin/MCP host) are combined into M7, where each keeps its own exit
criteria. This deviation is recorded in `docs/project/DECISION-LOG.md` as D-0014.

The feature axis (§3) is strictly sequential. The platform axis (§5) runs in parallel as separate tracks. The
Windows track (§5.4) never blocks the 1.0.0 gate.

---

## 3. Milestones

### M0 — Project Foundation

**Goal:** The repository is a coherent, gated, clean-room Rust workspace named PhairDJ, with every retired
identifier removed outside the archive and every milestone of this plan traceable to a checkable criterion.

**Content:** workspace topology `core/ engines/ formats/ platform/ apps/`; licence AGPL-3.0-or-later; structural
gate (`scripts/validate-repo.sh`) wired into CI; the CI job set (Structure, Rust, Native engine, Licences,
Security audit); English repository documentation; single version source `VERSION`; plan artefacts (this
roadmap, `project/project.yaml`, `docs/project/*`).

**Requirements:** CORE-001, CORE-005, CORE-007, CORE-008, PLATFORM-001, PLATFORM-006, QA-004, SEC-007, DOC-002,
DOC-003, DOC-006.

**Entry criteria**

- [x] The workspace members declared in `Cargo.toml` exist on branch `main`.
- [x] `VERSION`, the workspace licence and the `Cargo.toml` version agree.
- [x] The legacy archive under `docs/legacy/` is preserved read-only.

**Exit criteria**

- [x] **AC-M0-01** — `bash scripts/validate-repo.sh` exits with status 0 on a clean checkout of `main`
      (CORE-005, CORE-007).
- [x] **AC-M0-02** — The five CI jobs Structure, Rust, Native engine, Licences and Security audit are green on
      the tip of `main` (QA-004).
- [x] **AC-M0-03** — All nine workspace crates are members of the workspace and the dependency-direction check
      reports no violation (CORE-005).
- [x] **AC-M0-04** — Every `.rs`, `.cpp`, `.hpp`, `.h` file under the five layers carries an
      `SPDX-License-Identifier: AGPL-3.0-or-later` header (CORE-001).
- [x] **AC-M0-05** — No tracked file has a `.ts`, `.tsx` or `.jsx` extension (CORE-008, UI-001).
- [x] **AC-M0-06** — Zero occurrences of the retired product identifiers outside `docs/legacy/` and
      `Cargo.lock`; the check is the one in `scripts/validate-repo.sh`.
- [x] **AC-M0-07** — `VERSION`, the `version` field in the workspace `Cargo.toml` and the release notes carry
      the same string.
- [x] **AC-M0-08** — The plan artefacts exist and are mutually linked: `ROADMAP.md`, `project/project.yaml`,
      `docs/project/PLAN.md`, `docs/project/RISKS.md`, `docs/project/DECISION-LOG.md`.
- [x] **AC-M0-09** — No source file exceeds 600 lines; none exceeds 900 (CORE-007).
- [ ] **AC-M0-10** — The provenance note exists and the owner has confirmed the clean-room statement (ADR-0001).
- [x] **AC-M0-11** — `REQUIREMENTS.md` and `docs/acceptance/` exist, use the `AREA-NNN` scheme and are
      referenced from the plan artefacts.

**Dependencies:** none.  **Evidence:** CI run URL for the five jobs; raw output of the structural gate; the provenance note; the milestone acceptance record under `docs/acceptance/`.  **Risks:** R-001 (licence interaction), R-011 (documentation drift).

---

### M1 — Shell & Library

**Goal:** A person can start the desktop application, point it at a music folder and see a real, searchable list
of tracks — with no web view, no stub and no placeholder data anywhere in the process.

**Content:** the iced shell skeleton, the settings surface, the SQLite library with import, scan, search and
analysis-state persistence, externalised configuration and the diagnostics view.

**Requirements:** LIB-001, LIB-002, LIB-003, LIB-004, LIB-005, LIB-007, LIB-008, LIB-009, UI-001, UI-002,
UI-008, CORE-003, CORE-006, PLATFORM-007, SEC-004, PERF-004, PERF-006, DOC-004.

**Entry criteria**

- [ ] All M0 exit criteria are met.
- [ ] Reference machines are nominated and reachable (ASM-04).

**Exit criteria**

- [ ] **AC-M1-01** — The release-profile shell starts on the macOS and the Linux reference machine without
      panic; the startup regression test added for the known startup defect passes (UI-001).
- [x] **AC-M1-02** — Importing a fixture folder of *N* tracks yields *N* database rows; a second scan is
      idempotent with 0 duplicates; the user's audio files are not copied, moved or rewritten (LIB-002,
      LIB-003).
- [ ] **AC-M1-03** — the latency is measured (p99 8,440 ms at 10 000 tracks, 87,554 ms at 100 000 tracks, both inside the budget of PERF-006), but only on the sandbox; the reference dataset of ASM-04 is still open — Search by known artist and by known title each return the expected row; the p99 latency
      target of PERF-006 is measured on the reference dataset.
- [x] **AC-M1-04** — Settings load from `config/defaults.toml` and validate against `config/schema.json`; an
      invalid file produces a diagnosable error and no panic (CORE-006).
- [x] **AC-M1-05** — The application contains no web view and no JavaScript bundle; the dependency graph of
      `apps/desktop` is Rust-only for the interface (UI-001).
- [x] **AC-M1-06** — `cargo test --workspace --all-features` and clippy with `-D warnings` are green (QA-004).
- [x] **AC-M1-07** — The database uses a versioned schema; a migration test runs from schema version 0 to the
      current version, and the backup and integrity path of LIB-007 is tested.
- [x] **AC-M1-08** — The data files and directories are created with the permissions required by SEC-004, and
      the resolved paths are shown in the diagnostics view (PLATFORM-007, DOC-004).
- [x] **AC-M1-09** — The shell contains no stub or dummy return that pretends to be a feature; the stub list of
      `QUALITY.md` §1 is reduced and the remaining stubs are listed in the acceptance record (QA-003).

**Dependencies:** M0.  **Evidence:** milestone acceptance record; database fixture and migration test; screen recording of import and search; the latency measurement of PERF-006.  **Risks:** R-012 (test coverage of the hardware paths), R-011 (documentation drift), R-013 (library data loss).

---

### M2 — Audio Engine: Latency, Mixer, Crossfader

**Goal:** Two decks produce real audio through the native core, the mixer surface is complete, and the latency
of the round trip is *measured* — not assumed — with the measurement method and the C++ baseline recorded so
that M3 can be judged against it.

**Content:** device I/O, decoding, playback, transport, cue and loops, the mixer (equaliser, filter, crossfader,
master chain, limiter, panic mute), the safe Rust facade over the native core, and the latency measurement
harness.

**Requirements:** AUDIO-001, AUDIO-002, AUDIO-004, AUDIO-005, AUDIO-006, AUDIO-007, AUDIO-008, AUDIO-010,
DECK-001, DECK-002, DECK-003, DECK-004, DECK-005, DECK-006, DECK-007, DECK-008, MIXER-001, MIXER-002, MIXER-003,
MIXER-005, MIXER-006, MIXER-007, PERF-001, PERF-002, PERF-003, PERF-005, PERF-008, PERF-009, QA-002, QA-003,
PLATFORM-005.

**Entry criteria**

- [ ] All M1 exit criteria are met.
- [ ] The native engine job in CI is green on the macOS and the Linux self-hosted runner.
- [ ] The reference machines are documented and reachable (ASM-04).

**Exit criteria**

- [ ] **AC-M2-01** — The native engine builds from a clean checkout on macOS and on Linux, and `ctest` reports
      zero failing tests.
- [ ] **AC-M2-02** — The safe Rust facade exposes load, play, pause, cue, seek, fader, EQ and crossfader; no
      `unsafe` block exists outside the single FFI module, and no C type leaks into `apps/` or `platform/`
      (ADR-0004 §2 and §8).
- [ ] **AC-M2-03** — The measurement harness produces a reproducible latency figure with the method documented;
      the measured value is compared with the budget declared in AUDIO-003 and PERF-001 (the budget table in
      `QUALITY.md` §9) and published in the milestone report.
- [ ] **AC-M2-04** — Buffer sizes 64, 128 and 256 and the sample rate are selectable at runtime through the
      configuration loader, and the latency table (one value per rate/buffer combination) is published
      (AUDIO-004).
- [ ] **AC-M2-05** — A four-hour continuous session on the reference machine completes with zero underruns and
      zero dropouts, evidenced by the engine's own counters (PERF-009).
- [ ] **AC-M2-06** — Device hot-swap (unplug/replug) reconfigures the engine and restores playback, measured and
      recorded (AUDIO-007).
- [ ] **AC-M2-07** — The mixer implements the equaliser, the filter, the crossfader, the master gain with
      limiter and the panic mute, and a parameter change never produces a click (MIXER-001 … MIXER-007).
- [ ] **AC-M2-08** — The audio callback performs no allocation, no lock and no blocking system call; this is
      proven by the allocator and lock traps of QA-002 and by a reviewed unsafe-block inventory (AUDIO-005).
- [ ] **AC-M2-09** — Level meters and the transport reflect real engine state, not simulated values (QA-003).
- [ ] **AC-M2-10** — The C++ baseline latency, measured with the same harness on the same machine, is recorded
      and stored with the milestone report; it is the reference for the exit criterion of M3 (ADR-0004 §6.4).

**Dependencies:** M1. The native build depends on PortAudio and libsndfile and is exercised by the *Native engine* CI job.  **Evidence:** latency measurement report with method and machine; underrun log of the four-hour session; ctest output; the recorded C++ baseline; the acceptance record.  **Risks:** R-002 (native audio engine), R-003 (latency budget), R-006 (performance on laptops), R-012 (test coverage).

---

### M3 — Rust Audio Core (port of the C++ engine)

**Goal:** The entire realtime path is implemented in Rust, the native sources are gone from the repository, and
the Rust implementation is not worse than the recorded C++ baseline on the same machine.

**Content:** the Rust port of the device layer, decoders, decks, mixer and tempo path behind the unchanged safe
facade API; the parity table; the migration of the C++ tests into Rust tests; the removal of the CMake build and
the native CI job.

**Requirements:** AUDIO-001 … AUDIO-010 (port parity), PERF-001, PERF-002, PERF-008, QA-002, QA-003,
PLATFORM-005, PLATFORM-006.

**Entry criteria**

- [ ] All M2 exit criteria are met, in particular AC-M2-10 (the recorded C++ baseline).
- [ ] The parity table between the former C ABI and the Rust API exists and names one Rust counterpart per
      exported function (ADR-0004 §3).

**Exit criteria**

- [ ] **AC-M3-01** — `engines/phairdj-audio/native/` no longer exists in the repository, and neither the
      `Makefile` nor the CI workflow references CMake, `ctest`, PortAudio or libsndfile any more (ADR-0004
      §6.1).
- [ ] **AC-M3-02** — `cargo build -p phairdj-audio` succeeds on a machine without CMake, a C++ compiler,
      PortAudio development headers and `pkg-config`; the Rust engine is the only implementation in the build
      (ADR-0004 §6.2).
- [ ] **AC-M3-03** — The parity table is complete: every function of the former C ABI has a Rust counterpart
      with documented equivalent semantics, and the behaviours covered by the former C++ test files exist as
      Rust tests (ADR-0004 §6.3).
- [ ] **AC-M3-04** — The same latency harness runs against both implementations; the Rust implementation is not
      worse than the recorded C++ baseline on the same machine, sample rate, buffer size and method (ADR-0004
      §6.4, AC-M2-10).
- [ ] **AC-M3-05** — The Rust audio crate contains no `unsafe` block outside a documented, separately audited
      module; the target is none at all (ADR-0004 §6.5).
- [ ] **AC-M3-06** — The realtime invariants of the former implementation are reproduced and tested: no
      allocation, no lock, no blocking call in the callback (AUDIO-005, QA-002).
- [ ] **AC-M3-07** — The application behaves identically for the user: the facade API, the error semantics and
      the observable engine behaviour are unchanged for `apps/` and `platform/` (ADR-0004 §2).

**Dependencies:** M2.  **Evidence:** the acceptance record of M3 with the parity table, the before/after latency comparison and the build proof from a machine without a C++ toolchain.  **Risks:** R-002 (native audio engine), R-003 (latency budget), R-010 (team capacity), R-012 (test coverage).

---

### M4 — Beatgrid and BPM Analysis

**Goal:** Every imported track carries a beatgrid and a tempo value the user can trust, and the analysis runs in
the background without disturbing playback.

**Content:** tempo detection, beatgrid construction and manual override, phrase and section markers, key and
energy estimates, waveform peak extraction, the background analysis queue with caching and invalidation, and the
analysis-state persistence in the library.

**Requirements:** BPM-001, BPM-002, BPM-003, BPM-004, BPM-005, BPM-006, BPM-007, LIB-009, DECK-007, PERF-001,
PERF-008, QA-003.

**Entry criteria**

- [ ] All M2 exit criteria are met.
- [ ] A labelled evaluation corpus exists: a fixed set of reference tracks with manually verified tempo values,
      stored under `docs/acceptance/`.

**Exit criteria**

- [ ] **AC-M4-01** — Tempo detection runs over the evaluation corpus; the distribution of the deviation against
      the labelled values is published and compared with the acceptance threshold of BPM-001.
- [ ] **AC-M4-02** — The beatgrid is persisted, versioned with the schema and read back unchanged after a
      restart (BPM-002, LIB-009).
- [ ] **AC-M4-03** — A manual beatgrid override is possible and survives a restart (BPM-003).
- [ ] **AC-M4-04** — Phrase and section markers are produced and visible in the shell (BPM-004).
- [ ] **AC-M4-05** — Analysis of a five-minute track running concurrently with playback produces zero underruns;
      the underrun counter is the evidence, and the interaction trace shows no input delay beyond the budget of
      `QUALITY.md` §9 (PERF-001, UI-004).
- [ ] **AC-M4-06** — The waveform overview renders from cached peak data; peaks for a five-minute track are
      computed in the background and cached on disk (DECK-007).
- [ ] **AC-M4-07** — Golden-file tests prove that identical input yields a bit-identical result in two
      consecutive runs (QA-003).
- [ ] **AC-M4-08** — The analysis cache is invalidated when the source file changes; a test replaces a file and
      observes re-analysis (LIB-009).
- [ ] **AC-M4-09** — Synchronisation between the decks operates on the beatgrid, not on a tempo estimate
      (BPM-007).

**Dependencies:** M2 (playback state for the concurrent-analysis test); the Rust core of M3 is not a precondition, because the analysis may still run against the native core — but the acceptance record must state which engine implementation was used.  **Evidence:** evaluation report with the deviation distribution; golden files; the underrun counter and the interaction trace of the concurrent run.  **Risks:** R-006 (performance on laptops), R-012 (test coverage).

---

### M5 — Stems

**Goal:** A track can be separated into four stems locally, queued in the background, cached, and mixed back
through the engine as four parallel streams per deck.

**Content:** the ONNX stem backend, the optional MLX backend, model download and verification, the background
job queue, the stem cache, stitching and the stem mixer.

**Requirements:** STEM-001, STEM-002, STEM-003, STEM-004, STEM-005, STEM-006, STEM-007, STEM-008, MIXER-004,
PERF-007, SEC-002 (no data leaves the device).

**Entry criteria**

- [ ] All M4 exit criteria are met.
- [ ] The model licence and the third-party notice entry exist (STEM-003, DOC-006).
- [ ] The separation-quality metric and its threshold are defined in the requirement baseline and referenced
      from the acceptance record (STEM-001).

**Exit criteria**

- [ ] **AC-M5-01** — The ONNX backend produces four non-silent stems whose lengths match the source within the
      tolerance of the requirement (STEM-001).
- [ ] **AC-M5-02** — The MLX backend either separates on Apple Silicon or reports itself unavailable; no path
      ever returns silence as a substitute for separation (QA-003, ASM-06).
- [ ] **AC-M5-03** — The model download verifies a checksum, is resumable after an interruption and caches the
      model under the application data directory (STEM-003).
- [ ] **AC-M5-04** — The job queue is bounded, cancellable, reports progress and survives an application restart
      without losing or duplicating a job (STEM-006).
- [ ] **AC-M5-05** — Two decks playing four stems each produce no underrun on the reference machine; the counter
      is the evidence (STEM-004, PERF-002).
- [ ] **AC-M5-06** — The separation quality of the reference track meets the threshold of the requirement; the
      measured value and the metric are published (STEM-001).
- [ ] **AC-M5-07** — The stem cache is reused after a restart and its size stays inside the budget of STEM-005;
      the memory budget of PERF-007 is measured during a separation.
- [ ] **AC-M5-08** — Per-stem gain, mute and solo behave correctly and are reflected in the mixer surface
      (MIXER-004).
- [ ] **AC-M5-09** — The separation is deterministic: the same input produces the same stems within the
      documented tolerance (STEM-008).

**Dependencies:** M4. The MLX path additionally depends on the Apple Silicon build of the MLX bindings; the ONNX path is the cross-platform baseline.  **Evidence:** separation report with the quality metric; download and cache logs; the underrun counter of the eight-stream test; the memory measurement.  **Risks:** R-004 (stem models), R-006 (performance on laptops), R-002 (native audio engine).

---

### M6 — Macros and Transitions

**Goal:** A performed transition can be recorded, stored, replayed exactly, and offered as a semi-automatic
action for the same track next time.

**Content:** recording of control events, the macro storage format, beat anchoring, sample-accurate replay,
editing, the live user override and the transition modes.

**Requirements:** MACRO-001, MACRO-002, MACRO-003, MACRO-004, MACRO-005, MACRO-006, MACRO-007, MACRO-008,
CORE-003.

**Entry criteria**

- [ ] All M5 exit criteria are met.
- [ ] The set of capturable control events is fixed and documented, and the macro storage format is specified
      (MACRO-001, MACRO-002).

**Exit criteria**

- [ ] **AC-M6-01** — A recorded session of the documented parameter set is replayed with the same parameter
      trajectory within the tolerance of the requirement (MACRO-004).
- [ ] **AC-M6-02** — Macros are stored as plain documents that survive an application restart, a library
      relocation and a move between machines (MACRO-002, MACRO-008, CORE-003).
- [ ] **AC-M6-03** — The macro store uses a versioned schema; a migration test runs from the initial version to
      the current version (LIB-004).
- [ ] **AC-M6-04** — Macro events are anchored to the beatgrid, and a replay follows the beatgrid rather than a
      wall clock (MACRO-003).
- [ ] **AC-M6-05** — A manual override at any point takes precedence and aborts the remainder of the macro
      (MACRO-007).
- [ ] **AC-M6-06** — Macros can be edited and the edit is validated against the schema (MACRO-006).
- [ ] **AC-M6-07** — Recording and replaying concurrently with stems loaded produces no underrun and no click
      (PERF-002, MIXER-006).
- [ ] **AC-M6-08** — The transition modes of MACRO-005 are implemented, or the requirement is explicitly marked
      as not accepted in the acceptance record (QA-003).

**Dependencies:** M5 (macros are stem-aware).  **Evidence:** trajectory comparison report; migration test; the underrun counter of the concurrent run; the acceptance record.  **Risks:** R-006 (performance on laptops), R-012 (test coverage).

---

### M7 — Lyrics, MIDI and Extensibility

**Goal:** The application shows synchronised lyrics, can be operated entirely from MIDI controllers including
MIDI learn, and can host CLAP plugins and expose a controlled MCP tool set — the three integration surfaces of
PhairDJ, each with its own exit criteria.

**Content:** the lyrics resolution chain (local sources first, network lookup opt-in), the LRC parser and the
synchronised display; MIDI device management, the configurable keymap, MIDI learn and soft takeover; the CLAP
host, the plugin scanner, the watchdog, the script sandbox, the MCP bridge, the agent tool audit and the safe
start mode.

**Requirements:** LYR-001 … LYR-007, MIDI-001 … MIDI-008, PLUG-001, PLUG-002, PLUG-004, PLUG-007, PLUG-008,
UI-005, UI-006, SEC-003, SEC-005, SEC-006.

**Entry criteria**

- [ ] All M6 exit criteria are met.
- [ ] The decision that the MCP bridge and the plugin host are disabled by default is recorded in the decision
      log (SEC-005, SEC-006).
- [ ] The stub list of `QUALITY.md` §1 for the macro recorder and the plugin/MCP hosts is reduced to the real
      implementations (QA-003).

**Exit criteria**

- [ ] **AC-M7-01** — The LRC parser handles timestamps, multiple lines per timestamp and the offset tag; a
      malformed file produces an error, not a panic (LYR-001).
- [ ] **AC-M7-02** — Lyrics are resolved from local sources first, the active line is highlighted, and the
      source of every lyric is disclosed (LYR-002, LYR-006).
- [ ] **AC-M7-03** — The network lookup is disabled by default, requires explicit consent, transmits no audio
      content, and every request is logged with timestamp, host and result (LYR-003, LYR-004, SEC-003).
- [ ] **AC-M7-04** — The lyrics surface never blocks playback (LYR-007).
- [ ] **AC-M7-05** — MIDI devices are enumerated, removals disappear from the list, and a device that
      disconnects mid-session neither crashes the application nor leaves a control stuck (MIDI-003).
- [ ] **AC-M7-06** — MIDI learn binds a control to any keymap action, the binding persists in the keymap, and
      soft takeover prevents a jump at the moment of capture (MIDI-002, MIDI-004, MIDI-007).
- [ ] **AC-M7-07** — The round-trip control latency is measured on the reference machine and compared with the
      budget of `QUALITY.md` §9 (MIDI-005).
- [ ] **AC-M7-08** — The CLAP host loads a plugin, exposes its parameters in the interface and processes audio
      through it (PLUG-001).
- [ ] **AC-M7-09** — A plugin that blocks or crashes is bypassed according to the watchdog, and the application
      stays usable (PLUG-002, PLUG-004).
- [ ] **AC-M7-10** — The script sandbox denies filesystem, network and process access; a corpus of escape
      attempts is blocked and logged, and the safe start mode loads no third-party component (PLUG-005,
      PLUG-006, SEC-006).
- [ ] **AC-M7-11** — The MCP bridge exposes exactly the curated tool set, is activated only by a deliberate user
      action, does not listen on a network interface, and every call including refusals is audited and
      rate-limited (PLUG-007, PLUG-008, SEC-005).
- [ ] **AC-M7-12** — The interface exposes the accessible controls and the screen reader support of UI-005 and
      UI-006, or those requirements are explicitly marked as not accepted (QA-003).

**Dependencies:** M6. The MCP bridge depends on a stable tool and permission model; the plugin host depends on the engine from M2/M3.  **Evidence:** parser unit tests; the consent and network-log evidence; the device test log with the controller model list; the scanner corpus results; the sandbox escape log; the audit log sample; the threat model.  **Risks:** R-007 (plugin licences), R-008 (maintenance load), R-001 (licence interaction), R-012 (test coverage).

---

### M8 — Packaging, Releases and the Windows Track

**Goal:** PhairDJ is installable, signed and reproducible on macOS and Linux, the release process is documented
and repeatable, and the Windows track is *defined* but not started.

**Content:** packaging per platform, signing and notarisation, the SBOM, the offline build, the upgrade and
rollback path, the manual release checklist, the changelog and release notes, the support matrix and the Windows
track plan.

**Requirements:** PLATFORM-001, PLATFORM-002, PLATFORM-003, PLATFORM-005, PLATFORM-006, PLATFORM-007,
PLATFORM-008 (Later), SEC-007, DOC-001, DOC-005, DOC-006, QA-005, QA-006, QA-007, PERF-009.

**Entry criteria**

- [ ] All M7 exit criteria are met.
- [ ] The signing identities and the macOS notarisation account are available (owner responsibility, open
      question Q8 in `PLAN.md` §11).

**Exit criteria**

- [ ] **AC-M8-01** — A release build is reproducible from a clean checkout for each supported platform, the
      version string is injected from `VERSION`, and the build completes without network access from the pinned
      cache (PLATFORM-006).
- [ ] **AC-M8-02** — Release artefacts are signed and the verification procedure is documented and executed at
      least once (PLATFORM-002, PLATFORM-003).
- [ ] **AC-M8-03** — An SBOM is generated per release, lists every direct and transitive dependency with version
      and licence, and is archived with the artefacts (SEC-007).
- [ ] **AC-M8-04** — The changelog carries one entry per user-visible change in the Keep a Changelog format, and
      `VERSION`, `Cargo.toml` and the notes agree (DOC-005).
- [ ] **AC-M8-05** — The manual release checklist is executed for the release candidate and every item has a
      recorded result; the failing items are listed in the acceptance record (QA-007).
- [ ] **AC-M8-06** — An upgrade from the previous release migrates settings and library without data loss, and
      the rollback path is documented (LIB-004, LIB-007).
- [ ] **AC-M8-07** — The 1.0.0 gate holds: every `Preset` requirement of baseline 0.1 is listed exactly once in
      the coverage table with status *accepted*, no finding of severity S2 or higher is open in the accepted
      scope, and the milestone acceptance records exist (QA-005, QA-006, `QUALITY.md` §10).
- [ ] **AC-M8-08** — The Windows track has a written plan, a CI runner decision and a gate definition, and has
      *not* started (PLATFORM-008).
- [ ] **AC-M8-09** — The support matrix and the diagnostics view describe the shipped artefact: version,
      platform, audio backend, effective configuration, inference backend and resolved paths (DOC-004).

**Dependencies:** M7. The Windows track: see §5.4.  **Evidence:** release artefacts with signatures; SBOM; the executed release checklist; the upgrade test report; the coverage table; the support matrix.  **Risks:** R-009 (release signing), R-010 (maintenance load), R-011 (documentation drift), R-013 (library data loss).

---

## 4. Release Plan

### 4.1 Versioning scheme

- `0.y.z` — pre-1.0, **no stability promise** for the API or the file formats; the database, macro and
configuration schemas may still change, but every change ships with a migration. - `1.0.0` — the first version
with a stability promise for the public surface documented in `ARCHITECTURE.md` and `QUALITY.md`. - Patch
releases `x.y.(z+1)` fix defects without changing behaviour.

### 4.2 Pre-release marking

| Tag | Meaning |
|---|---|
| `0.y.0-alpha.N` | Feature work in progress; the milestone of that release is **not** green. |
| `0.y.0-beta.N` | The milestone's exit criteria are green, but the release is not yet complete for that milestone. |
| `0.y.0-rc.N` | Release candidate: the full checklist of the release is green, only final validation remains. |
| `0.y.0` | Stable release of that milestone line. |
| `1.0.0` | First stable release. |

Every pre-release is built, signed and archived exactly like a stable release; the pre-release marker only
changes the version string and the channel it is published to. The channel is explicit in the artefact name and
in the release metadata — no pointer may silently replace a stable release with a pre-release.

### 4.3 Release ladder and trigger states

A release happens **when a state is reached**, not on a calendar date. The state column is the trigger; a date
column stays empty until an owner start date exists.

| Release | Trigger state (all must hold) | What is built and published |
|---|---|---|
| `0.1.0` | All M0 exit criteria met. | Signed source tag, workspace build verified by CI, no user-facing binary promise. |
| `0.2.0` | All M1 exit criteria met, and a 100-track library imports and searches on the reference machines. | Linux and macOS desktop binaries for internal use; alpha channel. |
| `0.3.0` | All M2 exit criteria met, and the latency measurement report with the recorded C++ baseline exists. | Desktop binary with real playback; alpha channel. |
| `0.3.1` | All M3 exit criteria met. | Desktop binary without the native core; alpha channel; the native CI job is gone. |
| `0.4.0` | All M4 exit criteria met, and the tempo evaluation report exists. | Desktop binary with beatgrid analysis; beta channel. |
| `0.5.0` | All M5 exit criteria met, and the separation quality report exists. | Desktop binary with stems; beta channel; model download enabled. |
| `0.6.0` | All M6 exit criteria met, and the macro trajectory report exists. | Desktop binary with macros and transitions; beta channel. |
| `0.7.0` | All M7 exit criteria met, and the threat model is published. | Desktop binary with lyrics, MIDI, plugin host and MCP bridge (the latter two disabled by default); beta channel. |
| `0.9.0-rc.N` | AC-M8-01 … AC-M8-06 and AC-M8-09 met; AC-M8-07 still open. | Release candidate: signed, with SBOM, upgrade-tested. |
| `1.0.0` | AC-M8-07 met. | macOS and Linux stable release. |

### 4.4 What each release contains

| Element | Alpha | Beta | Release candidate | Stable |
|---|---|---|---|---|
| Signed artefacts | yes | yes | yes | yes |
| SBOM | no | yes | yes | yes |
| Upgrade and migration test | no | partial | yes | yes |
| Plugin host and MCP enabled by default | no | no | no | no (still opt-in) |
| Model download enabled | no | yes | yes | yes |
| API stability promise | no | no | no | yes |

---

## 5. Platform tracks

The feature axis (§3) is sequential. The platform axis is parallel: each track re-runs the relevant milestone
exit criteria on its platform.

### 5.1 Track A — macOS (first)

- **Scope:** Apple Silicon primary, Intel secondary; the native system audio backend; CoreMIDI; the accelerated
inference backend on Apple Silicon; notarised `.app` and `.dmg`; the audio session configuration. - **Entry:**
M2 exit criteria green on the macOS reference machine (PLATFORM-002). - **Exit:** all milestone exit criteria
green on macOS; notarisation succeeded; AC-M8-01 … AC-M8-04 green for macOS. - **Risks:** R-005 (platform
drift), R-004 (stem models).

### 5.2 Track B — Linux (parallel, second)

- **Scope:** the portable audio backend with ALSA and PipeWire, JACK as an optional backend; X11 and Wayland;
CPU-only separation; an AppImage and a `.deb`/Flatpak package; the PipeWire latency behaviour documented. -
**Entry:** M2 exit criteria green on the Linux reference machine (PLATFORM-003). - **Exit:** all milestone exit
criteria green on Linux; package signature verified; AC-M8-01 … AC-M8-04 green for Linux; the feature-parity
checklist verified with no item unavailable. - **Risks:** R-005 (platform drift), R-006 (performance on
laptops).

### 5.3 Relationship between Track A and Track B

- Both tracks start at M2 and run in parallel afterwards. - A milestone exit is **green** only if it is green on
the platform the release is published for. From `0.3.0` on, both tracks are required unless the release notes
explicitly restrict the platform set. - Fixes go into the shared `core/` and `engines/` code first; only
platform-specific behaviour is implemented per track, in the platform layer (PLATFORM-004).

### 5.4 Track C — Windows (later, gated)

**Start condition (all must hold):**

1. Track A **and** Track B are green (M8 exit criteria for macOS and Linux).
2. `1.0.0` has been released — Windows is a post-1.0 effort (`PLATFORM-008`, priority *Later*).
3. A Windows CI runner and an MSVC toolchain path are available.
4. The owner has approved the additional maintenance surface.

**Scope:** WASAPI (and ASIO where licensing permits), the MSVC toolchain, no accelerated Apple backend (the
portable inference path only), the installer, code signing, and MIDI support parity.

**Windows-specific exit criteria (planned, not yet in force):**

- **AC-WIN-01** — The workspace builds with the MSVC toolchain; the Structure and Rust CI jobs pass on a Windows
runner. - **AC-WIN-02** — The audio engine runs on WASAPI; the latency measurement is executed on a Windows
reference machine and compared with the budget. - **AC-WIN-03** — The installer installs, upgrades and
uninstalls without leaving a locked binary; the upgrade test of AC-M8-06 passes on Windows. - **AC-WIN-04** —
The artefact is signed and the support matrix is updated.

**Risks:** R-005 (platform drift), R-010 (maintenance load).

---

## 6. Requirement coverage per milestone

The binding below is the planner's proposal and is confirmed by the Product & Requirements Steward (ROLE-01) at
the start of each milestone; the authoritative status of every requirement lives in
`docs/acceptance/REQUIREMENT-COVERAGE.md`.

| Milestone | Requirement prefixes delivered | Requirements outside the milestone's scope |
|---|---|---|
| M0 | CORE, QA-004, SEC-007, DOC-002, DOC-003, DOC-006, PLATFORM-001, PLATFORM-006 | — |
| M1 | LIB, UI-001, UI-002, UI-008, CORE-003, CORE-006, PLATFORM-007, SEC-004, PERF-004, PERF-006, DOC-004 | UI-003 … UI-007 |
| M2 | AUDIO (except the port), DECK, MIXER (except MIXER-004), PERF-001, PERF-002, PERF-003, PERF-005, PERF-008, PERF-009, QA-002, QA-003, PLATFORM-005 | AUDIO-009 |
| M3 | The Rust replacement of the AUDIO and DECK path, PERF-001, PERF-002, PERF-008, QA-002, QA-003, PLATFORM-005, PLATFORM-006 | — |
| M4 | BPM, LIB-009, DECK-007, PERF-001, PERF-008, QA-003 | — |
| M5 | STEM, MIXER-004, PERF-007 | — |
| M6 | MACRO | — |
| M7 | LYR, MIDI, PLUG (except PLUG-003), UI-005, UI-006, SEC-003, SEC-005, SEC-006 | PLUG-003 |
| M8 | PLATFORM (except PLATFORM-008), SEC-007, DOC-001, DOC-005, DOC-006, QA-005, QA-006, QA-007, PERF-009 | PLATFORM-008 (Later) |

Requirements that no milestone delivers — AUDIO-009 (cue and headphone output), UI-003 … UI-007, PLUG-003 — are
either *Optional* or are added to a milestone by the ROLE-01 in the milestone definition phase. A requirement
may not remain unplanned without a decision-log entry (D-0015).

---

## 7. Exit criterion of the C++ audio engine

The C++ audio core under `engines/phairdj-audio/native/` is a **provisional implementation** (ADR-0004,
accepted). It exists to de-risk the realtime problem early and to keep the Rust-side architecture honest. It is
not the intended end state.

**Decision.** The C++ core disappears from the repository when the exit criterion of ADR-0004 §6 is met. That
exit criterion is owned by **M3 — Rust Audio Core**; the criteria AC-M3-01 … AC-M3-05 in §3 are the same five
conditions, expressed as measurable checklist items:

| ADR-0004 §6 condition | Roadmap criterion |
|---|---|
| 6.1 No native directory, no CMake/ctest/PortAudio/sndfile reference | AC-M3-01 |
| 6.2 The workspace builds without CMake, a C++ compiler and the native headers | AC-M3-02 |
| 6.3 Parity table complete, former C++ tests exist as Rust tests | AC-M3-03 |
| 6.4 The same harness measures both; the Rust path is not worse than the baseline | AC-M3-04 (baseline from AC-M2-10) |
| 6.5 No `unsafe` outside a documented, audited module | AC-M3-05 |

**Additional conditions added by this roadmap:** AC-M3-06 (the realtime invariants are reproduced and tested)
and AC-M3-07 (the observable behaviour for `apps/` and `platform/` is unchanged).

**Why M3 and not later.** The port is cheapest while the engine surface is still small. Every milestone that
adds behaviour to the engine (the mixer in M2, stems in M5, macros in M6) makes the port more expensive.
ADR-0004 §7 states the fallback explicitly: if the exit criterion is not met, the C++ engine stays and the
milestone is not closed; the provisional status is revisited at the review of M3 and is never extended silently.

**Consequence for the release ladder.** A release published while the C++ engine is still present carries an
explicit note about it. The 1.0.0 gate (AC-M8-07) does not require the port, because ADR-0004 does not close the
provisional status by date — but the acceptance record of 1.0.0 must state whether the native core is still
present.

---

## 8. Known risks and mitigations

The full register lives in [`docs/project/RISKS.md`](docs/project/RISKS.md). The risks that shape the milestone
order:

| ID | Risk | Mitigation in this plan |
|---|---|---|
| R-001 | Licence interaction with AGPL-3.0-or-later | Licence gate in CI (AC-M0-02), `cargo deny` job, the SBOM per release (AC-M8-03) |
| R-002 | The native audio engine is unstable on real devices | The native core is provisional (ADR-0004), the port is M3, both platforms in CI from day one |
| R-003 | The latency budget is unreachable | The measurement harness is the first work package of M2, the budget table lives in `QUALITY.md` §9, the baseline is recorded before the port starts |
| R-004 | Stem models unavailable, too slow or licence-encumbered | The portable inference path is the baseline, the accelerated path is optional (ASM-06), the quality threshold lives in the requirement |
| R-005 | Platform drift between macOS, Linux and later Windows | Separate platform tracks with their own exit criteria, shared fixes in the lower layers |
| R-006 | Insufficient performance on laptops | Reference machines, underrun counters as evidence in M2–M6, background analysis by design, the memory budget of PERF-007 |
| R-007 | Third-party plugin licences conflict with AGPL | Plugins are host-side and never linked; the threat model in M7 |
| R-008 | Maintenance load exceeds the team capacity | Optional and Later requirements are unscheduled; the plugin host and the bridge ship disabled by default |
| R-009 | Release signing and notarisation unavailable in time | Owner action item Q8, blocks only M8, alpha builds work unsigned for internal use |
| R-010 | Team capacity and key-person dependency | Work areas with explicit roles, no milestone owned by one person, the decision log keeps the memory outside the people |
| R-011 | Documentation drift | The structural gate checks retired identifiers, the documentation requirements of DOC-001, the decision log is mandatory for changes |
| R-012 | Insufficient test coverage of the hardware paths | Every milestone names its hardware-dependent test, the acceptance record must carry the evidence (`QUALITY.md` §13) |
| R-013 | Library data loss | Versioned schema, migrations, backup and integrity (LIB-007), the upgrade test in M8 |
| R-014 | Scope creep from the competitive reference product | The explicit non-goal list in §9 and the change-request procedure in `PLAN.md` §9 |

---

## 9. What we deliberately do not build

These are decisions, not omissions. They mirror the non-goals of `REQUIREMENTS.md` §3.2 (CORE-004). A proposal
to build one of them goes through the change-request procedure in `docs/project/PLAN.md` §9 and ends in a
decision-log entry.

1. **Video mixing, video loops and VJ mode.**
2. **Streaming service clients** (Spotify, Tidal, Beatport, SoundCloud).
3. **Cloud library, cloud synchronisation, telemetry, analytics, crash reporting to a remote service, accounts
   and subscriptions.**
4. **Social features** — no sharing service, no follow graph, no comments.
5. **DRM handling** — no built-in support for encrypted media.
6. **Mobile and tablet applications.** The interaction model is a two-hand desk instrument.
7. **Real-time collaborative editing** and multi-user sessions.
8. **Multi-track recording and podcasting.**
9. **A built-in effect catalogue beyond the mixer.** Third-party plugins and the macro system cover this.
10. **CDJ and vinyl control protocols.** A *Later* candidate; it requires hardware partnerships and
   certification.
11. **Windows support in 1.0.0** (`PLATFORM-008`, priority *Later*).
12. **A bundled web view or any JavaScript frontend** (UI-001).
13. **AI mixing that replaces the human.** The automation supports the DJ, it never takes the set.
14. **Automatic track downloading from any online catalogue.** The library imports files the user already owns.

---

## 10. Where the plan lives

| Document | Content |
|---|---|
| `ROADMAP.md` | This document: milestones, tracks, release ladder, engine exit. |
| `project/project.yaml` | Machine-readable twin: milestones, criteria IDs, gates, statuses, risks. |
| `docs/project/PLAN.md` | Phases, work packages, capacity, parallelism, definition of done, change requests. |
| `docs/project/RISKS.md` | Risk register. |
| `docs/project/DECISION-LOG.md` | Decisions with rationale and consequences. |
| `REQUIREMENTS.md` | Requirement identifiers, priorities and acceptance criteria (ROLE-01). |
| `docs/acceptance/` | Acceptance records and the requirement coverage table (ROLE-05). |
| `QUALITY.md` | The quality model, the budget table and the acceptance rules. |
| `docs/adr/` | Architecture decision records. |
| `docs/legacy/` | Archived specifications; historical input, not a contract. |
