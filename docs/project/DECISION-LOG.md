# PhairDJ — Decision Log

> The decision log of the PhairDJ project. It records **what** was decided,
> **why**, and **what follows from it**. Architecture decisions that shape the
> crate boundaries live as ADRs in `docs/adr/`; this log covers the product,
> the plan and the process.

---

## 1. How this log works

| Field | Meaning |
|---|---|
| **ID** | `D-000N`, running number, never reused. |
| **Date** | The date the decision was taken. |
| **Status** | *Accepted* (decided and binding) or *Proposed* (planning recommendation, awaiting owner confirmation). |
| **Decision** | One sentence in the active voice: what the rule is. |
| **Rationale** | Why this and not the obvious alternative. |
| **Consequence** | What changes in the project because of it — including what becomes harder. |
| **Affected** | Requirement identifiers, milestones, artefacts, ADRs and risk IDs. |
| **Superseded by** | Filled in when a later decision replaces this one. The old entry stays in the log. |

**Rules:**

1. A decision is recorded when it is taken, not when it is implemented. An
   unimplemented decision is still binding.
2. A *Proposed* entry becomes *Accepted* when the owner confirms it. Until
   then, the affected plan items carry the assumption marker.
3. Changing a decision means adding a new entry that supersedes the old one.
   Editing an old entry in place is not allowed — the history is the value.
4. Every entry names a consequence. A decision without a consequence is a
   slogan.

---

## 2. Decisions

### D-0001 — Licence: AGPL-3.0-or-later

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (owner) |
| **Decision** | PhairDJ is distributed under AGPL-3.0-or-later; every source file carries the SPDX header and every crate inherits the workspace licence. |
| **Rationale** | The product is a professional tool that others will extend and integrate. AGPL guarantees that modifications remain open and that the licence travels with the binary. It matches the host-and-plugin model, in which the application hosts proprietary third-party plugins without linking them. |
| **Consequence** | The licence audit is a blocking CI job. Every new dependency is licence-checked *before* it is adopted, not afterwards. The plugin boundary must stay a runtime boundary: linking a plugin statically would create a distribution obligation. A component with an incompatible licence has to be replaced, not worked around. The third-party notice file has to list every bundled component. |
| **Affected** | CORE-001, SEC-007, DOC-006; M0, M7, M8; R-001, R-007; ADR-0003; `LICENSE`, `LICENSES/`, `deny.toml`, `Cargo.toml` |

### D-0002 — Workspace topology: core, engines, formats, platform, apps

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (owner) |
| **Decision** | The workspace is split into five layers — `core/`, `engines/`, `formats/`, `platform/`, `apps/` — with a strictly downward dependency direction enforced by the structural gate. |
| **Rationale** | The dependency direction makes the realtime core testable without the interface, keeps the format layer free of platform I/O, and confines operating-system knowledge to the platform layer. The gate turns the rule into a fact instead of a convention. |
| **Consequence** | New code must be placed in the layer that owns the concern; changing the layer of a feature later requires a decision-log entry. The retired top-level directories (`crates/`, `native/`, `tools/`) must not come back. |
| **Affected** | CORE-005; M0; ADR-0002; `Cargo.toml`, `scripts/validate-repo.sh` |

### D-0003 — The user interface is implemented entirely in Rust

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (owner) |
| **Decision** | The desktop application is built with iced; there is no TypeScript, no JavaScript bundle and no web view. |
| **Rationale** | One language, one build system, one dependency and licence audit. The interface reacts to audio state at frame rate, which argues for direct data flow instead of a serialisation boundary. It also removes the largest source of drift between documentation and product. |
| **Consequence** | The interface layer cannot be separated from the release cycle, and every interface change requires a Rust build. Third-party front-end components are not available; the visual language is implemented from scratch. The gate rejects any tracked TypeScript file. |
| **Affected** | UI-001; M1–M7; ADR-0005; R-008, R-011; `apps/desktop` |

### D-0004 — Platform order: macOS and Linux first, Windows later

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (owner) |
| **Decision** | macOS is the primary platform, Linux follows as the second platform, and Windows is a separate track that starts only after the first two are green. |
| **Rationale** | Two platforms are enough to prove the architecture and to keep the maintenance surface honest. The native engine already builds on both. macOS carries the reference hardware and the accelerated inference path; Linux proves that the product is not a single-platform artefact. Windows adds a third toolchain, a third audio backend and a third release pipeline — a cost that is only justified once the architecture is stable. |
| **Consequence** | 1.0.0 ships on two platforms. Windows work is not started before the start condition in `ROADMAP.md` §5.4 is met and it needs its own plan, runner decision and gate definition. The requirement `PLATFORM-008` stays at priority *Later*. |
| **Affected** | PLATFORM-001, PLATFORM-008; M2, M8; ADR-0006; R-005, R-010 |

