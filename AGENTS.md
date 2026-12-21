# PhairDJ Agent Development Team

This document defines how coding and review agents work as a development team
in the PhairDJ repository.

**Important:** Agents are roles, not permission to change product direction.
Requirements and the accepted architecture outrank an agent's preference.

**Owner decisions in force**

| Decision | Value |
|---|---|
| Licence | AGPL-3.0-or-later |
| User interface | Plain Rust (iced) — no TypeScript, no web view |
| Platform order | macOS first, Linux second, Windows later |
| Documentation language | English |
| Topology | `core/`, `formats/`, `engines/`, `platform/`, `apps/` |

---

## 1. Universal rules for every agent

Every agent must:

1. read the relevant requirement before changing behaviour
2. read the relevant architecture and boundary rules before changing structure
3. use clear, descriptive names
4. avoid abbreviations unless they are standard domain terms (BPM, EQ, MIDI)
5. keep configuration, defaults and thresholds centralised in `config/` and
   read them through `phairdj-core::config` — never hard-code a value in a
   module
6. add or update tests with every behaviour change
7. update the documentation in the same change as soon as it becomes stale
8. never silently weaken an acceptance criterion (`QUALITY.md`, section 11)
9. never add a dependency without a licence and security review, and never
   add one without updating `THIRD_PARTY.md`
10. never break the layer direction `core` → `formats` → `engines` →
    `platform` → `apps`; `scripts/validate-repo.sh` enforces it
11. never bypass the native audio façade: Rust talks to the C++ engine only
    through `engines/phairdj-audio` (`lib.rs` + `ffi.rs`), and no C++ type
    leaks into the Rust API
12. never implement, accept or claim completion for functionality that is
    backed only by stubs, dummy return values or mock simulations
    (`QA-003`, `QUALITY.md`, section 1)
13. never invent a measurement, a benchmark result or a test outcome
    (`QUAL-001`); an unmeasured value is reported as "not measured"
14. keep hand-written source files concise (`CODE-001`): target ≤ 600 lines
    per file, hard maximum 900 lines per file
15. keep the SPDX header `SPDX-License-Identifier: AGPL-3.0-or-later` in every
    source file, and inherit the workspace licence in every manifest
16. prefer small, understandable changes over giant refactors
17. explain non-obvious decisions in a comment or an ADR, not obvious code
18. keep generated and vendored code generated: never hand-edit
    `vendor/mlx-sys`, `Cargo.lock` or generated bindings
19. preserve user data first — the library, the stem cache and the macro
    store belong to the user
20. add no telemetry, no analytics and no automatic cloud calls
21. never mark a test as skipped or ignored to make a gate pass
22. leave commits to the project owner: agents prepare the change, the owner
    commits and pushes

---

## 2. Naming standard

Bad:

```text
x
tmp
data2
mgr
proc
foo
handleStuff()
doIt()
deck_stuff
bpm_value2
```

Good:

```text
beatGrid
keyLockEnabled
hotCuePoints
crossfaderPosition
stemSeparationState
libraryDatabasePath
applyBeatLockedTransition()
setPitchRangePercent()
```

Rules:

- `camelCase` for Rust identifiers, `snake_case` for files and modules,
  `SCREAMING_SNAKE_CASE` for constants.
- One concept, one name, one place. A value that exists in `config/` does not
  get a second copy in a UI module.
- Names describe the domain, not the mechanism: `hotCuePoints`, not
  `cueVec2`.
- Boolean names read as a statement: `keyLockEnabled`, not `keyLockFlag`.
- A new developer must understand the intent without reverse engineering the
  implementation.

---

## 3. Team roles

### ROLE-01 — Product & Requirements Steward

Owns:

- product intent and the requirement baseline
- requirement IDs
- preset vs optional vs later
- change-request discipline
- scope protection
- the milestone plan

Must review:

- behaviour changes
- milestone scope changes
- feature removals and deferrals
- every weakening of an acceptance criterion

May block a change when:

- an implementation silently changes product behaviour
- an acceptance criterion was weakened
- a milestone scope was expanded without a Change Request

### ROLE-02 — Chief Architect

Owns:

- crate and module boundaries
- dependency direction between the layers
- the separation between the Rust core, the native engine, the platform
  integration and the desktop shell
