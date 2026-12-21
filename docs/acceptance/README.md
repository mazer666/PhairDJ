# PhairDJ Acceptance Protocol

This directory holds the acceptance records of PhairDJ. A record is the proof that a requirement of [`REQUIREMENTS.md`](../../REQUIREMENTS.md) is met; a requirement without a record is not accepted, no matter what the code does.

- **Protocol:** the rules of this file.
- **Template:** the mandatory form of every record (section 3).
- **Coverage:** [`REQUIREMENT-COVERAGE.md`](REQUIREMENT-COVERAGE.md) — every requirement identifier with its status and the record that covers it.

---

## 1. What an acceptance record is

An acceptance record is a signed-off statement that the acceptance criteria of named requirements were met under stated conditions. It is written **after** the verification was executed, never before, and it reports only measurements that were actually taken.

An acceptance record is not a progress report, not a design document and not a summary of the implementation. It answers one question: *can this milestone be considered done, and on what evidence?*

### 1.1 Binding rules

1. A record names the milestone or slice it accepts and lists the **requirement identifiers** it covers. Prose references to requirements without identifiers are not accepted.
2. Every acceptance criterion of a covered requirement is either proven, or listed in section 8 (known limitations) with an explicit deviation note.
3. A criterion is proven only by evidence that is reproducible: a command with its output, a benchmark with its measurement and reference hardware, a screenshot of a device test, or a signed manual checklist.
4. A number that was not measured is never written as a result. Threshold comparisons are written as *"measured X, budget Y, result Z"*. A criterion without a measurement is either proven by a test assertion (the test name and its result) or it is not proven.
5. A record states the environment it was executed in: operating system, hardware, audio device, sample rate, buffer size, build identifier and commit hash.
6. A record is written in English.

### 1.2 Verdict values

| Verdict | Meaning |
|---|---|
| **accepted** | Every covered criterion is proven; the milestone may proceed. |
| **accepted with documented limitation** | All criteria are proven except those explicitly named in section 8, each with a measured deviation, its impact and a planned remedy. |
| **rejected** | At least one mandatory criterion is not proven, or a proven behaviour violates a requirement. The milestone does not proceed; the record names the blocking criteria. |

A deviation is never recorded as a fulfilled criterion. "Within budget" and "not tested" are different answers, and only the first is an acceptance.

---

## 2. Dimensions of acceptance

Every record assesses the milestone along the nine dimensions below. A dimension that does not apply is marked *not applicable* with a one-line reason — it is never silently omitted.

| # | Dimension | Question answered |
|---:|---|---|
| 1 | **Functional** | Does the milestone do what its requirements say? |
| 2 | **Technical** | Are the architecture, licensing, dependency direction and quality gates respected? |
| 3 | **Performance** | Are the latency, CPU, memory and start-up budgets met, with measured values? |
| 4 | **Usability** | Can the target user perform the task, and is the interface coherent? |
| 5 | **Accessibility** | Is the milestone operable by keyboard and by screen reader? |
| 6 | **Security & privacy** | Does the milestone introduce data, network access or sandbox exposure? |
| 7 | **Interoperability** | Does the milestone read and write standard, exchangeable formats? |
| 8 | **Known limitations** | What is not proven, and what is not built? |
| 9 | **Decision** | Accepted, accepted with documented limitation, or rejected — with the sign-off. |

---

## 3. Mandatory form of an acceptance record

The section order below is binding. Records may add subsections, but may not remove or reorder a section. A record that lacks a section is invalid and cannot be counted as evidence in the coverage table.

```markdown
# Milestone Acceptance Record — <MILESTONE>: <TITLE>

- **Milestone:** `<MILESTONE> — <TITLE>` (`ROADMAP.md`, `ARCHITECTURE.md`, `REQUIREMENTS.md`)
- **Requirement IDs:** `<AREA-NNN>, <AREA-NNN>, …`
- **Status:** **ACCEPTED / ACCEPTED WITH DOCUMENTED LIMITATION / REJECTED**
- **Date:** <YYYY-MM-DD>
- **Baseline version:** 0.1
- **Branch / commit:** `<branch>` @ `<commit hash>`
- **Build:** `<artefact name and version>`

---

## 1. Deliverables checklist

| Deliverable | Implementation location | Verification status |
|---|---|---|
| <deliverable> | `<path>` | **PASSED:** <measured or asserted result> |

## 2. Functional

| # | Requirement | Acceptance criterion (observable state + threshold) | Result | Evidence |
|---|---|---|---|---|
| 1 | `<AREA-NNN>` | <criterion> | **PASS** / **FAIL** | `<command, test name or observation>` |

## 3. Technical

- Architecture boundaries respected (build-contract check): yes / no
- Licence and third-party notice check: yes / no
- Tests green (unit, integration): yes / no
- Coverage targets met (QA-001): yes / no
- Schema migration and versioning checked: yes / no / not applicable
- Non-goals absent (CORE-004): yes / no

## 4. Performance

| Metric | Budget | Measured | Result |
|---|---:|---:|---|
| <metric> | <threshold> | <value> | **PASS** / **FAIL** |

Reference hardware / environment: <CPU, OS, audio device, sample rate, buffer size>

## 5. Usability

- Task step count (start to first mix): <n>
- Discoverability notes:
- Native/desktop behaviour:
- Visual or polish issues:

## 6. Accessibility

- Keyboard: <reachable controls, shortcuts, traps>
- Screen reader (VoiceOver / Orca): <announcements, names, values>
- Scaling, contrast, reduced motion:

## 7. Security & privacy

- New data stored: <what, where, with which file mode>
- Network access: <none / documented opt-in feature, with the consent path>
- Negative tests: <sandbox, path traversal, oversized input, crash injection>
- Threat notes:

## 8. Interoperability

- Formats read: <list>
- Formats written: <list>
- Exchange with other tools: <what was compared and how>
- Round-trip and recovery:
- Data integrity:

## 9. Known limitations

- <limitation, its impact, and whether it is a deviation from a requirement>

## 10. Decision

**<accepted / accepted with documented limitation / rejected>**

- <Role> (<name>): <what was verified>
- <Role> (<name>): <what was verified>
- Owner: <name> — <date>
```