### D-0005 — Repository documentation is written in English

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (owner) |
| **Decision** | All repository documentation — plans, specifications, decision log, code comments, user-facing strings and commit messages — is written in English. |
| **Rationale** | The project is clean-room work intended to be read and audited by an international community and by automated tooling. A single documentation language keeps the language check simple and makes the repository usable as a reference. |
| **Consequence** | Other languages are used for internal team communication only. Documentation in the repository is not duplicated; there is exactly one version of each document. The legacy archive is excluded from the language check because it is a historical import. |
| **Affected** | CORE-008, DOC-001; M0; R-011 |

### D-0006 — Clean-room reimplementation of a professional DJ application

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (owner) |
| **Decision** | PhairDJ is an independent implementation of the professional DJ product category. No proprietary third-party source code is consulted, copied, decompiled or linked; the repository carries the new identity, and the retired identifiers are removed outside the archive. |
| **Rationale** | Reimplementing the category is the only way to ship a comparable product with a clean legal position. Rebranding the repository removes the ambiguity of the old identity, and the structural gate keeps the old names out. |
| **Consequence** | Behaviour has to be specified from the public product category and from first principles, which is why the project needs a requirement baseline with acceptance criteria and why the historical specifications are an input rather than a contract. |
| **Affected** | CORE-004, DOC-002; M0; ADR-0001; AC-M0-06, AC-M0-10; R-001, R-011 |

### D-0007 — The C++ audio engine is a provisional implementation with a written exit criterion

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (ADR-0004) |
| **Decision** | The C++ core under `engines/phairdj-audio/native/` is a time-boxed provisional implementation. The Rust port is the target state; the C++ sources are removed when the five conditions of ADR-0004 §6 hold, and the port is milestone M3. |
| **Rationale** | A working realtime engine is the riskiest component to write from scratch, and the existing code already encodes hard-won details (ring-buffer discipline, device handling, decode and seek behaviour). Porting immediately would discard working, tested code and delay every other feature behind the rewrite of the most safety-critical part of the project. |
| **Consequence** | The C++ engine is in maintenance mode: no new capability is added to it. The safe Rust facade stays the contract, so the port is invisible above `engines/`. The latency baseline of M2 must be recorded before the port starts, otherwise the exit criterion cannot be evaluated. If the criterion is not met, the C++ engine stays and the milestone is not closed — the provisional status is never extended silently. |
| **Affected** | AUDIO-003, AUDIO-005, AUDIO-010, PERF-001, PERF-002, PERF-008, PLATFORM-005; M2, M3; ADR-0004; AC-M2-10, AC-M3-01 … AC-M3-07; R-002, R-003, R-010 |

### D-0008 — Version scheme and release ladder driven by states, not dates

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (owner, as part of the release plan) |
| **Decision** | The version scheme is `0.y.z` until 1.0.0; pre-releases are marked `-alpha.N`, `-beta.N` and `-rc.N`; a release happens when a defined state is reached, never on a date. |
| **Rationale** | A trigger-state ladder keeps the plan honest while the start date and the team size are undefined, and it makes every release auditable: the exit criteria of a milestone must be green before its release exists. |
| **Consequence** | No release date may be promised before the corresponding milestone is green. The channel is explicit in the artefact name; a stable release is never silently replaced by a pre-release. The version string lives in `VERSION` and is injected into the build. |
| **Affected** | DOC-005, QA-007; M8; `VERSION`, `Cargo.toml`, changelog |

### D-0009 — Local-first: no cloud, no telemetry, no accounts, no subscription

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (owner; also a requirement of the baseline) |
| **Decision** | Every core workflow works entirely locally. There is no cloud library, no telemetry, no crash reporting to a remote service, no user account and no subscription. The only network path is the optional lyrics lookup, disabled by default and logged. |
| **Rationale** | The user owns the music; the product must not require a service to be useful. It is a strong differentiator against the commercial products in the category and it removes a whole category of privacy and legal work. |
| **Consequence** | There is no revenue model other than donations or future paid support; the model download needs network access on first use; every backup strategy is the user's own responsibility, which raises the importance of R-013. The non-goals are enforced in code, not only in documentation. |
| **Affected** | CORE-002, CORE-003, CORE-004, SEC-001, SEC-002, SEC-003; M1, M5, M7, M8; R-013, R-014 |

