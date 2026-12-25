# PhairDJ Requirement Coverage

- **Requirements baseline:** 0.1
- **Source:** [`REQUIREMENTS.md`](../../REQUIREMENTS.md)
- **Protocol:** [`README.md`](README.md)
- **Status of this table:** every requirement of baseline 0.1 is listed exactly once. A requirement without an acceptance record is *pending*.

Status values:

| Status | Meaning |
|---|---|
| **accepted** | Proven by the acceptance record named in the *Acceptance record* column. |
| **partially accepted** | The acceptance record proves some criteria of the requirement; the criteria that are not proven are named in that record (its sections 2.2 and 9). |
| **pending** | The requirement exists and is not yet proven. |
| **later** | The requirement is deferred to a later baseline (priority *Later*). |

Rules:

1. The set of identifiers in this table is identical to the set of identifiers in `REQUIREMENTS.md` — no identifier is missing, duplicated or invented (QA-006).
2. The *Acceptance record* column carries the repository-relative path of the record that proves the requirement, or `—` while the requirement is pending or later. A requirement that an acceptance record examined without proving it carries the path of that record as well; its status stays *pending* and the record names what is missing.
3. The *Evidence* column names the kind of evidence that proves the requirement, as declared in its verification method.
4. This table is updated in the same commit as the acceptance record it refers to.

---

## 1. Coverage table

