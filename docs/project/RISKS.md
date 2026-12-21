# PhairDJ — Risk Register

> The risk register of the PhairDJ project. Each risk has an ID that is used
> in [`ROADMAP.md`](../../ROADMAP.md) (milestone risk lists),
> [`project/project.yaml`](../../project/project.yaml) (`risk_register`)
> and [`PLAN.md`](PLAN.md).

---

## 1. How to read this register

| Field | Meaning |
|---|---|
| **ID** | Stable identifier `R-0NN`. Never reused, never renumbered. |
| **Description** | What can go wrong, in causal terms. |
| **Likelihood** | low / medium / high — probability that the risk materialises within the project horizon. |
| **Impact** | low / medium / high / critical — damage if it materialises. |
| **Severity** | Derived: critical > high > medium > low. Decides the review cadence. |
| **Early warning** | The observable signal that the risk is becoming real. This is the most important column: it must be observable without a subjective judgement. |
| **Countermeasure** | What we do about it — either to prevent it or to limit the damage. |
| **Owner** | The role that watches the early warning and triggers the countermeasure. |
| **Status** | open / monitoring / mitigating / occurred / closed. |
| **Review trigger** | The event that forces a re-assessment. |
| **Related requirements** | The requirement identifiers whose failure this risk would cause. |

**Owner roles** (not yet assigned to people - see open item Q1 in `PLAN.md` section 11): ROLE-01 Product & Requirements Steward, ROLE-02 Chief Architect, ROLE-03 Rust Core Engineer, ROLE-04 Audio Engine Engineer, ROLE-05 QA Engineer, ROLE-06 Security Engineer, ROLE-07 Docs Lead, ROLE-08 Platform Engineer.
*ML lead*, *UI lead*, *Requirements owner*, *Release manager*.

**Cadence:** every risk with severity *high* or *critical* is reviewed at every
milestone review. Risks with severity *medium* are reviewed at the milestone
review at least once per two milestones. Risks with severity *low* are reviewed
when something else changes.

The severity of a risk here describes the damage to the project plan. The severity of a *finding* in the product is classified separately in `QUALITY.md` section 10 (S0 to S4); a finding of severity S2 or higher blocks a milestone.

**Severity scale and response:**

| Severity | Response |
|---|---|
| critical | Named owner, countermeasure started immediately, reported at every weekly sync. |
| high | Named owner, countermeasure scheduled inside the current milestone. |
| medium | Owner assigned, countermeasure scheduled inside the next milestone. |
| low | Monitored; acted on when the early warning appears. |

---

## 2. Summary

| ID | Risk | Severity | Owner | Status |
|---|---|---|---|---|
| R-001 | Licence interaction with AGPL-3.0-or-later | high | ROLE-01 + ROLE-06 | open |
| R-002 | Native C++ audio engine unstable on real devices | high | ROLE-04 | open |
| R-003 | Latency budget unreachable | high | ROLE-04 | monitoring |
| R-004 | Stem models unavailable, too slow or licence-encumbered | medium | ROLE-08 | open |
| R-005 | Platform drift between macOS, Linux and later Windows | medium | ROLE-02 | open |
| R-006 | Insufficient performance on laptops | high | ROLE-04 + ROLE-08 | monitoring |
| R-007 | Third-party plugin licences conflict with AGPL | medium | ROLE-01 | open |
| R-008 | Maintenance load exceeds team capacity | medium | ROLE-02 | open |
| R-009 | Release signing and notarisation unavailable in time | medium | ROLE-02 + ROLE-07 | open |
| R-010 | Team capacity and key-person dependency | medium | ROLE-01 | open |
| R-011 | Documentation drift | low | ROLE-02 | monitoring |
| R-012 | Insufficient test coverage of the hardware paths | high | ROLE-04 | open |
| R-013 | Library data loss (database or user files) | critical | ROLE-02 | monitoring |
| R-014 | Scope creep from the competitive reference product | medium | ROLE-01 | open |

---

## 3. Risk details

### R-001 — Licence interaction with AGPL-3.0-or-later

| Field | Value |
|---|---|
| **Description** | A dependency, a model or a plugin turns out to be incompatible with distributing the application under AGPL-3.0-or-later, forcing a licence change, a removal or a redesign late in the project. |
| **Likelihood** | medium |
| **Impact** | critical |
| **Severity** | critical |
| **Early warning** | `cargo deny check licenses` reports a new unapproved licence; a model or plugin ships under a non-commercial or field-of-use restriction; a dependency requires a commercial licence. |
| **Countermeasure** | The `Licences` CI job runs on every push and blocks a merge. `deny.toml` keeps an explicit allow-list. Every new dependency is licence-checked *before* it is adopted, not after. Models are fetched at runtime (ASM-07) so that redistribution questions are avoided. Any licence question that reaches the owner is answered with a decision-log entry before the dependency is used. |
| **Owner** | ROLE-01 + ROLE-06  |
| **Related requirements** | CORE-001, SEC-007, DOC-006 |
| **Status** | open |
| **Review trigger** | A new dependency enters the lockfile; a model or plugin is added; the licence policy is questioned. |

