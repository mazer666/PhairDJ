# Where to Change What

This file is written for someone who does **not** know the whole codebase.
Each section names the files to touch, the mandatory steps, and the gates that
have to run afterwards.

Keep this file current: when a change moves a responsibility to a different
file, this document is changed in the same commit.

> Status note: the requirement baseline (`REQUIREMENTS.md`), the roadmap
> (`ROADMAP.md`) and the architecture baseline (`ARCHITECTURE.md`) are
> maintained by other roles. Change them there — never keep a second copy of
> the same rule in another document. A change log and a release-notes file
> do not exist yet; they are part of the release preparation.

---

## I want to change a default setting, limit, or threshold

**Where**

- `config/defaults.toml` — the shipped, read-only defaults
- `config/schema.json` — the JSON schema that describes the settings file
- `core/phairdj-core/src/config.rs` — the typed settings model
  (`Settings`, `AudioSettings`, `LibrarySettings`, `StemsSettings`,
  `LyricsSettings`, `UiSettings`, `NetworkSettings`) and the merge of
  user overrides
- the settings UI in `apps/desktop/src/main.rs` — only the presentation

**Mandatory steps**

1. Change the value in `config/defaults.toml`.
2. Change the matching field, default and validation in
   `core/phairdj-core/src/config.rs`.
3. Update `config/schema.json` (it rejects unknown keys).
4. Never hard-code the value anywhere else, and never in a UI file.

**Gates**

`make structure` · `make ci-rust` · `make licenses` (if a dependency
changed as well)

---

## I want to change the audio latency or the audio buffer

**Where**

- `config/defaults.toml` → `[audio] sample_rate`, `[audio] buffer_size`
- `engines/phairdj-audio/native/src/portaudio_backend.cpp` — device and
  buffer handling
- `engines/phairdj-audio/native/src/engine.cpp` — the audio callback and the
  ring buffer wiring
- `engines/phairdj-audio/native/include/phairdj_engine.h` — the C interface
- `engines/phairdj-audio/src/ffi.rs` — the raw bindings that mirror the
  header
- `engines/phairdj-audio/src/lib.rs` — `EngineConfig`, `Engine` façade
- `engines/phairdj-audio/benches/latency.rs` — the benchmark harness

**Mandatory steps**

1. Change the header first, then the FFI declarations, then the safe façade.
   The two sides must stay in sync character by character.
2. Keep the audio callback free of allocation, locks and system calls.
3. Rebuild the native library (the Rust build links it dynamically).
4. Measure the latency on real hardware; a change without a measurement is
   not accepted (`QUALITY.md`, section 4).

**Gates**

`make test-native` (CMake build plus `ctest`) · `make ci-rust` ·
a latency measurement on the reference machine

---

## I want to add a new engine or a new crate

**Where**

- the new crate, in the layer that owns it: `core/`, `formats/`,
  `engines/`, `platform/` or `apps/`
- `Cargo.toml` (workspace) — the `members` list
- the manifest of the new crate — it must inherit `license.workspace = true`
  and `publish.workspace = true`
- `THIRD_PARTY.md` — every new dependency
- `docs/adr/` — the decision, its reasons and its alternatives
- `WHERE_TO_CHANGE.md` — this file, so the next person finds the engine
- `GLOSSARY.md` — when the engine introduces new domain vocabulary

**Mandatory steps**

1. Check the layer direction: `core` may only use `core`; `formats` may
   use `core` and `formats`; `engines` may use `core`, `formats` and
   `engines`; `platform` adds `platform`; `apps` adds `apps`.
2. Put the engine behind an owned interface (a trait in the crate that
   defines the boundary), never behind a direct dependency on a third-party
   library.
3. Add the SPDX header to every source file.
4. Keep every source file within `CODE-001` (≤ 600 lines target, 900 hard
   maximum).

**Gates**

`make structure` (topology, licence inheritance, headers, file length) ·
`make ci-rust` · `make licenses` · review by the Chief Architect

---

## I want to add or change a user interface element

**Where**

- `apps/desktop/src/main.rs` — the iced application, its `Message` enum and
  its `view`
- `apps/desktop/src/theme.rs` — the colour tokens and the widget styles of
  the interface; no colour is named outside this module
- `core/phairdj-core/src/types.rs` — shared value types that the interface
  uses (identifier types, normalised values)
- `config/keymap.toml` — the keyboard and controller bindings
- `config/defaults.toml` → `[ui]` — display-related defaults

**Mandatory steps**

1. Keep the product logic out of the interface. The interface reads state and
   sends intent; the logic lives in `core/`, `engines/` or `platform/`.