| ID | Title | Area | Priority | Acceptance record | Status | Evidence |
|---|---|---|---|---|---|---|
| `CORE-001` | Free and open source under AGPL-3.0-or-later | CORE | Preset | — | **pending** | Integration test, Manual acceptance |
| `CORE-002` | Local-first and offline by default | CORE | Preset | — | **pending** | Integration test, Manual acceptance |
| `CORE-003` | No lock-in | CORE | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `CORE-004` | Non-goals are enforced in code, not only in documentation | CORE | Preset | — | **pending** | Integration test, Manual acceptance |
| `CORE-005` | Layered architecture with one-way dependencies | CORE | Preset | — | **pending** | Integration test |
| `CORE-006` | Externalised configuration without magic numbers | CORE | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `CORE-007` | Bounded files and documented public surfaces | CORE | Preset | — | **pending** | Integration test |
| `CORE-008` | English documentation and commit messages | CORE | Preset | — | **pending** | Integration test, Manual acceptance |
| `PLATFORM-001` | Platform track order is binding | PLATFORM | Preset | — | **pending** | Manual acceptance |
| `PLATFORM-002` | macOS is the primary platform | PLATFORM | Preset | — | **pending** | Manual acceptance, Device test |
| `PLATFORM-003` | Linux is the second supported platform | PLATFORM | Preset | — | **pending** | Manual acceptance, Device test |
| `PLATFORM-004` | Platform abstraction instead of platform branches | PLATFORM | Preset | — | **pending** | Unit test, Integration test |
| `PLATFORM-005` | No placeholder engine in a release build | PLATFORM | Preset | — | **pending** | Integration test, Device test |
| `PLATFORM-006` | Build without network access | PLATFORM | Preset | — | **pending** | Integration test |
| `PLATFORM-007` | Platform-neutral configuration and data locations | PLATFORM | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `PLATFORM-008` | Windows platform track (deferred) | PLATFORM | Later | — | **later** | Manual acceptance |
| `AUDIO-001` | Two independent decks | AUDIO | Preset | — | **pending** | Integration test, Benchmark |
| `AUDIO-002` | Sample-accurate transport | AUDIO | Preset | — | **pending** | Unit test |
| `AUDIO-003` | Audio round-trip latency budget | AUDIO | Preset | — | **pending** | Benchmark |
| `AUDIO-004` | Configurable buffer size and sample rate | AUDIO | Preset | — | **pending** | Integration test, Manual acceptance |
| `AUDIO-005` | Realtime safety of the audio callback | AUDIO | Preset | — | **pending** | Unit test, Integration test |
| `AUDIO-006` | Audio format support | AUDIO | Preset | — | **pending** | Unit test, Integration test |
| `AUDIO-007` | Output device change and recovery | AUDIO | Preset | — | **pending** | Integration test, Device test |
| `AUDIO-008` | Master output chain | AUDIO | Preset | — | **pending** | Unit test |
| `AUDIO-009` | Cue and headphone output | AUDIO | Optional | — | **pending** | Manual acceptance, Device test |
| `AUDIO-010` | Deterministic rendering | AUDIO | Preset | — | **pending** | Unit test |
| `DECK-001` | Deck loading | DECK | Preset | — | **pending** | Integration test, Benchmark |
| `DECK-002` | Transport controls per deck | DECK | Preset | — | **pending** | Unit test, Integration test |
| `DECK-003` | Cue points | DECK | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `DECK-004` | Loops | DECK | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test (M2-M7) - partial |
| `DECK-005` | Synchronisation between decks | DECK | Preset | — | **pending** | Integration test, Benchmark |
| `DECK-006` | Pitch control and key lock | DECK | Preset | `apps/desktop/src/dj/controls_tests.rs`, `core/phairdj-core/src/config/pitch_range.rs` | **partially accepted** | Unit test - partial (the measurable criteria of the key lock still need hardware) |
| `DECK-007` | Waveform display | DECK | Preset | — | **pending** | Integration test, Benchmark |
| `DECK-008` | Track information display | DECK | Preset | — | **pending** | Integration test, Manual acceptance |
| `DECK-009` | Quantize mode per deck | DECK | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `LIB-001` | Local SQLite database | LIB | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `LIB-002` | Files stay in place | LIB | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `LIB-003` | Import and scanning | LIB | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `LIB-004` | Schema versioning and migrations | LIB | Preset | docs/acceptance/M1.md | **accepted** | Integration test (M1) |
| `LIB-005` | Search and filtering | LIB | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `LIB-006` | Crates and smart crates | LIB | Optional | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test (M2-M7) - partial |
| `LIB-007` | Backup and integrity | LIB | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `LIB-008` | Scale | LIB | Preset | docs/acceptance/M1.md | **pending** | Benchmark - not measured in M1 |
| `LIB-009` | Analysis state persistence | LIB | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `LIB-010` | Preview and drag-to-crate in the library | LIB | Optional | none | **pending** | No acceptance record - not measured on hardware |
| `BPM-001` | Tempo detection | BPM | Preset | — | **pending** | Integration test, Benchmark |
| `BPM-002` | Beatgrid | BPM | Preset | — | **pending** | Unit test, Integration test |
| `BPM-003` | Manual beatgrid override | BPM | Preset | — | **pending** | Integration test, Manual acceptance |
| `BPM-004` | Phrase and section markers | BPM | Preset | — | **pending** | Integration test, Manual acceptance |
| `BPM-005` | Key detection | BPM | Optional | — | **pending** | Integration test |
| `BPM-006` | Energy estimate | BPM | Optional | — | **pending** | Integration test, Benchmark |
| `BPM-007` | Synchronisation operates on the beatgrid | BPM | Preset | — | **pending** | Integration test |
| `STEM-001` | Four-stem local separation | STEM | Preset | — | **pending** | Unit test, Integration test |
| `STEM-002` | Audio never leaves the device | STEM | Preset | — | **pending** | Integration test |
| `STEM-003` | Model weights are shipped and verified | STEM | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test (M2-M7) - partial |
| `STEM-004` | Separation performance budget | STEM | Preset | — | **pending** | Benchmark |
| `STEM-005` | Stem cache and its budget | STEM | Preset | — | **pending** | Integration test, Manual acceptance |
| `STEM-006` | Background job queue | STEM | Preset | — | **pending** | Integration test, Benchmark |
| `STEM-007` | Stems are optional for playback | STEM | Preset | — | **pending** | Integration test, Manual acceptance |
| `STEM-008` | Deterministic separation | STEM | Preset | — | **pending** | Unit test |
| `MIXER-001` | Per-deck equaliser | MIXER | Preset | — | **pending** | Unit test, Integration test |
| `MIXER-002` | Filter | MIXER | Preset | — | **pending** | Unit test, Integration test |
| `MIXER-003` | Crossfader | MIXER | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `MIXER-004` | Stem mixer | MIXER | Optional | — | **pending** | Unit test, Manual acceptance |
| `MIXER-005` | Master gain and limiter | MIXER | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test (M2-M7) - partial |
| `MIXER-006` | Click-free parameter changes | MIXER | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test (M2-M7) - partial |
| `MIXER-007` | Panic mute | MIXER | Preset | — | **pending** | Integration test, Manual acceptance |
| `MIXER-008` | Channel trim and loudness based auto gain | MIXER | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `MIXER-009` | Per-deck DJ effect rack | MIXER | Optional | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `MIXER-010` | Headphone split cue | MIXER | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `MIXER-011` | Mixer session persistence | MIXER | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **accepted** | Unit test, Integration test (M2-M7) |
| `MACRO-001` | Recording of control events | MACRO | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test (M2-M7) - partial |
| `MACRO-002` | Macro storage format | MACRO | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `MACRO-003` | Beat-relative anchoring | MACRO | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test (M2-M7) - partial |
| `MACRO-004` | Sample-accurate replay | MACRO | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `MACRO-005` | Transition modes | MACRO | Optional | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Unit test, Integration test (M2-M7) - partial |
| `MACRO-006` | Macro editing | MACRO | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **pending** | not implemented - see M2-M7 record |
| `MACRO-007` | Live user override | MACRO | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test (M2-M7) - partial |
| `MACRO-008` | Macro fidelity and portability | MACRO | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test (M2-M7) - partial |
| `LYR-001` | Lyrics resolution chain | LYR | Preset | — | **pending** | Integration test |
| `LYR-002` | Source disclosure | LYR | Preset | — | **pending** | Integration test, Manual acceptance |
| `LYR-003` | Network lookup is opt-in and audio-free | LYR | Preset | — | **pending** | Integration test, Manual acceptance |
| `LYR-004` | Network request discipline | LYR | Preset | — | **pending** | Integration test |
| `LYR-005` | Local forced alignment | LYR | Optional | — | **pending** | Integration test |
| `LYR-006` | Lyrics display modes | LYR | Optional | — | **pending** | Integration test, Manual acceptance |
| `LYR-007` | Lyrics never block playback | LYR | Preset | — | **pending** | Integration test, Manual acceptance |
| `MIDI-001` | Complete operation without a controller | MIDI | Preset | — | **pending** | Manual acceptance |
| `MIDI-002` | Configurable key map | MIDI | Preset | — | **pending** | Unit test, Integration test |
| `MIDI-003` | MIDI input and device management | MIDI | Preset | — | **pending** | Integration test, Device test |
| `MIDI-004` | MIDI learn | MIDI | Preset | — | **pending** | Integration test, Manual acceptance |
| `MIDI-005` | MIDI latency | MIDI | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Benchmark (M2-M7) - partial |
| `MIDI-006` | Controller profiles | MIDI | Optional | — | **pending** | Unit test, Device test |
| `MIDI-007` | Soft takeover | MIDI | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test (M2-M7) - partial |
| `MIDI-008` | Mouse gestures with alternatives | MIDI | Preset | — | **pending** | Integration test, Manual acceptance |
| `PLUG-001` | CLAP plugin host | PLUG | Preset | — | **pending** | Integration test, Manual acceptance |
| `PLUG-002` | Plugin watchdog | PLUG | Preset | — | **pending** | Integration test |
| `PLUG-003` | Built-in effect plugins | PLUG | Optional | — | **pending** | Unit test, Integration test |
| `PLUG-004` | Failure isolation | PLUG | Preset | — | **pending** | Integration test |
| `PLUG-005` | Script sandbox | PLUG | Optional | — | **pending** | Unit test |
| `PLUG-006` | Script manifest and permissions | PLUG | Optional | — | **pending** | Integration test |
| `PLUG-007` | MCP bridge for external agents | PLUG | Optional | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test (M2-M7) - partial |
| `PLUG-008` | Agent tool audit and rate limiting | PLUG | Optional | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test (M2-M7) - partial |
| `UI-001` | The interface is Rust only | UI | Preset | docs/acceptance/M1.md | **accepted** | Integration test (M1) |
| `UI-002` | Quiet default surface | UI | Preset | docs/acceptance/M1.md | **pending** | Integration test - not implemented in M1 |
| `UI-003` | Three working modes | UI | Preset | — | **pending** | Integration test, Manual acceptance |
| `UI-004` | Non-blocking rendering | UI | Preset | — | **pending** | Integration test, Benchmark |
| `UI-005` | Accessible controls | UI | Preset | — | **pending** | Integration test, Manual acceptance |
| `UI-006` | Screen reader support | UI | Preset | — | **pending** | Manual acceptance, Device test |
| `UI-007` | Appearance and motion preferences | UI | Optional | — | **pending** | Integration test, Manual acceptance |
| `UI-008` | Settings, library browser and macro editor surfaces | UI | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `PERF-001` | Audio round-trip latency | PERF | Preset | — | **pending** | Benchmark |
| `PERF-002` | Audio callback CPU budget | PERF | Preset | — | **pending** | Benchmark |
| `PERF-003` | Interface frame time | PERF | Preset | — | **pending** | Benchmark |
| `PERF-004` | Start-up time | PERF | Preset | docs/acceptance/M1.md | **pending** | Benchmark - not measured in M1 |
| `PERF-005` | Time to first sound | PERF | Preset | — | **pending** | Benchmark |
| `PERF-006` | Library search latency | PERF | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Benchmark (M2-M7) - criterion 1 measured |
| `PERF-007` | Memory budget | PERF | Preset | — | **pending** | Benchmark |
| `PERF-008` | Benchmark gate | PERF | Preset | — | **pending** | Integration test |
| `PERF-009` | Long-running stability | PERF | Preset | — | **pending** | Device test |
| `QA-001` | Test layers and coverage targets | QA | Preset | — | **pending** | Integration test |
| `QA-002` | Audio safety test suite | QA | Preset | — | **pending** | Unit test, Integration test |
| `QA-003` | Determinism and golden-output tests | QA | Preset | — | **pending** | Unit test |
| `QA-004` | Continuous integration gates | QA | Preset | — | **pending** | Integration test |
| `QA-005` | Acceptance records per milestone | QA | Preset | — | **pending** | Manual acceptance |
| `QA-006` | Requirement coverage is maintained | QA | Preset | — | **pending** | Integration test |
| `QA-007` | Manual release checklist and test data | QA | Preset | — | **pending** | Integration test, Manual acceptance |
| `SEC-001` | No telemetry, no analytics | SEC | Preset | — | **pending** | Integration test, Device test |
| `SEC-002` | Single documented network exception | SEC | Preset | — | **pending** | Integration test, Manual acceptance |
| `SEC-003` | Network transparency | SEC | Preset | — | **pending** | Integration test |
| `SEC-004` | Least privilege for local data | SEC | Preset | docs/acceptance/M1.md | **partially accepted** | Unit test (M1) - partial |
| `SEC-005` | Agent access is explicit, bounded and audited | SEC | Preset | — | **pending** | Integration test, Manual acceptance |
| `SEC-006` | Sandbox and safe mode | SEC | Preset | — | **pending** | Integration test, Device test |
| `SEC-007` | Dependency supply chain | SEC | Preset | — | **pending** | Integration test |
| `DOC-001` | English documentation set | DOC | Preset | — | **pending** | Integration test, Manual acceptance |
| `DOC-002` | Architecture decision records | DOC | Preset | — | **pending** | Manual acceptance |
| `DOC-003` | API documentation | DOC | Preset | — | **pending** | Integration test |
| `DOC-004` | Diagnostics and support information | DOC | Preset | docs/acceptance/M1.md | **partially accepted** | Integration test (M1) - partial |
| `DOC-005` | Changelog and release notes | DOC | Preset | — | **pending** | Integration test, Manual acceptance |
| `DOC-006` | Contribution guide and third-party notices | DOC | Preset | — | **pending** | Integration test, Manual acceptance |
| `SAMPLER-001` | Four pads with a persistent kit | SAMPLER | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test, Manual acceptance (M2-M7) - partial |
| `RECORD-001` | Recording of the master mix | RECORD | Preset | docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md | **partially accepted** | Integration test, Manual acceptance (M2-M7) - partial |

