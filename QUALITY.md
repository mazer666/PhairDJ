# PhairDJ Quality & Acceptance Model

A PhairDJ feature is not "done" because the happy path works once.
Every substantial feature is accepted across **seven dimensions**, and a feature is
only accepted when all seven are either satisfied or covered by a documented,
approved deviation.

## 0. Owner decisions in force

| Decision | Value |
|---|---|
| Project licence | AGPL-3.0-or-later |
| User interface | Plain Rust (iced) — no TypeScript, no web view |
| Platform order | macOS first, Linux second, Windows later |
| Repository documentation language | English |
| Topology | `core/`, `formats/`, `engines/`, `platform/`, `apps/` |

Quality identifiers used in this document:

| ID | Meaning |
|---|---|
| `QUAL-001` | Evidence-based acceptance |
| `QUAL-002` | Reproducible evidence |
| `QA-003` | No stubs, dummy implementations or mock simulations as accepted functionality |
| `CODE-001` | Hand-written source files: target ≤ 600 lines, hard maximum 900 lines |

**Identifier namespaces.** The identifiers of this document are the *quality gates* of the project; the identifiers of `REQUIREMENTS.md` are the *requirements*. The two namespaces overlap today: the requirement `QA-003` (determinism and golden-output tests) and the quality gate `QA-003` (no stubs as accepted functionality) are two different rules that share a name. Until the owner resolves this, the requirement baseline keeps its identifiers, and this document refers to its own rules only with the identifiers in the table above.

---

## 1. The evidence rules (binding, no exceptions)

These rules apply to every acceptance statement, every acceptance record, and
every report an agent produces.

**`QUAL-001` — No invented results.** A number that was not measured is not
written down. If a measurement does not exist, the report says
"not measured yet" and names what is missing. Placeholder values, "estimated"
figures without a method, and numbers copied from another project are
violations.

**`QUAL-002` — Evidence is reproducible.** Every acceptance claim names the
build (commit), the machine, the input material, the command that was run,
and where the raw result is stored. A claim that cannot be reproduced by a
second person on the same machine is not evidence.

**`QA-003` — Stubs are not functionality.** A feature is never accepted,
reported as implemented, or counted towards a milestone when it is backed by

- a stub, a placeholder, a `todo!`/`unimplemented!`/panic on purpose,
- a function that returns a fixed dummy value (for example a recorder that
  returns a constant identifier instead of capturing control events),
- a mock, a fake, or a simulated bridge where real execution is required,
- a hard-coded result instead of a computation.

Acceptance requires a **genuine native/embedded implementation that really runs**.
Several modules of this repository are still stubs and are therefore *not*
accepted functionality, no matter how complete their type signatures look —
the macro recorder, the CLAP/JavaScript/MCP plugin hosts, and parts of the
stem separation path are examples.

**Real-device acceptance.** Anything that depends on audio hardware, an audio
device driver, a real MIDI controller, or a real user interaction is accepted
**on real hardware** — a real machine with a real audio interface. Results from
a sandbox without an audio device are not acceptance evidence for
device-dependent behaviour; they may only be recorded as "not testable in
this environment".

**Budgets are targets, not measurements.** The tables in this document state
targets. Until a measurement exists in an acceptance record, a target must not
be reported as a result.

---

## 2. Functional acceptance

**Questions**

- Does the feature do exactly what the requirement says?
- Are the defined edge cases (empty library, missing file, no audio device,
  corrupt file, unplugged controller) handled with a defined outcome?
- Are error messages understandable and actionable for a DJ, not a developer?
- Is the visible state consistent with the real state of the engine?
- Does the behaviour survive a restart and a re-scan of the library?

**Evidence**

- acceptance scenarios (step, expected result, actual result)
- automated tests that exercise the behaviour
- manual exploratory notes where automation is unsuitable
- for behaviour that is new or changed: the requirement identifier from
  `REQUIREMENTS.md`

**Done means**

The scenario list passes, edge cases have a defined and implemented outcome,
and the behaviour is reproducible from a cold start.

---

## 3. Technical acceptance

**Questions**

- Does the implementation respect the layer boundaries
  (`core` → `formats` → `engines` → `platform` → `apps`) and the
  dependency rules enforced by `scripts/validate-repo.sh`?
- Are settings, limits and thresholds centralised in `config/` and read
  through `phairdj-core::config` instead of being hard-coded in a module?
- Does every new dependency have a licence and security review and an entry in
  `THIRD_PARTY.md`?
- Is the code free of stubs, dummy returns and mock simulations (`QA-003`)?
- Are the native boundary and the FFI surface honest: no C++ type leaks into
  the Rust API, and no Rust module bypasses the engine façade?
