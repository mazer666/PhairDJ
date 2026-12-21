# PhairDJ — Project Plan

> The human-readable project planning document. It describes **how** the work in
> [`ROADMAP.md`](../../ROADMAP.md) is organised, staffed and controlled. The
> machine-readable twin is [`project/project.yaml`](../../project/project.yaml).

---

## 1. Scope of this document

| Question | Answered here |
|---|---|
| Which phases exist and what is in them? | §2 |
| What are the work packages? | §3 |
| What depends on what? | §4 |
| How much capacity do we assume? | §5 |
| How do we work in parallel without conflicts? | §6 |
| When is something "done"? | §7 |
| How often do we meet and report? | §8 |
| How do we handle a change of mind? | §9 |
| Which requirements belong to which milestone? | §10 |
| What is still open for the owner? | §11 |

The milestones M0–M8, their entry and exit criteria, the platform tracks and
the release ladder live in `ROADMAP.md`. The requirement baseline lives in
`REQUIREMENTS.md`, the quality model in `QUALITY.md`, the role model and the
review matrix in `AGENTS.md`. This document does not repeat them; it
describes the machinery around them.

---

## 2. Phases

Each phase corresponds to exactly one milestone. A phase ends when the
milestone exit criteria are met and the milestone acceptance record exists —
not when the code "feels finished" (`QUALITY.md` §14).

| Phase | Milestone | Focus | Main work areas | Owning role |
|---|---|---|---|---|
| P0 | M0 | Foundation, gates, licence, documentation | whole repository | ROLE-01, ROLE-02 |
| P1 | M1 | Shell and library | `apps/desktop`, `core/phairdj-library`, `core/phairdj-core` | ROLE-03, ROLE-08 |
| P2 | M2 | Audio engine, mixer, latency baseline | `engines/phairdj-audio` | ROLE-04 |
| P3 | M3 | Rust audio core (port) | `engines/phairdj-audio` | ROLE-04, ROLE-02 |
| P4 | M4 | Beatgrid, tempo, analysis | `engines/phairdj-audio`, `core/phairdj-library` | ROLE-03, ROLE-04 |
| P5 | M5 | Stems | `engines/phairdj-stems`, `engines/phairdj-audio` | ROLE-04, ROLE-08 |
| P6 | M6 | Macros and transitions | `core/phairdj-macros` | ROLE-03 |
| P7 | M7 | Lyrics, MIDI, plugin host, MCP bridge | `formats/phairdj-lyrics`, `engines/phairdj-midi`, `platform/phairdj-plugins` | ROLE-08, ROLE-06 |
| P8 | M8 | Packaging, releases, Windows track | CI, packaging, documentation | ROLE-02, ROLE-07 |

### 2.1 Phase rhythm

Every phase runs through the same five stages:

1. **Definition** — the exit criteria are re-checked against the requirement
   baseline, the requirement binding (§10) is confirmed by ROLE-01, and the
   acceptance record skeleton is opened.
2. **Construction** — work packages are executed in parallel work areas.
3. **Integration** — the work areas are merged, the full gate runs.
4. **Validation** — the measurements required by the exit criteria are taken
   on the reference hardware and filed in the acceptance record.
5. **Retrospective** — the risk register is updated, the next phase is sized.

---

## 3. Work packages

A work package is the smallest unit that is planned, assigned and reviewed. It
has exactly one owning role, produces one reviewable result, and names the
requirement identifiers it delivers (`AGENTS.md` §6, `DOC-006`).