### 3.1 File naming and location

- One file per milestone or slice: `docs/acceptance/<MILESTONE>-ACCEPTANCE.md`, where `<MILESTONE>` is the identifier used in the project plan (for example `M1.0-ACCEPTANCE.md`).
- A record is added to the repository in the same change as the implementation it proves.
- The record is referenced from `REQUIREMENT-COVERAGE.md` by its path relative to the repository root.

### 3.2 Roles and sign-off

| Role | Responsibility in acceptance |
|---|---|
| **Owner** | Accepts or rejects the milestone; confirms that deviations are acceptable; confirms the baseline version. |
| **Product & Requirements** | Checks that the covered criteria match the wording of `REQUIREMENTS.md`; updates the coverage table. |
| **Area engineer** (audio, stems, library, MIDI, plugins, desktop) | Provides the implementation location and the executed verification for the area concerned. |
| **QA** | Owns the manual checklist (QA-007), the device tests and the quality of the evidence. |
| **Security** | Signs off dimension 7 for every change that stores data, opens a port or executes third-party code. |

Rules:

1. **The owner accepts; engineering does not.** A milestone is accepted only by the owner, in writing, in section 10 of the record.
2. A record in which the engineering sign-off exists but the owner sign-off is missing has the status *pending*, not *accepted*.
3. Device-dependent dimensions (5, 6, 7) require the named platform host; a dimension that could not be executed on the target hardware is marked *not run* in the record and the affected requirement stays *pending*.
4. The QA role may reject a record whose evidence is not reproducible, regardless of the implementation's quality.

---

## 4. Evidence rules

| Evidence kind | Accepted form | Reproducibility requirement |
|---|---|---|
| Unit test | Test name plus the test binary output | The command is documented; the test exists in the repository. |
| Integration test | Test name plus the output of the workspace test run | The command is documented; the test exists in the repository. |
| Benchmark | Budget, measured value, unit, sample count, reference hardware | The benchmark is in the tracked suite; the baseline value is stored. |
| Manual acceptance | Signed checklist with the observed outcome per item | The checklist is versioned with the record; the observer is named. |
| Device test | Device model, OS version, observation, capture or log excerpt | The device class is named in the record; the observation is written down. |

Additional rules:

1. **Screenshots** may illustrate a result but never replace it; a screenshot without a stated observed outcome is not evidence.
2. **Log excerpts** are pasted as text and are marked with the command that produced them.
3. A measurement taken on a machine other than the reference host is labelled as such and does not close a criterion that requires the reference host.
4. Evidence produced by a modified or uncommitted build does not count; the commit hash is part of the record.
5. A criterion proven only by code inspection is marked *by inspection* and does not count as *PASS* unless the requirement allows manual acceptance as its verification method.

---

## 5. Deviations and known limitations

A deviation is a difference between the acceptance criterion and the observed result.

1. Every deviation is listed in section 9 of the record with: the requirement identifier, the criterion, the expected threshold, the measured value, the impact on the user, and the planned remedy with its milestone.
2. A deviation above the threshold of a **Preset** requirement can only be accepted by the owner, and only with a recorded reason and a dated remedy plan. Without that, the verdict is *rejected*.
3. A deviation on an **Optional** or **Later** requirement is expected to be recorded as a limitation rather than as a failure.
4. A deviation that is already covered by a known limitation of the baseline (for example the absence of a Windows build) is not re-opened at every milestone; it is referenced by identifier.
5. Deviations never disappear: a remedy that is implemented closes the deviation in a later record, which references the original record and the deviation it closes.
6. Repeated deviation on the same criterion across two consecutive milestones is escalated to the owner as a risk.

---

## 6. Coverage table maintenance

[`REQUIREMENT-COVERAGE.md`](REQUIREMENT-COVERAGE.md) is the index of the acceptance state of every requirement.

- Every requirement identifier of `REQUIREMENTS.md` appears exactly once in the table. No identifier may be added, invented or dropped.
- The status column carries one of: **accepted**, **pending**, **later**.
  - *accepted* — proven by the referenced acceptance record.
  - *pending* — the requirement exists and is not yet proven.
  - *later* — the requirement is deferred to a later baseline (see the priority *Later*).
- The acceptance record column carries the repository-relative path of the record that proves the requirement, or *—* while the requirement is pending or later.
- The evidence column names the kind of evidence that is expected or was produced (unit test, integration test, benchmark, manual acceptance, device test).
- The table is updated in the same commit as the acceptance record it refers to.
- An automated check compares the identifiers of `REQUIREMENTS.md` with the identifiers of the coverage table and fails when the two sets differ (QA-006).

---

## 7. Examples and templates

- `REQUIREMENT-COVERAGE.md` — the requirement index of this baseline.
- Baseline 0.1 contains **no** acceptance record yet. The first record is created with the first milestone that satisfies a requirement, using the form of section 3.
- The PhraseDJ material under `docs/legacy/` is a domain reference only. It contains no PhairDJ acceptance evidence, and no record in this directory may cite it as proof.