2. Add a keyboard binding for every new action, using the intent-string
   format `<namespace>.<scope>.<action>[.argument]`.
3. Make the element reachable by keyboard alone and give it an accessible
   name (`QUALITY.md`, section 6).
4. Check that the element reflects the real engine state and never a
   simulated one.

**Gates**

`make ci-rust` · a manual walkthrough of the new flow on real hardware ·
accessibility review

---

## I want to change a requirement, or change product behaviour

**Where**

- `REQUIREMENTS.md` — the requirement baseline (owned by the Product &
  Requirements Steward)
- `docs/cr/` — the Change Request that describes the change
- `QUALITY.md` — when an acceptance criterion is added, removed or relaxed
- `ROADMAP.md` — when a milestone scope moves (owned by the Product &
  Requirements Steward)
- the implementation that carries the behaviour
- `docs/acceptance/` — the acceptance record of the changed behaviour

**Mandatory steps**

1. Find the requirement. If the behaviour should actually change, write a
   Change Request first.
2. Never weaken an acceptance criterion as an implementation detail. A
   weakening is itself a change request and needs the Product &
  Requirements Steward, and the owner for milestone gates.
3. Update the acceptance scenarios, then implement, then record the evidence.

**Gates**

review by the Product & Requirements Steward and the QA Engineer ·
`make ci-rust` · an acceptance record in `docs/acceptance/`

---

## I want to change the licence of the project or of a dependency

**Where**

- `Cargo.toml` → `[workspace.package] license`
- `LICENSE` and `LICENSES/AGPL-3.0-or-later.txt`
- the SPDX header in every source file (search for
  `SPDX-License-Identifier:`)
- `deny.toml` → `[licenses] allow`
- `THIRD_PARTY.md`
- `SECURITY.md` and `PRIVACY.md` when the licence appears in the text

**Mandatory steps**

1. A licence change of the project itself is an owner decision.
2. A new dependency needs a licence check against the allow list of
   `deny.toml` before it may be added.
3. Update the third-party list in the same change.

**Gates**

`make structure` · `make licenses` · `make audit`

---

## I want to add a dependency

**Where**

- `Cargo.toml` — the workspace dependency table; individual crates inherit it
  with `workspace = true`
- the manifest of the crate that uses it
- `THIRD_PARTY.md` — the dependency row (component, version, licence, purpose)
- `deny.toml` — when the licence is not yet in the allow list
- `vendor/mlx-sys` — only for the pinned Apple MLX bindings

**Mandatory steps**

1. Explain why the standard library or the current dependencies cannot solve
   it.
2. Check the licence compatibility with AGPL-3.0-or-later.
3. Check the maintenance and security posture, and the binary and platform
   cost.
4. Check that the new dependency does not break the layer direction.
5. Record it in `THIRD_PARTY.md`, with the version taken from the
   `Cargo.lock` of the repository — never from memory.

**Gates**

`make ci-rust` · `make licenses` · `make audit` · review by the Chief
Architect and the Security Engineer

---

## I want to change the library database, the stem cache, or the macro store

**Where**

- `core/phairdj-library/src/schema.rs` — the schema, the schema version, and
  the `AnalysisState` and `StemsState` enumerations
- `core/phairdj-library/src/connect.rs` — opening, querying, deleting
- `core/phairdj-library/src/import.rs` — scan and import
- `core/phairdj-library/src/search.rs` — the search query
- `engines/phairdj-stems/src/paths.rs` — the layout of the stem cache
- `core/phairdj-macros/src/store.rs` — the persistence of macros
- `config/defaults.toml` → `[library] backup_count`, `[library]
  stem_cache_gb`

**Mandatory steps**

1. A schema change needs a version bump and a migration path; an existing
   library must still open.
2. The derived caches (stems, waveforms) may be regenerated and may be
   deleted; the macro store is user data and must never be lost.
3. Add the round-trip test: write, reopen, read back.

**Gates**

`make ci-rust` · a migration test on a copy of a real library ·
`make structure`

---

## I want to change the stem separation (model, backend, cache)

**Where**

- `engines/phairdj-stems/src/backend.rs` — the `StemBackend` trait, the
  request and result types, and the backend selection
- `engines/phairdj-stems/src/mlx.rs` — the Apple Silicon path
- `engines/phairdj-stems/src/onnx.rs` — the portable path
- `engines/phairdj-stems/src/model_download.rs` — the model download and its
  integrity check
- `engines/phairdj-stems/src/queue.rs` — the job queue
- `engines/phairdj-stems/src/stitch.rs` — the stitch of the separated parts
- `engines/phairdj-stems/src/paths.rs` — the cache layout
- `config/defaults.toml` → `[stems] model`, `[stems] stem_count`,
  `[stems] max_parallel_jobs`