| ID | Work package | Phase | Area | Depends on | Result |
|---|---|---|---|---|---|
| WP-00.1 | Repository topology and gate | P0 | project | — | `scripts/validate-repo.sh` covers topology, licences, identifiers, file length, version |
| WP-00.2 | CI pipeline | P0 | project | WP-00.1 | The five jobs green on `main` |
| WP-00.3 | Licence, notices and provenance | P0 | project | — | SPDX headers, `LICENSES/`, third-party notice, provenance note, licence job |
| WP-00.4 | Plan artefacts | P0 | project | — | Roadmap, YAML plan, plan, risks, decision log |
| WP-01.1 | Library schema and migrations | P1 | library | WP-00.1 | Versioned SQLite schema, migration test (LIB-004) |
| WP-01.2 | Import and scan | P1 | library | WP-01.1 | Idempotent folder scan, files stay in place (LIB-002, LIB-003) |
| WP-01.3 | Search and scale | P1 | library | WP-01.1 | Query API, p99 latency measurement (LIB-005, PERF-006) |
| WP-01.4 | Shell skeleton | P1 | ui | WP-00.1 | iced window, layout, no panic on start (UI-001) |
| WP-01.5 | Settings and configuration | P1 | ui | WP-01.1 | `config/` loading, schema validation, user overrides (CORE-006) |
| WP-01.6 | Diagnostics and data locations | P1 | platform | WP-01.5 | Diagnostics view, resolved paths, file permissions (DOC-004, SEC-004) |
| WP-02.1 | Engine facade and FFI boundary | P2 | audio | WP-01.4 | Safe Rust API over the native core, no leaking C type |
| WP-02.2 | Decks, transport, cue, loops | P2 | audio | WP-02.1 | DECK-001 … DECK-006, DECK-008 |
| WP-02.3 | Mixer and master chain | P2 | audio | WP-02.1 | Equaliser, filter, crossfader, limiter, panic mute (MIXER-001 … MIXER-007) |
| WP-02.4 | Device handling | P2 | audio | WP-02.1 | Hot-swap, buffer and sample-rate configuration (AUDIO-004, AUDIO-007) |
| WP-02.5 | Latency and CPU measurement | P2 | audio | WP-02.4 | Harness, latency table, CPU budget, the recorded C++ baseline |
| WP-02.6 | Realtime safety suite | P2 | qa | WP-02.2 | Allocator and lock traps, static check (QA-002, AUDIO-005) |
| WP-03.1 | Rust port of the device and decoder layer | P3 | audio | WP-02.5 | PortAudio-free device access, decoders in Rust |
| WP-03.2 | Rust port of deck, mixer and tempo | P3 | audio | WP-03.1 | The complete realtime path in Rust |
| WP-03.3 | Parity table and test migration | P3 | qa | WP-03.2 | One Rust counterpart per former C ABI function, former C++ tests in Rust |
| WP-03.4 | Removal of the native core | P3 | project | WP-03.3 | Native directory gone, no CMake in Makefile or CI (ADR-0004 §6.1) |
| WP-04.1 | Tempo detection | P4 | analysis | WP-02.5 | Detection with an evaluation report (BPM-001) |
| WP-04.2 | Beatgrid and manual override | P4 | analysis | WP-04.1 | Stored, versioned, overridable (BPM-002, BPM-003) |
| WP-04.3 | Phrase, key and energy | P4 | analysis | WP-04.1 | Section markers and the optional estimates (BPM-004 … BPM-006) |
| WP-04.4 | Waveform peaks | P4 | analysis, ui | WP-04.1 | Background peak extraction, cached (DECK-007) |
| WP-04.5 | Analysis queue and cache | P4 | analysis | WP-04.2 | Bounded queue, progress, retry, invalidation (LIB-009) |
| WP-05.1 | Inference backend | P5 | stems | WP-04.1 | Four stems, quality measurement (STEM-001) |
| WP-05.2 | Model handling | P5 | stems | WP-05.1 | Download, checksum, resume, cache, notice entry (STEM-003) |
| WP-05.3 | Job queue and stem cache | P5 | stems | WP-05.1 | Bounded queue, restart-safe, budgeted cache (STEM-005, STEM-006) |
| WP-05.4 | Stem mixing in the engine | P5 | audio | WP-05.1 | Eight parallel streams without underrun (MIXER-004) |
| WP-05.5 | Accelerated backend | P5 | stems | WP-05.1 | Functional on Apple Silicon or explicitly unavailable |
| WP-06.1 | Macro recorder and replay | P6 | macros | WP-02.3 | Recorded trajectory reproduced (MACRO-001, MACRO-004) |
| WP-06.2 | Macro store and migrations | P6 | macros | WP-06.1 | Plain documents, versioned, portable (MACRO-002, MACRO-008) |
| WP-06.3 | Beat anchoring and editing | P6 | macros | WP-06.1 | Beat-anchored replay, editor, override (MACRO-003, MACRO-006, MACRO-007) |
| WP-07.1 | Lyrics resolution and display | P7 | lyrics | WP-01.1 | Local sources first, disclosure, opt-in network (LYR-001 … LYR-004) |
| WP-07.2 | MIDI devices and keymap | P7 | midi | WP-02.2 | Enumeration, hot-plug, keymap, learn, soft takeover (MIDI-002 … MIDI-007) |
| WP-07.3 | Plugin host and watchdog | P7 | plugins | WP-03.2 | Host, scanner, failure isolation (PLUG-001, PLUG-002, PLUG-004) |
| WP-07.4 | Script sandbox and safe mode | P7 | plugins | WP-07.3 | Default-deny sandbox, escape corpus (PLUG-005, PLUG-006, SEC-006) |
| WP-07.5 | MCP bridge and audit | P7 | mcp | WP-07.3 | Curated tools, permissions, audit, rate limit (PLUG-007, PLUG-008, SEC-005) |
| WP-08.1 | Packaging per platform | P8 | platform | WP-08.4 | Installable artefacts per platform (PLATFORM-002, PLATFORM-003) |
| WP-08.2 | Signing, notarisation and SBOM | P8 | platform | WP-08.1 | Signed artefacts, SBOM per release (SEC-007) |
| WP-08.3 | Upgrade, rollback and checklists | P8 | platform, qa | WP-08.1 | Migration without data loss, manual checklist (QA-007, LIB-007) |
| WP-08.4 | Release documentation | P8 | project | WP-08.1 | Changelog, release notes, support matrix (DOC-001, DOC-005) |