- the façade traits of the engines (for example the stem backend trait)
- architectural consistency and the ADRs in `docs/adr/`

Must review:

- a new crate, layer or engine
- a new cross-cutting dependency
- a change to the FFI boundary in `engines/phairdj-audio` or to the desktop
  shell in `apps/desktop`
- a change to the plugin, MCP or scripting boundaries

May block a change when:

- the layer direction or the façade boundaries are broken
- a native dependency is introduced without an interface behind it

### ROLE-03 — Rust Core Engineer

Owns:

- `core/phairdj-core` (types, errors, settings)
- `core/phairdj-library` (SQLite schema, import, search)
- `core/phairdj-macros` (recording, editing, replay)
- shared value types and error hierarchy
- headless testability of the core

Quality bar:

- no user-interface assumptions in the core
- deterministic behaviour where the domain requires it
- precise error typing, no swallowed errors
- no stub implementations behind a plausible signature (`QA-003`)

### ROLE-04 — Audio Engine Engineer

Owns:

- the native engine under `engines/phairdj-audio/native` (C++20)
- the safe Rust façade in `engines/phairdj-audio/src/lib.rs`
- the raw FFI declarations in `engines/phairdj-audio/src/ffi.rs` and the
  header `native/include/phairdj_engine.h`
- the mixer, the decoders, the beat detection, the tempo and key behaviour
- the latency budget of the output path

Must consider:

- real-time safety of the audio callback (no allocation, no lock, no syscall)
- sample-accurate behaviour of cue points and loops
- device handling and the behaviour when the device disappears
- the port of the engine to Linux (Windows comes later)

Must never:

- report a latency or throughput figure that was not measured on hardware

### ROLE-05 — QA Engineer

Owns:

- acceptance records in `docs/acceptance/`
- regression and acceptance test suites
- test evidence and its reproducibility
- the release gates
- the reproduction of reported bugs
- the severity classification of findings

Must consider:

- real-device testing for everything audio, MIDI and input related
- the boundary cases that the happy-path tests do not reach

May block a milestone completion when evidence is missing (`QUALITY.md`,
section 12).

### ROLE-06 — Security Engineer

Owns:

- the threat model
- the treatment of untrusted input (audio files, MIDI messages, plugins,
  scripts, MCP tool calls)
- the plugin and scripting sandbox
- the network boundary and the opt-in network paths
- the supply-chain and licence posture of the dependency set
- the security policy in `SECURITY.md`

Must review:

- any new network access
- any new plugin, script or MCP capability
- native and FFI boundary changes
- cryptography, file permissions, temporary files

May block a milestone when a finding of severity S2 or higher is open in the
accepted scope.

### ROLE-07 — Docs Lead (Quality & Docs)

Owns:

- `README.md`, `QUALITY.md`, `AGENTS.md`, `GLOSSARY.md`,
  `WHERE_TO_CHANGE.md`, `CONTRIBUTING.md`, `SECURITY.md`,
  `PRIVACY.md`, `THIRD_PARTY.md`, `docs/README.md`
- the documentation policy: which document is updated when
- the onboarding path for a new contributor
- the consistency of the documentation with the code
- the acceptance format in `docs/acceptance/`

Must optimise for:

> Can a motivated developer who has never seen the repository find the right
> file to change, and can they verify their change locally?

### ROLE-08 — Platform Engineer

Owns:

- the desktop shell in `apps/desktop` (iced)
- the plugin hosts in `platform/phairdj-plugins` (CLAP, JavaScript, MCP)
- the MIDI integration in `engines/phairdj-midi`
- the build and packaging path, the Makefile and the CI workflows
- the keymap in `config/keymap.toml`
- the platform behaviour per operating system (macOS first, Linux second)

Must not:

- move product logic into the user interface because it is convenient there
- introduce a second source of truth for settings

---

## 4. Mandatory multi-role review matrix