**Mandatory steps**

1. Keep the backend behind the `StemBackend` trait; the rest of the
   application must not know which backend runs.
2. A model change means a new model artefact, a licence check for the
   weights, and an entry in `THIRD_PARTY.md`.
3. The analysis runs in the background and must not interrupt playback.
4. Report the real-time factor only when it was measured on the machine in
   question.

**Gates**

`make ci-rust` · `make structure` · a measured throughput result on real
hardware for every supported backend

---

## I want to change the lyrics resolution or the online lookup

**Where**

- `formats/phairdj-lyrics/src/lib.rs` — the resolution chain, the source
  enum and the line types
- `config/defaults.toml` → `[lyrics] online_lookup`,
  `[lyrics] online_service_url`, `[lyrics] whisper_model`
- `PRIVACY.md` — the description of what is sent when the lookup is enabled

**Mandatory steps**

1. The online lookup stays opt-in and off by default.
2. When it is enabled, only the documented fields leave the machine; the
   privacy document says which ones.
3. Every new source of lyrics data needs a licence and a privacy check.

**Gates**

`make ci-rust` · review by the Security Engineer · the privacy text updated
in the same change

---

## I want to change the MIDI handling or the keymap

**Where**

- `engines/phairdj-midi/src/lib.rs` — device enumeration, session handling,
  event parsing
- `config/keymap.toml` — the shipped bindings and the intent-string format
- `apps/desktop/src/main.rs` — the presentation of the mapping and the MIDI
  learn action
- `core/phairdj-core/src/types.rs` — shared action identifiers

**Mandatory steps**

1. A new action gets a stable intent string; renaming an intent string is a
   breaking change for the user keymap.
2. MIDI input is untrusted input: a malformed message must not crash the
   process.
3. Test the mapping with a real controller before accepting it.

**Gates**

`make ci-rust` · a test with a real controller · a negative test with
malformed messages

---

## I want to change the plugin, script, or MCP boundary

**Where**

- `platform/phairdj-plugins/src/lib.rs` — the common `Plugin` interface and
  the discovery entry point
- `platform/phairdj-plugins/src/clap/` — the CLAP host, scanner and watchdog
- `platform/phairdj-plugins/src/js/` — the script API and the sandbox
- `platform/phairdj-plugins/src/mcp/` — the MCP tools and the audit trail
- `SECURITY.md` and `PRIVACY.md` — the trust boundary and what leaves the
  machine

**Mandatory steps**

1. Third-party plugin code is untrusted: it never gets raw internal pointers,
   and it runs with the narrowest possible permissions.
2. A new MCP tool is an action an external party can trigger; it needs a
   permission, an audit entry, and a negative test.
3. The documentation of the trust boundary is updated in the same change.

**Gates**

review by the Chief Architect and the Security Engineer · negative tests ·
`make ci-rust`

---

## I want to prepare a release

**Where**

- `VERSION` — the single source of the version string
- `Cargo.toml` → `[workspace.package] version`
- the release notes and the change log
- `docs/acceptance/` — the acceptance record of the milestone
- `.github/workflows/ci.yml` — the jobs that must be green
- `THIRD_PARTY.md` — the final third-party inventory

**Mandatory steps**

1. `VERSION` and the workspace version must be identical; the structural
   gate checks it.
2. All CI jobs are green: Structure, Rust, Native engine, Licences, Security
   audit.
3. The milestone acceptance record exists, is signed by the roles of
   `QUALITY.md` section 12, and lists the known limitations.
4. No open S3 or S4 finding in the released scope.
5. The owner commits and tags the release.

**Gates**

the full CI pipeline on the release commit, plus the acceptance record

---

## I want to change the documentation

**Where**

- the root documents: `README.md`, `QUALITY.md`, `AGENTS.md`,
  `GLOSSARY.md`, `WHERE_TO_CHANGE.md`, `CONTRIBUTING.md`,
  `SECURITY.md`, `PRIVACY.md`, `THIRD_PARTY.md`
- `docs/` — the index lives in `docs/README.md`
- `docs/adr/`, `docs/cr/`, `docs/acceptance/`, `docs/design/`,
  `docs/project/`, `docs/audit/`
- `docs/legacy/` — the archived documentation of the previous application;
  it is read-only history and is never edited

**Mandatory steps**

1. A behaviour change updates the documentation in the same commit.
2. A file is written in one place; a second copy is a second source of truth
   and is removed.
3. Historical documents are corrected by a new record, never by rewriting the
   old one.

**Gates**

`make structure` for the structural references · a review of the changed
documentation by the Docs Lead