**Rule:** a work package is closed only when its result is merged into
`main`, the gate is green, the tests exist and the documentation is current
(`AGENTS.md` §5).

---

## 4. Dependencies

### 4.1 Work package dependencies

```
WP-00.1 ──┬─> WP-00.2
           ├─> WP-00.3
           └─> WP-00.4
WP-00.1 ─> WP-01.1 ─> WP-01.2
                 │  └─> WP-01.3
                 ├─> WP-01.5 ─> WP-01.6
                 └─> WP-01.4
WP-01.4 ─> WP-02.1 ─┬─> WP-02.2 ─> WP-02.6
                   │  └─> WP-02.3
                   └─> WP-02.4 ─> WP-02.5
WP-02.5 ─> WP-03.1 ─> WP-03.2 ─> WP-03.3 ─> WP-03.4
WP-02.5 ─> WP-04.1 ─┬─> WP-04.2 ─> WP-04.5
                   │  ├─> WP-04.3
                   │  └─> WP-04.4
WP-04.1 ─> WP-05.1 ─┬─> WP-05.2
                   │  ├─> WP-05.3
                   │  ├─> WP-05.4
                   │  └─> WP-05.5
WP-02.3 ─> WP-06.1 ─┬─> WP-06.2
                   │  └─> WP-06.3
WP-01.1 ─> WP-07.1
WP-02.2 ─> WP-07.2
WP-03.2 ─> WP-07.3 ─┬─> WP-07.4
                   └─> WP-07.5
WP-08.4 ─> WP-08.1 ─┬─> WP-08.2
                   └─> WP-08.3
```

### 4.2 Critical path

The critical path is
`WP-00.1 → WP-01.4 → WP-02.1 → WP-02.4 → WP-02.5 → WP-03.1 → WP-03.2 → WP-03.4 → WP-08.1`.

Two consequences drive the planning:

1. **The audio path is on every critical path.** Work that touches the engine
   has the least schedule tolerance.
2. **The Rust port (M3) sits on the critical path.** Every engine feature
   added before the port makes the port more expensive. This is why ADR-0004
   gives the port its own milestone and a written exit criterion.

### 4.3 Cross-phase dependencies

| From | To | Nature |
|---|---|---|
| M2 baseline | M3 port | The Rust implementation is judged against the recorded C++ baseline (AC-M2-10, AC-M3-04) |
| M4 analysis | M5 stems | Both use the background execution and cache infrastructure |
| M5 stems | M6 macros | Macros are stem-aware |
| M2/M3 engine | M7 plugins | Plugins process audio inside the engine |
| M1 library | M8 upgrade | The database schema must migrate across releases |
| Every phase | M8 packaging | Version, changelog and release notes come from every phase |

---

## 5. Capacity assumption

> **Assumption, not fact.** The owner has not stated a team size. The numbers
> below are planning assumptions and are marked as such. They are re-checked
> at every milestone review; if the assumption is wrong, the milestone
> *sequence* stays valid and only the durations change.

| ID | Assumption |
|---|---|
| ASM-01 | 2–4 engineers covering the roles of `AGENTS.md` (ROLE-01 … ROLE-08), with at least one person able to work on the realtime audio path. |
| ASM-02 | Durations are relative weeks (W1 = the first week after M0 exit). No calendar start date exists. |
| ASM-03 | A milestone takes 4–8 weeks with the assumed team size. |

### 5.1 Capacity model per milestone