### D-0010 — The plugin host and the MCP bridge ship disabled by default

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (requirement baseline SEC-005, SEC-006) |
| **Decision** | The CLAP plugin host and the MCP bridge are implemented, but both are switched off in the shipping configuration and can only be enabled by a deliberate, reversible user action. |
| **Rationale** | Both features extend the trust boundary of the application: a plugin runs foreign code, and an agent bridge lets an external actor act on the user's library and controls. A default installation must not be less safe than the user expects. |
| **Consequence** | The threat model, the audit log and the sandbox are part of the definition of done, not an extra. The sandbox is default-deny. The acceptance criterion requires identical behaviour with the features disabled. |
| **Affected** | SEC-005, SEC-006, PLUG-001, PLUG-004, PLUG-007, PLUG-008; M7; AC-M7-10, AC-M7-11; R-007, R-008 |

### D-0011 — Requirement identifiers are owned by the requirement baseline; the plan references them

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (division of work between the roles) |
| **Decision** | `REQUIREMENTS.md` owns the requirement identifiers and their priorities; `docs/acceptance/` owns the acceptance records and the coverage table. The roadmap and the plan reference requirements by their real identifiers and never invent one. |
| **Rationale** | The identifiers are assigned in parallel by the requirements workstream. A plan that hard-codes invented numbers would be wrong the moment the numbering changed; a plan that cites the real identifiers stays traceable (QA-006). |
| **Consequence** | The binding from milestone to requirement is maintained in `docs/project/PLAN.md` §10 and confirmed by ROLE-01 in the definition phase of each milestone. The status of every requirement lives in `docs/acceptance/REQUIREMENT-COVERAGE.md`. |
| **Affected** | QA-005, QA-006, DOC-002; M0; `REQUIREMENTS.md`, `docs/acceptance/` |

### D-0012 — Planning artefacts and their ownership

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (working arrangement) |
| **Decision** | The planning artefacts are `ROADMAP.md` (milestones), `project/project.yaml` (machine-readable twin), `docs/project/PLAN.md` (process), `docs/project/RISKS.md` (risks) and `docs/project/DECISION-LOG.md` (decisions). Each identifier is defined in exactly one place and referenced from the others. |
| **Rationale** | A roadmap without risks, decisions and acceptance criteria is a wish list. Splitting the artefacts by purpose keeps each one maintainable, while the shared identifier scheme keeps them connected. The YAML twin allows tooling to check the plan without parsing prose. |
| **Consequence** | A change to a milestone requires updating the roadmap, the YAML and the plan in the same commit. The YAML is validated with `python3 -c "import yaml; yaml.safe_load(open('project/project.yaml'))"`. |
| **Affected** | DOC-002, QA-004; M0; R-011 |

### D-0013 — The measurement gate blocks a milestone like a CI job

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (planning decision) |
| **Decision** | Hardware-dependent criteria are decided by a measurement procedure with a stored artefact, not by a CI job. The measurement gate is a blocking gate with the same status as the five CI jobs. |
| **Rationale** | Latency, underruns, separation quality, MIDI behaviour and upgrade behaviour cannot be decided in CI, but they are exactly the criteria that decide whether the product is usable. Making them a named gate prevents a milestone from closing on the strength of unit tests alone. |
| **Consequence** | Every hardware-dependent criterion names its procedure, its machine and its artefact, and the artefact ends up in the milestone acceptance record. The reference hardware has to be nominated by the owner, otherwise the measurements stay incomparable (ASM-04). |
| **Affected** | QA-002, QA-005, PERF-001 … PERF-009; M2, M3, M4, M5, M6, M7, M8; R-003, R-012 |

### D-0014 — The milestone chain follows ADR-0004: M2 is the engine, M3 is the port

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Accepted (planning decision derived from ADR-0004; the owner confirms the chain at the M0 review) |
| **Decision** | The milestone chain is M0 Foundation, M1 Shell and Library, M2 Audio Engine, M3 Rust Audio Core, M4 Beatgrid and BPM Analysis, M5 Stems, M6 Macros and Transitions, M7 Lyrics, MIDI and Extensibility, M8 Packaging and Releases. |
| **Rationale** | ADR-0004 reserves M2 for the audio-engine milestone with the native core and M3 for the Rust audio core with the exit criterion. The port is the most expensive single item in the project and must not slip behind analysis and stem work. To keep the chain inside M0–M8, the three integration surfaces — lyrics, MIDI and the plugin/MCP host — are combined into M7, where each keeps its own exit criteria. |
| **Consequence** | The chain deviates from the sequence originally suggested for the roadmap; the deviation is visible in `ROADMAP.md` §2. M7 is the largest milestone and needs the most parallel capacity; if that becomes a problem, the owner may split it into two milestones at the M6 review — which would extend the chain to M0–M9. |
| **Affected** | AUDIO-001 … AUDIO-010, PLATFORM-005; M2, M3, M7; ADR-0004; `ROADMAP.md` §2, `docs/project/PLAN.md` §2 |