---

## 2. Summary

### 2.1 Requirements per area

| Area | Count |
|---|---:|
| CORE | 8 |
| PLATFORM | 8 |
| AUDIO | 10 |
| DECK | 9 |
| LIB | 10 |
| BPM | 7 |
| STEM | 8 |
| MIXER | 11 |
| MACRO | 8 |
| LYR | 7 |
| MIDI | 8 |
| PLUG | 8 |
| UI | 8 |
| PERF | 9 |
| QA | 7 |
| SEC | 7 |
| DOC | 6 |
| SAMPLER | 1 |
| RECORD | 1 |
| **Total** | **141** |

### 2.2 Requirements per priority

| Priority | Count |
|---|---:|
| Preset | 123 |
| Later | 1 |
| Optional | 17 |
| **Total** | **141** |

### 2.3 Status

| Status | Count |
|---|---:|
| accepted | 3 |
| partially accepted | 38 |
| pending | 99 |
| later | 1 |
| **Total** | **141** |

### 2.4 Evidence kinds

Evidence kinds are not exclusive: a requirement may name more than one verification method.

| Evidence | Requirements |
|---|---:|
| Benchmark | 17 |
| Device test | 11 |
| Integration test | 103 |
| Manual acceptance | 39 |
| Unit test | 34 |