| Milestone | Assumed duration | Parallel work areas | Dominant role |
|---|---|---|---|
| M0 | 2–3 weeks | 1 | ROLE-02 |
| M1 | 4–5 weeks | 2 (library, shell) | ROLE-03, ROLE-08 |
| M2 | 6–8 weeks | 2 (engine, measurement) | ROLE-04, ROLE-05 |
| M3 | 6–8 weeks | 1–2 (port, parity) | ROLE-04, ROLE-02 |
| M4 | 4–5 weeks | 2 (analysis, library) | ROLE-03, ROLE-04 |
| M5 | 6–8 weeks | 2 (stems, engine mixing) | ROLE-04, ROLE-08 |
| M6 | 4–5 weeks | 2 (macros, UI) | ROLE-03 |
| M7 | 6–8 weeks | 2–3 (lyrics/MIDI, plugins/MCP) | ROLE-08, ROLE-06 |
| M8 | 4–6 weeks | 2 (packaging, release) | ROLE-02, ROLE-07 |

### 5.2 What changes with a different team size

| Team size | Effect |
|---|---|
| 1 engineer | Durations roughly double; the parallelism model collapses to one work area at a time. Milestone order and exit criteria stay unchanged. |
| 2 engineers | The baseline of this plan. Each milestone runs two work areas. |
| 3–4 engineers | A third work area is used only where the dependency graph allows (M1, M5, M7). Extra people do not shorten the critical path. |
| More than 4 | Not useful for this plan; the critical path dominates. Additional capacity should go into the measurement infrastructure and the Rust port. |

### 5.3 Key-person risk

No milestone is owned by a single person. Every critical work package has a
second reviewer, and every measurement procedure is written down so that it
can be repeated by somebody else. The review matrix in `AGENTS.md` §4 states
which perspectives must be applied even when one person holds several roles.
This is tracked as risk **R-010**.

---

## 6. Parallel work

### 6.1 Work areas

Parallel work happens between **work areas**, never inside one file tree that
two people edit at the same time.

| Work area | Paths | Owning role |
|---|---|---|
| WA-CORE | `core/**` | ROLE-03 |
| WA-AUDIO | `engines/phairdj-audio/**` | ROLE-04 |
| WA-ML-DEV | `engines/phairdj-stems/**`, `engines/phairdj-midi/**` | ROLE-08 |
| WA-FORMAT | `formats/**`, `platform/**` | ROLE-02, ROLE-08 |
| WA-UI | `apps/**` | ROLE-08 |
| WA-PROJECT | `project/**`, `docs/project/**`, `.github/**`, `scripts/**` | ROLE-02, ROLE-07 |

The dependency direction of the workspace (enforced by
`scripts/validate-repo.sh`) mirrors this: a work area may only depend on
work areas below it in the hierarchy `core → formats → engines → platform →
apps`.

### 6.2 Rules for parallel work

1. **One owner per work area per milestone.** The owner is responsible for the
   integration of their area into `main`.
2. **Branches are short-lived.** A branch lives at most one milestone phase and
   is merged continuously, not held until the end of the milestone.
3. **Merge order follows the dependency direction**: core → formats → engines
   → platform → apps. A merge that violates the direction is rejected by the
   structural gate.
4. **Interface changes come first.** When two work areas must cooperate, the
   interface change is merged into the lower layer *before* both sides start
   to use it. The lower layer never waits for the upper layer.
5. **No long-lived branches.** A branch older than one phase without a merge
   is escalated at the weekly review.
6. **One person merges, a second person reviews.** This keeps the gate result
   attributable and satisfies the review matrix of `AGENTS.md` §4.

### 6.3 Conflict avoidance

- Files longer than 400 lines are split before two people need to edit them
  (the hard maximum is 900 lines, the target is 600 — CORE-007).
- Settings, keymap and schema live in `config/`, not in code (CORE-006).
- No generated file is committed by hand; generation is part of the build.
- The environment allows only one Cargo process at a time; long builds run as
  background tasks while documentation work continues (`AGENTS.md` §7).

---

## 7. Definition of Done

### 7.1 Definition of done for a change

A change is done when **all** of the following hold (`AGENTS.md` §5):

- [ ] The behaviour is implemented behind the layer that owns it, respecting
      the dependency direction (CORE-005).
- [ ] The change names the requirement identifiers it implements or changes
      (`DOC-006`).