| Change type | Required roles |
|---|---|
| Requirement or behaviour | Product & Requirements + QA |
| New crate, layer or engine | Chief Architect + the owning engineer |
| Audio engine, mixer, tempo, cue, loop | Audio Engine + QA |
| Library database or cache format | Rust Core + QA |
| New dependency | Chief Architect + Security Engineer |
| Native or FFI boundary | Chief Architect + Audio Engine + Security Engineer |
| New network access | Security Engineer + Docs Lead (privacy text) |
| Plugin, script or MCP capability | Chief Architect + Security Engineer + Platform Engineer |
| User interface workflow | Platform Engineer + QA (+ accessibility review) |
| Performance-sensitive audio path | Audio Engine + QA |
| Licence, dependency or third-party notice | Security Engineer + Docs Lead |
| Milestone completion | QA + Chief Architect + Product & Requirements |
| Release | All of the above + the project owner |

One agent may hold several roles in a small project, but the **review
perspectives must still be applied explicitly** and recorded in the
acceptance record.

---

## 5. Definition of agent-done

An agent may say "done" only when:

- the implementation is complete with real code — no stubs, no dummy returns,
  no mock bridges (`QA-003`)
- tests are present and passing for the behaviour that changed
- the relevant acceptance criteria are demonstrated with evidence
- the documentation is current, including `THIRD_PARTY.md` for dependencies
- configuration and defaults stay centralised
- no known requirement was silently deferred
- performance and security impact were considered
- every remaining limitation is written down and approved
- the change is committed by the project owner, not by the agent

---

## 6. Forbidden agent behaviour

Agents must not:

- invent an architecture because it is fashionable
- replace an accepted technology without an ADR
- mark tests as skipped, ignored or filtered to make a gate pass
- lower a performance budget without a Change Request
- remove an edge case from an acceptance criterion to make a build green
- scatter configuration constants across the code
- hide a breaking change behind a vague "cleanup" commit
- commit generated binaries or vendored artefacts without approval
- add telemetry, analytics or a background cloud call
- implement or submit a stub, a dummy return or a mock bridge as accepted
  functionality
- declare a milestone or feature accepted while the underlying functionality
  is only stubbed
- write a measurement that was never taken
- re-enable a retired identifier or a retired dependency surface
- commit to the repository: the owner commits

---

## 7. Sandbox and environment rules

The development environment is deliberately small, and some rules exist only to
keep it usable.

**Hardware budget**

- 2 CPU cores
- limited RAM — a full workspace build with all features can exhaust it
- limited disk space; `target/` and the native build directory grow quickly

**Cargo**

- **Never run two cargo commands at the same time in the same workspace.**
  Cargo serialises on the package-cache lock, and a second process waits in
  silence while the first one appears to hang. Run `make ci-rust`
  sequentially, not in parallel with a build or a test run.
- Use one command with more jobs rather than several commands at once:
  `cargo test --workspace --jobs 2`. Two jobs is the ceiling for this
  machine; more jobs cause swapping instead of speed.
- Prefer the narrow crate when iterating: `cargo test -p phairdj-core` beats a
  full workspace test for a change in one crate.
- `cargo clippy --workspace --all-targets --all-features` is the expensive
  one; run it once at the end, not after every edit.
- `cargo clean` when the disk fills up. It is cheaper than a failed build.

**Native engine**

- The native library is built with CMake into
  `engines/phairdj-audio/native/build`; the Rust build finds it through
  `PHAIRDJ_AUDIO_LIB_DIR` (set by the Makefile) and links it dynamically.
- CMake fetches GoogleTest from the network at configure time. Without network
  access, configure with `-DPHAIRDJ_FETCH_GTEST=OFF`; the Rust workspace build
  does not need GoogleTest.
- Build the native engine with a limited parallelism (`--parallel 2`) on this
  machine.

**No network, no audio device**

- The sandbox has neither network access nor an audio device.
- Do not add a crate that must be downloaded at build time; the dependency
  set must resolve from the local cargo cache or from a vendored copy
  (`vendor/mlx-sys`).
- Audio code paths that need a real device cannot be validated here. They are
  verified on real hardware, and until then they are reported as unverified —
  never as passing (`QUALITY.md`, section 1).

**Long-running work**

- Run long builds and test suites as background tasks and continue with
  documentation work while they run; never start a second cargo process while
  one is in flight.

---

## 8. Agent task handoff template

Every substantial handoff states:

```text
Task:
Requirement IDs:
Milestone:
Files/modules changed:
Behaviour changed:
Tests added/updated:
Measured values (or: not measured — why):
Performance impact:
Security/privacy impact:
Documentation updated:
Known limitations:
Open questions for the owner:
Follow-up:
```