---

## 3. Measurements of the pending requirements

The values in this section are **measurements**, not estimates. Every row
names the command that produced it and the date of the run. A measurement
without a command is not evidence.

### 3.1 The search latency at 10 000 tracks (LIB-005, PERF-006)

- **Command.** `cargo test -p phairdj-library --test search_perf_10k -- --nocapture`
- **Date.** 24 December 2026.
- **Dataset.** 10 000 tracks in a temporary library, **1 000** search queries and
  **200** evaluations of a smart crate over it — the sample count of PERF-006,
  criterion 1.
- **Result.**

| Measurement | Value | Budget |
|---|---:|---:|
| Search, median | 1.828 ms | — |
| Search, 99th percentile | 1.907 ms | 50 ms (PERF-006, criterion 1) |
| Smart crate, median | 2.854 ms | — |
| Smart crate, 99th percentile | 4.359 ms | 50 ms (PERF-006, criterion 1) |

**What this proves and what it does not.** The measured p99 of the search is
far below the budget of PERF-006, criterion 1, and the criterion's sample
count — 1 000 queries — is now met; the query plan (`SCAN tracks`) is printed by
the test, which covers criterion 3. Two points are open: the criterion of
PERF-006, criterion 2 (100 000 tracks, ≤ 200 ms) is **not measured at all** and
the fixture of that size does not exist, and criterion 4 (a regression beyond
the budget fails the benchmark job) is only half met: the test and
`core/phairdj-library/benches/search_latency.rs` fail, but **no `cargo bench`
step runs in CI**. The criterion is therefore **partially accepted**, and
`PERF-006` stays *partially accepted* in the table above. The numbers depend
on the machine; the run above is the reference for this repository, not a
guarantee for other hosts. The full record is
[`M2-M7-SOFTWARE-VERIFICATION.md`](M2-M7-SOFTWARE-VERIFICATION.md) §4.