### R-002 — Native C++ audio engine unstable on real devices

| Field | Value |
|---|---|
| **Description** | The provisional C++ engine works in CI but fails on real hardware: dropouts, device incompatibilities, crashes after long sessions. Because it is FFI code, a fault can take the whole application down. |
| **Likelihood** | medium |
| **Impact** | high |
| **Severity** | high |
| **Early warning** | Underrun counters grow during a session; the engine test suite fails on a self-hosted runner but not in CI; crash reports cluster around device handling. |
| **Countermeasure** | The native engine is explicitly provisional and is removed via the exit criteria of M3 (AC-M3-01 … AC-M3-05, ADR-0004 §6). Until then: the engine runs in a separate failure domain where possible, panics in the callback path are converted into a logged error rather than a process abort, and the 4-hour session test (AC-M2-05) runs on every milestone that touches the engine. |
| **Owner** | ROLE-04  |
| **Related requirements** | AUDIO-005, AUDIO-007, PLATFORM-005 |
| **Status** | open |
| **Review trigger** | Every milestone that touches `engines/phairdj-audio`; any increase in the underrun counter. |

### R-003 — Latency budget unreachable

| Field | Value |
|---|---|
| **Description** | The round-trip latency target (≤ 10 ms at 44.1 kHz / 128 samples) cannot be reached on the reference machines, which would change the product's fundamental feel and the requirements around it. |
| **Likelihood** | medium |
| **Impact** | high |
| **Severity** | high |
| **Early warning** | The measurement in M2 produces values close to the target; buffer sizes larger than 128 are needed to avoid dropouts; the mixer shows audible delay in the A/B comparison. |
| **Countermeasure** | Measure early and often: the latency harness is the first work package of M2 and produces the baseline table before any feature is added. The buffer size is user-configurable (AC-M2-04), so a slower machine can trade latency for stability. The requirement text stays metric-based so that the target can be renegotiated by the owner with evidence rather than by assertion. |
| **Owner** | ROLE-04  |
| **Related requirements** | AUDIO-003, PERF-001 |
| **Status** | monitoring |
| **Review trigger** | The first published latency measurement; any request to change the target. |

### R-004 — Stem models unavailable, too slow or licence-encumbered

| Field | Value |
|---|---|
| **Description** | The separation model cannot be obtained, runs too slowly on the target hardware, or its licence forbids the intended use, so stems are not a shippable feature. |
| **Likelihood** | medium |
| **Impact** | high |
| **Severity** | high |
| **Early warning** | The model download fails checksum verification; the separation of a 5-minute track exceeds the accepted duration on the reference machine; the licence text restricts commercial use. |
| **Countermeasure** | ONNX is the cross-platform baseline and MLX is an optional accelerator (ASM-06); if MLX never lands, the feature still ships. Models are fetched at runtime with checksum verification and a resumable download, so a model change is a configuration change, not a release. The quality metric and threshold are defined in the requirement baseline (STEM-001) before the implementation (EC-M5-03), so "good enough" is a decision, not an accident. |
| **Owner** | ROLE-08  |
| **Related requirements** | STEM-001, STEM-003, STEM-004 |
| **Status** | open |
| **Review trigger** | Model selection; any change to the model download flow; the first quality measurement. |

### R-005 — Platform drift between macOS, Linux and later Windows

| Field | Value |
|---|---|
| **Description** | Behaviour, performance or buildability differ between platforms, so a feature works on one platform and is broken or missing on another. The later Windows track multiplies the surface. |
| **Likelihood** | high |
| **Impact** | medium |
| **Severity** | medium |
| **Early warning** | A milestone exit criterion passes on one platform only; the same bug report arrives from two platforms with different behaviour; CI is green on Linux while the macOS runner fails. |
| **Countermeasure** | Separate platform tracks with their own exit criteria (`ROADMAP.md` §5); shared logic lives in the lower layers so that platform-specific code stays minimal; the native engine job already runs on both macOS and Linux; the Windows track has an explicit start condition and a written plan before any code is written. |
| **Owner** | ROLE-02  |
| **Related requirements** | PLATFORM-001, PLATFORM-004 |
| **Status** | open |
| **Review trigger** | Every milestone; the start of the Windows track. |