- Are error types precise, and is failure isolated to the failing subsystem?
- Do hand-written source files respect `CODE-001` (≤ 600 lines target,
  900 lines hard maximum)?
- Does every source file carry the `SPDX-License-Identifier: AGPL-3.0-or-later`
  header?
- Is the data model migration-safe (library schema version, cache formats)?

**Evidence**

- structural gate output (`make structure`)
- lint and test output (`make ci-rust`)
- dependency licence report (`make licenses`)
- review of the diff against the boundary rules

**Done means**

The structural, format, lint and test gates are green, the boundary rules are
respected, and no stub remains on the accepted path.

---

## 4. Performance acceptance

**Questions**

- Is audio latency inside the budget for the reference configuration?
- Does the user interface stay responsive while analysis, stem separation or
  a library scan runs in the background?
- Is memory bounded during a long session, with a large library and cached
  stems?
- Does the audio callback stay free of allocations, locks and blocking calls?
- Is the behaviour reproducible on the reference machine and on the slowest
  supported machine?

**Evidence**

- a reproducible benchmark with the command, the machine and the input stated
- the benchmark result stored with the milestone evidence
- for audio latency: a measurement on real hardware with the configured
  sample rate and buffer size
- for the UI: a recorded interaction trace or an observed frame rate on the
  reference machine

**Done means**

Every budget in section 9 has either a measured value that meets it, or a
recorded deviation (section 11). "Fast", "smooth" or "instant" without a
measurement are not acceptable statements.

---

## 5. Usability acceptance

**Questions**

- Can a DJ find the common action without a manual and without a tutorial?
- Is the default surface calm, with advanced controls available but not
  dominant?
- Is the number of steps for the main task competitive with professional DJ
  software?
- Are mistakes reversible, and is the way out of a modal state obvious?
- Does the interface behave correctly when a device is missing or a file
  disappears?

**Evidence**

- a task walkthrough with the step count
- a comparison against the professional products named in the requirement
  baseline
- visual review of the affected surface
- notes on error recovery

**Done means**

The main task is reachable in a comparable number of steps, and every state
the user can reach has a defined exit.

---

## 6. Accessibility acceptance

**Questions**

- Is every control reachable and operable with the keyboard alone?
- Is the focus order logical, and is the focused element always visible?
- Do the controls have accessible names, roles and states?
- Is the display usable with increased text size, high contrast and reduced
  motion?
- Are colour and level differences not the only carrier of information?
- Are audio cues (CUE, beat, error) mirrored visually or textually?

**Evidence**

- keyboard-only walkthrough of the accepted flow
- screen-reader pass with the platform's standard reader
- contrast and scaling review
- findings list with fixes or accepted deviations

**Done means**

The accepted flow is fully operable by keyboard, and no accessibility finding
of severity S2 or higher remains open.

---

## 7. Security & privacy acceptance

**Questions**

- Does the change introduce a new network access, and if so, is it opt-in and
  documented in `PRIVACY.md`?
- Does the change store new user data, and where is it stored and removed?
- Are plugin, MCP and script inputs treated as untrusted?
- Can malformed or hostile input (audio file, MIDI message, plugin, MCP tool
  call) crash the process or escape its boundary?
- Are temporary files minimised, permissioned and cleaned up?
- Does the change affect the threat model in `SECURITY.md`?

**Evidence**

- threat review for the changed path
- negative tests with malformed input
- inspection of the log output and of the files created on disk
- privacy review of every new persisted path

**Done means**

No new undeclared network access, no new undeclared persisted data, and the
negative tests pass.

---

## 8. Interoperability & data integrity acceptance

**Questions**

- Do the library database, the stem cache and the macro store survive an
  upgrade of the application?
- Does a track open correctly after a move or a rename, and does the library
  detect the change?
- Are unsupported or unknown data preserved instead of silently discarded?
- Do exported or shared artefacts (macros, keymaps, plugin bundles) open in
  other installations of the same version?
- Is user data preserved on a failed operation?

**Evidence**

- round-trip tests over the real data formats
- schema-version and migration checks
- an integrity check after a failed write or a crash

**Done means**

Data written by the accepted version can be read by it again after a restart,
and no operation destroys user data silently.

---

## 9. Performance budgets (targets — not measurements)

No value in this table has been measured yet. Each becomes a result only when
an acceptance record contains a measurement with method, machine and input.