### 3.2 The features that are implemented but not yet accepted

| Requirement | What is implemented | What is missing for the acceptance |
|---|---|---|
| `LIB-006` | Manual crates with their round trip and the removal of a track from every crate; smart crates with the round trip of the saved filter | An acceptance record now exists — [`M2-M7-SOFTWARE-VERIFICATION.md`](M2-M7-SOFTWARE-VERIFICATION.md) §2.7. It names criterion 2 (the evaluation of a smart crate **after an import**) as unproven; no such test exists |
| `PLUG-007` | The JSON-RPC transport over standard input/output, the standalone server, the macro tools `create_macro` and `apply_macro`, and the eight hot cues of `trigger_cue` | The record exists — [`M2-M7-SOFTWARE-VERIFICATION.md`](M2-M7-SOFTWARE-VERIFICATION.md) §2.7. It names the *visible indicator that an agent is connected* as missing and the *local socket as an option* of the statement as not implemented, so the statement is met for the standard input/output only |
| `PLUG-008` | The audit log, the export as a plain text file and the rate limit of 10 calls per second and client | The record exists — the rate limit is configurable **in code only** and the "the application stays responsive" half is not measured |
| `DECK-003` | The eight cue points of a deck, the two banks of four pads in the interface, the eight pads over MCP and the second bank of the pads in the DDJ-FLX4 style preset, the persistence of the cue points in the library (schema version 10) and the sample rate a cue point remembers | The restoration after a restart of the **shell** is proven at the level of the library, not with a restart of the application; the cue point heard by ear on a second sample rate is *pending hardware verification*. The record of M2 to M7 names the gap |
| `MACRO-004`, `MACRO-005`, `MACRO-006` | The replay on the musical position, the recorder, the store, the `SampleClock` of the crate and the three built-in transitions | The **sample clock** and the **transition modes** exist: the replay counts the frames of the engine and the transitions *Smooth Blend*, *Bass Swap* and *Echo Out* are fired from the interface. Open: the replay is delivered by a **tick of the window**, there is **no easing model**, **no chaining**, **no suggestion cue** and the **macro editor does not exist** |
| `STEM-003` | The SHA-256 verification of the model weights, the refusal of a tampered download | The **model version is stored nowhere** and the weight file and its licence are **not in the repository**; the job-level behaviour of criterion 2 is not covered |
| `MIDI-005` | The in-shell dispatch measurement over a 10 000-event synthetic stream | The **event-to-setter** path — the operating-system receive and the engine setter — is outside the measured segment; the measurement was taken off the reference host and no `cargo bench` step runs in CI |
| `SAMPLER-001` | The four pads of the performance sampler, the choke group, the kit of the user (`sampler_kit.json` in the configuration directory of the user), the atomic write with the permissions of a private file and the restoration of the pads at the start of the application | The criterion that needs a device — the choke group heard by ear and the pads mixed before the peak limiter — is **not measured**: the software criteria are proven by the tests of `apps/desktop/src/dj/sampler_kit_tests.rs`, the hardware criterion is *pending hardware verification*. The record of M2 to M7 names the gap |
| `RECORD-001` | The capture of the master mix in the engine (the lock-free ring buffer, the writer thread and the 24-bit WAV file through libsndfile), the REC button of the studio, the timer that counts the captured frames, the name of the file (`PhairDJ-Mix-YYYYMMDD-HHMMSS.wav`), the closing of a running recording before the audio streams are opened again and the notice that names the file and the duration | The criterion that needs a device — the mix of a set heard by ear and the file that the engine writes during a live session — is **not measured**: the software criteria are proven by the tests of `apps/desktop/src/dj/recorder_tests.rs` (a real engine writes a readable WAV file on the disk), the hardware criterion is *pending hardware verification*. The record of M2 to M7 names the gap |