### R-006 — Insufficient performance on laptops

| Field | Value |
|---|---|
| **Description** | On a typical laptop the system cannot play two decks with stems, run background analysis and keep the UI responsive at the same time. |
| **Likelihood** | medium |
| **Impact** | high |
| **Severity** | high |
| **Early warning** | Underruns during the 8-stream test; the UI stutters while analysis runs; the reference machine is much faster than the user-reported hardware. |
| **Countermeasure** | Analysis, separation and model downloads run in the background by design and are never on the audio thread (AC-M2-08, AC-M4-05, AC-M5-05); the underrun counter is the standard evidence in M2–M6; the reference machines are ordinary mid-range laptops (ASM-04), not workstations; degradation is a supported state — the UI reports the reduced capability instead of degrading silently. |
| **Owner** | ROLE-04 + ROLE-08  |
| **Related requirements** | PERF-002, PERF-007, PERF-009, STEM-004 |
| **Status** | monitoring |
| **Review trigger** | The 4-hour session test; the 8-stream test; every user report about performance on unspecified hardware. |

### R-007 — Third-party plugin licences conflict with AGPL

| Field | Value |
|---|---|
| **Description** | A hosted CLAP plugin or script carries a licence that forbids hosting inside an AGPL application, or its terms impose obligations we cannot meet. |
| **Likelihood** | medium |
| **Impact** | medium |
| **Severity** | medium |
| **Early warning** | A plugin in the test corpus carries a restrictive licence; a user asks whether a specific plugin is supported; a plugin vendor states a redistribution restriction. |
| **Countermeasure** | Plugins are loaded at runtime and never linked or redistributed, so the application does not distribute them; the supported plugin set is documented by licence category; the M7 threat model covers the boundary explicitly; plugins are off by default in the shipping configuration. |
| **Owner** | ROLE-01  |
| **Related requirements** | PLUG-001, CORE-001, SEC-007 |
| **Status** | open |
| **Review trigger** | Publication of the M7 threat model; the addition of a plugin to the documentation. |

### R-008 — Maintenance load exceeds team capacity

| Field | Value |
|---|---|
| **Description** | The feature set (analysis, stems, macros, lyrics, MIDI, plugins, MCP, three platforms) demands more maintenance than a small team can sustain, especially after 1.0.0. |
| **Likelihood** | medium |
| **Impact** | medium |
| **Severity** | medium |
| **Early warning** | Milestones consistently overrun their assumed duration; work packages remain open across two milestones; the number of open risks of severity high grows. |
| **Countermeasure** | `Optional` and `Later` requirements are not scheduled; plugins and MCP ship disabled by default; the Windows track has a start condition rather than a date; `PLAN.md` §5 states how the plan changes with team size; the risk register forces a re-prioritisation at every milestone review. |
| **Owner** | ROLE-02  |
| **Related requirements** | PLUG-003, PLUG-005, PLATFORM-008 |
| **Status** | open |
| **Review trigger** | Every milestone review; any overrun of more than two weeks. |

### R-009 — Release signing and notarisation unavailable in time

| Field | Value |
|---|---|
| **Description** | Signing identities, the macOS notarisation account or the Linux package signing key are not available, so releases cannot be published as planned. |
| **Likelihood** | medium |
| **Impact** | medium |
| **Severity** | medium |
| **Early warning** | The signing question is still unanswered when P8 starts; the owner has not supplied identities; the verification step fails during a dry run. |
| **Countermeasure** | The signing dependency is an owner action item tracked as Q8 in `PLAN.md` §11 and must be answered before P8 starts; the packaging work packages produce unsigned artefacts first, so that only the signing step is left; the release ladder allows alpha builds without signatures for internal use. |
| **Owner** | ROLE-02 + ROLE-07  |
| **Related requirements** | PLATFORM-002, PLATFORM-003, SEC-007 |
| **Status** | open |
| **Review trigger** | The start of P8; any change of the release date. |

### R-010 — Team capacity and key-person dependency

| Field | Value |
|---|---|
| **Description** | A single person holds critical knowledge (typically the audio engine) and is unavailable, or the project is staffed below the assumption, which stalls a critical-path work package. |
| **Likelihood** | medium |
| **Impact** | medium |
| **Severity** | medium |
| **Early warning** | A work package has no second reviewer; a measurement procedure is known only to one person; a milestone is blocked by a single work package for more than one week. |
| **Countermeasure** | No milestone is owned by one person; every measurement procedure is written down; the work area model (`PLAN.md` §6) gives every area a second reviewer; the risk register and the decision log keep institutional memory outside the people. |
| **Owner** | ROLE-01  |
| **Related requirements** | QA-005, DOC-002 |
| **Status** | open |
| **Review trigger** | Any change of team composition; a milestone blocked by a single person. |