### D-0015 — Every requirement is assigned to a milestone

| Field | Value |
|---|---|
| **Date** | 2026-12-21 |
| **Status** | Proposed (planning recommendation, awaiting confirmation by ROLE-01) |
| **Decision** | Every requirement of the baseline is assigned to exactly one milestone, including the optional ones. A requirement without a milestone is a planning defect, not a default. |
| **Rationale** | The baseline contains requirements that no milestone in the original chain delivers — the cue and headphone output, several interface requirements and the built-in effect plugins. Leaving them unassigned means they are forgotten at the 1.0.0 gate, where every *Preset* requirement must be accepted. |
| **Consequence** | The binding table in `docs/project/PLAN.md` §10 is confirmed by ROLE-01 at the start of each milestone. Optional requirements that are not planned are recorded as "not accepted" in the coverage table rather than silently dropped. |
| **Affected** | AUDIO-009, UI-003 … UI-007, PLUG-003; M1, M2, M7, M8; `docs/project/PLAN.md` §10 |

---

### D-0016 — The import source is the configured music root, not a native folder dialog

| Field | Value |
|---|---|
| **Date** | 2026-12-22 |
| **Status** | Accepted |
| **Decision** | The music folder is chosen through the setting `library.music_root` and scanned from there; the shell does not open a native folder dialog in M1. |
| **Rationale** | A native dialog needs a platform dialog dependency and a display, which makes the milestone untestable on a headless machine and on CI. The setting is testable, is the same value the diagnostics view shows, and the dialog can be added later without a change of the data model. |
| **Consequence** | The import path is reproducible and scriptable; the user has to point at the folder in the settings panel once. The native dialog becomes a follow-up work package of M2. |
| **Affected** | LIB-002, LIB-003, UI-008, ADR-0009, `core/phairdj-core/src/config.rs`, `apps/desktop/src/panels/settings.rs` |
| **Superseded by** | — |

---

## 3. Open questions for the owner

These are decisions waiting to be taken. Each one blocks something specific.

| # | Question | Blocks | Needed by |
|---|---|---|---|
| Q1 | Team size, roles and hours per week (assumption ASM-01) | The durations in `PLAN.md` §5.1, the owner roles in `RISKS.md` | Immediately |
| Q2 | Project start date (assumption ASM-02) | All calendar dates | Immediately |
| Q3 | Which machines are the reference machines (assumption ASM-04) | Every measurement; `QUALITY.md` §9 states that the reference hardware is not fixed yet | Before M2 |
| Q4 | Which requirements are *Preset* for 1.0.0 | The 1.0.0 gate AC-M8-07 | Before M8 |
| Q5 | macOS signing and notarisation identities | AC-M8-02 | Before M8 |
| Q6 | Is a shipped, deprecated C++ audio core acceptable for 1.0.0? | ADR-0004 §7, the release ladder and the 1.0.0 acceptance record | Before M3 |
| Q7 | Is the name "PhairDJ" cleared for use and distribution? | Packaging, release notes, plugin metadata | Before M8 |
| Q8 | Are the plugin host and the MCP bridge confirmed to ship disabled by default? | AC-M7-10, AC-M7-11, SEC-005, SEC-006 | Before M7 |
| Q9 | Is a second, Rust-native device backend part of M3 or a separate decision? | The port scope of ADR-0004 | Before M3 |
| Q10 | Should M7 be split into two milestones if the capacity does not allow three integration surfaces in parallel? | The length of the chain (D-0014) | At the M6 review |

---

## 4. Template for new entries

```markdown
### D-00NN — Short title of the decision

| Field | Value |
|---|---|
| **Date** | YYYY-MM-DD |
| **Status** | Accepted / Proposed |
| **Decision** | One sentence, active voice. |
| **Rationale** | Why this and not the obvious alternative. |
| **Consequence** | What changes, including what becomes harder. |
| **Affected** | Requirement identifiers, milestones, ADRs, artefacts, risk IDs. |
| **Superseded by** | — |
```