## 4. Change log of this table

| Date | Change | Records added |
|---|---|---|
| 2026-12-24 | Documentation sync of the crossfader curve, the hot cues, the macro clock, the transitions, the recorder and the sampler kit. `DECK-003`, `MIXER-003`, `MACRO-004`, `MACRO-005`, `RECORD-001` and `SAMPLER-001` are **partially accepted**: the software criteria are proven by the named tests of the record of M2 to M7, the criteria that need a device stay *pending hardware verification*. `MACRO-004` and `MACRO-005` are no longer *not implemented*: the `SampleClock` and the three built-in transitions exist. The identifier set of `REQUIREMENTS.md` and of this table stays identical (138 identifiers). | none |
| 2026-12-24 | Documentation sync of the master mix recording. `RECORD-001` was added to the baseline for behaviour that is implemented but had no identifier: the capture of the master mix in the engine, the REC button of the studio, the timer of the recording, the name of the file and the closing of a running recording before the audio streams are opened again. The row is **pending**: no acceptance record covers it yet, and the criterion that needs a device is *pending hardware verification*. The identifier set of `REQUIREMENTS.md` and of this table stays identical (138 identifiers). | none |
| 2026-12-21 | Baseline 0.1 created; coverage table initialised with all requirements of `REQUIREMENTS.md`. | none |
| 2026-12-22 | Milestone M1 examined. The 18 requirements of M1 now carry [`docs/acceptance/M1.md`](M1.md): 2 **accepted**, 12 **partially accepted**, 4 still **pending** (LIB-008, UI-002, PERF-004, PERF-006). Every other row is unchanged. | [`docs/acceptance/M1.md`](M1.md) |
| 2026-12-24 | The milestones M2 to M7 examined. 17 requirements now carry [`docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md`](M2-M7-SOFTWARE-VERIFICATION.md) — the software criteria are proven by named tests, the hardware-dependent criteria are listed as *pending hardware verification* and are **not** accepted. `PERF-006` criterion 1 is closed by the 1 000-query measurement of §3.1; `MACRO-004`, `MACRO-005` and `MACRO-006` are named *not implemented*. The status counts of §2.3 changed: 29 **partially accepted**, 103 **pending**. The identifier set of `REQUIREMENTS.md` and of this table stays identical (135 identifiers). | [`docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md`](M2-M7-SOFTWARE-VERIFICATION.md) |
| 2026-12-24 | Documentation audit. Two requirements added to the draft baseline 0.1 — `MIXER-008` (channel trim and loudness based auto gain) and `MIXER-009` (per-deck DJ effect rack) — for behaviour that is implemented but had no identifier. Both rows are **pending**: no acceptance record covers them yet. No existing criterion was changed. The identifier set of `REQUIREMENTS.md` and of this table stays identical (135 identifiers). | none — the state of M2 … M7 is documented in [`docs/audit/2026-12-24-feature-and-documentation-audit.md`](../../docs/audit/2026-12-24-feature-and-documentation-audit.md) |
| 2026-12-24 | Documentation sync of the performance sampler. `SAMPLER-001` was added to the baseline for behaviour that is implemented but had no identifier: the four pads of the performance sampler, the choke group and the persistence of the kit of the user in `sampler_kit.json`. The row is **pending**: no acceptance record covers it yet, and the criterion that needs a device is *pending hardware verification*. The status counts of §2.3 follow the table above. The identifier set of `REQUIREMENTS.md` and of this table stays identical (136 identifiers). | none |
| 2026-12-24 | Documentation sync of the eight hot cues, the crates and the agent transport. The rows of `LIB-006` and `PLUG-007` now name the state of their implementation, `PERF-006` names the measurement of section 3.1. **No status changed and no criterion was weakened**: every requirement without an acceptance record stays *pending*. `REQUIREMENTS.md` gained one criterion for the JSON-RPC transport of `PLUG-007` (a strengthening) and the wording of `LIB-006` now names the manual crates. The identifier set stays identical (135 identifiers). | none |