- [ ] It has a test. A new behaviour without a test is not done.
- [ ] `cargo fmt --all -- --check` is clean.
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      is clean.
- [ ] `cargo test --workspace --all-features` is green.
- [ ] `bash scripts/validate-repo.sh` is green.
- [ ] Every new source file carries the AGPL SPDX header.
- [ ] No file exceeds 600 lines (900 is the hard limit) (CORE-007).
- [ ] Public items carry rustdoc with their contract, error behaviour and
      thread-safety expectation; audio facade functions are classified as
      realtime-safe or not (DOC-003).
- [ ] The documentation that describes the behaviour is current in the same
      change.
- [ ] Any new dependency has a licence and security review and an entry in the
      third-party notice file (`AGENTS.md` §1).
- [ ] Where the change touches a milestone exit criterion, that criterion is
      re-run and the result is recorded.

### 7.2 Definition of done for a milestone

- [ ] All exit criteria of the milestone are met, each with its evidence
      artefact stored in the milestone acceptance record (`QUALITY.md` §13).
- [ ] All blocking gates are green on the tip of `main`.
- [ ] The platform tracks affected by the milestone are green for the
      platforms the release will be published for.
- [ ] The seven quality dimensions are answered with evidence for the scope of
      the milestone (`QUALITY.md` §2 … §8).
- [ ] Every measured value carries machine, method and command; a value that
      was not measured is written as "not measured yet" with the reason
      (`QUALITY.md` §1, QA-001).
- [ ] No feature of the milestone is backed by a stub, a dummy return or a mock
      bridge (QA-003).
- [ ] No finding of severity S2 or higher is open in the accepted scope
      (`QUALITY.md` §10).
- [ ] The risk register was reviewed; new risks are added with the next free
      `R-0NN` ID.
- [ ] The decision log was updated for every decision taken during the phase.
- [ ] The coverage table reflects the status of every requirement of the
      milestone (QA-006).
- [ ] The retrospective is written down: what slipped, why, what changes.

### 7.3 Definition of done for a release

- [ ] The trigger state of the release in the ladder (`ROADMAP.md` §4.3) is
      satisfied.
- [ ] Artefacts are signed and the SBOM is archived.
- [ ] The manual release checklist is executed and its results are recorded
      (QA-007).
- [ ] The upgrade path is tested from the previous release.
- [ ] `VERSION`, `Cargo.toml` and the changelog entry agree (DOC-005).
- [ ] The support matrix and the diagnostics view are updated.

---

## 8. Cadence and reporting

| Rhythm | Event | Output |
|---|---|---|
| Weekly | Work area sync (60 min) | Status of the work packages of the running phase, blockers, risks |
| Weekly | Gate run on `main` | The five CI jobs must be green; a red gate blocks merges |
| Per milestone | Milestone review (2 h) | Exit criteria status, evidence review, risk update, next milestone sizing |
| Per milestone | Retrospective (1 h) | What slipped and why; plan adjustments recorded in the decision log |
| Ad hoc | Change request | §9 |

**Reporting to the owner** happens at milestone reviews and on request. The
report contains: milestone status, exit criteria status with evidence
references, risk status, open decisions and open questions.

---

## 9. Change requests

A change request is any change to a milestone scope, an exit criterion, a
release trigger, a requirement threshold or a non-goal. It is not a bug fix
and not a refactoring. The rules of `AGENTS.md` §6 apply: a performance
budget may not be lowered without a change request, and an acceptance criterion
may not be weakened without one.

### 9.1 Procedure

1. **Request** — written, with the reason and the expected user-visible
   effect. One paragraph is enough.
2. **Impact analysis** — the requester names the affected milestones, work
   packages, requirement identifiers and risks, and states whether the
   critical path (§4.2) is affected.
3. **Decision** — the owner accepts, rejects or defers. A deferral names the
   condition under which the request is reconsidered.
4. **Log** — an entry in `docs/project/DECISION-LOG.md` records the decision,
   the rationale and the consequence.
5. **Plan update** — `ROADMAP.md`, `project/project.yaml` and this document
   are updated in the same change as the decision entry.

### 9.2 Rules

- A change to an exit criterion invalidates the milestone exit for that
  criterion. The criterion must be re-run before the milestone can exit again.
- A change to a requirement threshold requires a new baseline version in
  `REQUIREMENTS.md` and an update of the coverage table in the same commit
  (`REQUIREMENTS.md` §18).
- A change that introduces a *Preset* requirement must name the milestone that
  will deliver it.
- A change that introduces an *Optional* requirement may be accepted without a
  milestone, but then the requirement stays unimplemented and is recorded as
  such in the coverage table.