### R-011 — Documentation drift

| Field | Value |
|---|---|
| **Description** | The documentation describes a product that does not exist: stale licence statements, an outdated repository layout, requirements without acceptance criteria, a README that contradicts the workspace. The repository already contains such contradictions (the README still describes a Tauri/TypeScript frontend and a different licence than the workspace uses). |
| **Likelihood** | high |
| **Impact** | low |
| **Severity** | low |
| **Early warning** | A document mentions a file, a command or an identifier that does not exist; a retired identifier reappears outside `docs/legacy`; the area-to-requirement table in `PLAN.md` §10 is still empty. |
| **Countermeasure** | The structural gate checks retired identifiers, the absence of TypeScript and the file length limits; every milestone has a documentation check in its definition of done; the decision log is the single place where changes are recorded; the `docs/legacy/` archive is explicitly marked as non-binding so that it cannot be mistaken for the specification. |
| **Owner** | ROLE-02  |
| **Related requirements** | DOC-001, DOC-003, CORE-008 |
| **Status** | monitoring |
| **Review trigger** | Every milestone review; any change to the repository layout. |

### R-012 — Insufficient test coverage of the hardware paths

| Field | Value |
|---|---|
| **Description** | The parts that can only be tested on real hardware (audio devices, MIDI controllers, model inference) are covered by manual testing only, so regressions are found by users. |
| **Likelihood** | high |
| **Impact** | high |
| **Severity** | high |
| **Early warning** | A milestone exits without a named hardware test; a criterion is closed with a verbal confirmation; the number of manual-only criteria grows across milestones. |
| **Countermeasure** | Every hardware-dependent criterion names its measurement procedure and its artefact; the `G-MEASUREMENT` gate in `project/project.yaml` makes hardware evidence a blocking condition, not a nice-to-have; the reference machines are fixed and documented; CI keeps the parts that *can* be automated automated (native build, unit tests, golden files). |
| **Owner** | ROLE-04  |
| **Related requirements** | QA-001, QA-002, QA-005 |
| **Status** | open |
| **Review trigger** | Every milestone review; every milestone that touches the audio path. |

### R-013 — Library data loss (database or user files)

| Field | Value |
|---|---|
| **Description** | A migration, an import run or a failed write destroys the user's library database or the analysed data — the only copy, because there is no cloud. |
| **Likelihood** | low |
| **Impact** | critical |
| **Severity** | critical |
| **Early warning** | A migration runs without a preceding backup; the schema version changes without a migration test; an import writes directly into the live database. |
| **Countermeasure** | The schema is versioned and every migration has a test (AC-M1-07); a backup of the database is written before a migration runs; imports write through a transaction and are idempotent (AC-M1-02); the upgrade path with a rollback procedure is tested before a release (AC-M8-06); a recovery procedure for a corrupted database is documented. |
| **Owner** | ROLE-02  |
| **Related requirements** | LIB-004, LIB-007, CORE-003 |
| **Status** | monitoring |
| **Review trigger** | Any schema change; any change to the import path; the upgrade test before a release. |

### R-014 — Scope creep from the competitive reference product

| Field | Value |
|---|---|
| **Description** | The scope of the professional DJ product category pulls the project into features that were explicitly excluded (video, streaming, cloud, mobile), which inflates the plan and delays 1.0.0. |
| **Likelihood** | medium |
| **Impact** | medium |
| **Severity** | medium |
| **Early warning** | Feature discussions reference the reference product's feature list rather than our non-goal list; a change request arrives without a user-visible rationale; the non-goal list is edited instead of the roadmap. |
| **Countermeasure** | The non-goal list is part of the roadmap (`ROADMAP.md` §9) and is changed only through the change-request procedure (`PLAN.md` §9); priorities `Preset` / `Optional` / `Later` keep the backlog honest; a proposal must state the user-visible effect and the milestone that would deliver it. |
| **Owner** | ROLE-01  |
| **Related requirements** | CORE-004 |
| **Status** | open |
| **Review trigger** | Every change request; every milestone review. |

---

## 4. New risks

New risks are added with the next free `R-0NN` ID, never by renumbering.
Every new risk gets: description, likelihood, impact, early warning,
countermeasure, owner role, status and review trigger. A risk without an early
warning is not accepted — it cannot be watched.

---

## 5. Review log

| Date | Reviewed by | Changes | Next review |
|---|---|---|---|
| 2026-12-21 | Project planning (initial register) | Initial 14 risks created from the milestone analysis | At the M0 exit review |