| Metric | Target | How it is measured |
|---|---|---|
| Audio output latency (one-way, device) | < 10 ms | hardware loopback measurement on the reference machine |
| Round-trip control latency (MIDI/UI → audible) | < 20 ms | loopback with a real controller |
| UI frame rate during playback | 60 fps sustained at the configured target (`config/defaults.toml` → `[ui] target_fps`) | frame-time trace on the reference machine |
| UI responsiveness during analysis | no input delay longer than 100 ms | interaction trace during a stem job |
| Library scan | no freeze of the UI; progress visible | observation during a scan of a real library |
| Stem separation throughput | real-time factor documented per machine and per model | wall-clock measurement per model and per backend |
| Application start | documented baseline, then a fixed budget | cold start, measured after the budget is agreed |

Reference hardware is not fixed yet. Until it is, every measurement must state
the machine it was taken on, and the budget table stays a target list.

---

## 10. Severity levels

| Level | Meaning | Effect |
|---|---|---|
| **S0** | Cosmetic | noted, no effect on acceptance |
| **S1** | Minor inconvenience, safe workaround exists | may be accepted with a documented limitation |
| **S2** | Core workflow degraded or confusing | blocks acceptance of the affected feature |
| **S3** | Incorrect output, interoperability failure, serious performance regression | blocks the milestone |
| **S4** | Data loss, security bypass, crash, unrecoverable corruption | blocks everything; must be fixed before any release |

A milestone or release never ships with a known S4 issue, and never with an
open S3 issue in the accepted scope.

---

## 11. Deviations from an acceptance criterion

A deviation is a documented, approved gap — never a silent one.

**Process**

1. The acceptance record names the criterion, the observed result and the
   impact.
2. The deviation is classified with a severity from section 10.
3. An approver from section 12 accepts the deviation in writing, with the
   milestone in which it must be resolved.
4. The deviation is listed in the "Known limitations" section of the acceptance
   record and, when it affects the user, in the release notes.

**What is never a deviation**

- a stub, dummy or mock implementation presented as finished work (`QA-003`)
- a missing measurement replaced by an invented number (`QUAL-001`)
- a weakened acceptance criterion to make a build pass
- an S4 finding

**Weakening an acceptance criterion** (removing a scenario, relaxing a
threshold, narrowing a platform) is a change to the requirement baseline. It
requires a Change Request in `docs/cr/`, the approval of the Product &
Requirements Steward, and — when it affects a milestone gate — the approval of
the project owner. An agent may never make that change on its own.

---

## 12. Who accepts

| Scope | Prepared by | Approved by |
|---|---|---|
| A feature or a module | the role that owns the code (for example the Audio Engine Engineer) | QA Engineer for the evidence, Product & Requirements Steward for the behaviour |
| A behavioural change to an existing requirement | implementing role | Product & Requirements Steward + QA Engineer |
| A structural change (new crate, new layer dependency, new engine) | implementing role | Chief Architect + Security Engineer for the boundary and dependency question |
| A milestone | QA Engineer compiles the record | Chief Architect + Product & Requirements Steward + QA Engineer |
| A release | QA Engineer compiles the record | the project owner |

**Rules**

- The person who implemented a change does not sign its own acceptance
  evidence alone. Where one agent holds several roles, the review perspective
  of each role is still applied and recorded explicitly.
- The QA Engineer may block a milestone completion when evidence is missing.
- The Security Engineer may block a milestone when a finding of S2 or higher
  is open in the accepted scope.
- The Chief Architect may block a milestone when the boundary rules are broken.
- The project owner decides on deviations that change a committed milestone
  scope, and on releases.

---

## 13. Acceptance package per feature

Every accepted feature carries an acceptance record in `docs/acceptance/`,
written in the format defined by `docs/acceptance/README.md`. That document
defines how a record is written; this document defines what the evidence in
it must show. A record contains:

1. requirement IDs and the milestone
2. the build (commit) that was tested
3. the roles that prepared and approved the record
4. the seven dimension sections of this document, with the evidence for each
5. measured values for the performance budgets that apply, or an explicit
   "not measured" with the reason
6. the deviation list with approver and resolution milestone
7. the known limitations
8. the decision: accepted / rejected / accepted with documented limitation

Acceptance records are append-only evidence: they are corrected by a new
record, never by rewriting an old one.

---

## 14. Definition of accepted

A feature is accepted when:

- it is implemented for real, without stubs or dummy values (`QA-003`)
- its tests exist and pass, and the relevant gates are green
- the seven dimensions above have been answered with evidence
- the documentation that describes it is current
- the remaining limitations are written down and approved
- no acceptance criterion has been weakened without a Change Request

Anything less is "in progress" — and must be reported as in progress.