- A change that touches a *Later* requirement is accepted only with an
  explicit note that it is not planned.
- A change to a non-goal requires a decision-log entry; it is never a silent
  addition.
- Emergency fixes (data loss, crash, security) bypass the procedure, but the
  decision is logged afterwards.

### 9.3 Non-goals

The list of things we deliberately do not build is in `ROADMAP.md` §9 and in
`REQUIREMENTS.md` §3.2. A proposal to build one of them is a change request
like any other, and CORE-004 requires that no stub for a non-goal enters the
codebase.

---

## 10. Requirement binding per milestone

The binding below is the planner's proposal. The authoritative status of every
requirement lives in `docs/acceptance/REQUIREMENT-COVERAGE.md`; the binding
here answers a different question: **which milestone delivers which
requirement**. It is confirmed by the Product & Requirements Steward (ROLE-01)
in the definition phase of each milestone.

| Milestone | Requirement prefixes | Notable individual requirements |
|---|---|---|
| M0 | CORE, QA-004, SEC-007, DOC-002, DOC-003, DOC-006, PLATFORM-001, PLATFORM-006 | CORE-005, CORE-007, CORE-008 |
| M1 | LIB, UI-001, UI-002, UI-008, CORE-003, CORE-006, PLATFORM-007, SEC-004, PERF-004, PERF-006, DOC-004 | LIB-004, LIB-007, CORE-006 |
| M2 | AUDIO (except AUDIO-009), DECK, MIXER (except MIXER-004), PERF-001 … PERF-003, PERF-005, PERF-008, PERF-009, QA-002, QA-003, PLATFORM-005 | AUDIO-003, AUDIO-005, MIXER-003, QA-002 |
| M3 | The Rust replacement of the AUDIO and DECK path, PERF-001, PERF-002, PERF-008, QA-002, QA-003, PLATFORM-005, PLATFORM-006 | ADR-0004 §6 |
| M4 | BPM, LIB-009, DECK-007, PERF-001, PERF-008, QA-003 | BPM-001, BPM-002, BPM-007 |
| M5 | STEM, MIXER-004, PERF-007 | STEM-001, STEM-003, STEM-006, MIXER-004 |
| M6 | MACRO | MACRO-002, MACRO-003, MACRO-004, MACRO-007 |
| M7 | LYR, MIDI, PLUG (except PLUG-003), UI-005, UI-006, SEC-003, SEC-005, SEC-006 | PLUG-001, PLUG-004, SEC-005 |
| M8 | PLATFORM (except PLATFORM-008), SEC-007, DOC-001, DOC-005, DOC-006, QA-005, QA-006, QA-007, PERF-009 | PLATFORM-002, PLATFORM-003, QA-006, QA-007 |

Requirements that no milestone delivers yet — AUDIO-009, UI-003 … UI-007,
PLUG-003 — are either *Optional* or are assigned in the definition phase of a
milestone. A requirement may not stay unplanned without a decision-log entry.

---

## 11. Open items for the owner

| # | Question | Why it blocks something | Needed by |
|---|---|---|---|
| Q1 | Team size, roles and hours per week (assumption ASM-01) | The durations in §5.1 and the owner roles in `RISKS.md` | Immediately |
| Q2 | Project start date (assumption ASM-02) | All calendar dates | Immediately |
| Q3 | Which machines are the reference machines (assumption ASM-04) | Every measurement; `QUALITY.md` §9 states that the reference hardware is not fixed yet | Before M2 |
| Q4 | Which requirements are *Preset* for 1.0.0 | The 1.0.0 gate AC-M8-07 | Before M8 |
| Q5 | macOS signing and notarisation identities | AC-M8-02 | Before M8 |
| Q6 | Is a shipped (deprecated) C++ audio core acceptable for 1.0.0? | ADR-0004 §7 and the release ladder; the 1.0.0 acceptance record must state it | Before M3 |
| Q7 | Is the name "PhairDJ" cleared for use and distribution? | Packaging, release notes, plugin metadata | Before M8 |
| Q8 | Are the plugin host and the MCP bridge confirmed to ship disabled by default? | AC-M7-11, SEC-005, SEC-006 | Before M7 |
| Q9 | Is a second native backend (for example a Rust-native device layer) part of M3 or a separate decision? | The port scope of ADR-0004 | Before M3 |

Questions with no answer keep the affected criteria in the state `open`. The
milestone in question cannot exit with an open criterion that has a numeric
threshold (`QUALITY.md` §14).