Each later change adds a row naming the acceptance records that were added, so that the history of the acceptance state stays visible.
| 2026-12-24 | Addition of `DECK-009` (the quantize mode per deck) and of the offline DSP acceptance suite `engines/phairdj-audio/tests/dsp_acceptance.rs`. `DECK-009` is **partially accepted**: the placement of the hot cues, the loops and the beat-rolls on the beatgrid is proven by the software tests of the record of M2 to M7, the click that the placement makes on the speakers is *pending hardware verification*. `MIXER-003`, `MIXER-005`, `MIXER-006` and `DECK-004` are **partially accepted**: the offline render proves the software side, the criteria that need an output device stay *pending hardware verification*. The identifier set of `REQUIREMENTS.md` and of this table stays identical (138 identifiers). | none |
| 2026-12-25 | Two requirements added to the baseline 0.1 for behaviour that is implemented but had no identifier: `MIXER-010` (the headphone split cue — the cue bus on the left channel, the master bus on the right channel, the switch in the studio, on a MIDI controller and on the keyboard `Ctrl+Shift+M`, the read-back from the engine) and `MIXER-011` (the persistence of the session of the mixer — the section `[mixer]`, the debounced write, the write at the end of the session and the restore at the next start). `MIXER-010` is **partially accepted**: the routing and the read-back are proven by the named tests of the record of M2 to M7, the criterion that needs a device stays *pending hardware verification*. `MIXER-011` is **accepted**: every criterion of it is a criterion of the software and is proven by a named test. The counts of §2.1 … §2.4 were **recomputed from the table of this document** — they were stale (they named 137 requirements while the table held 139). The identifier set of `REQUIREMENTS.md` and of this table is identical (141 identifiers). | [`docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md`](M2-M7-SOFTWARE-VERIFICATION.md) |
