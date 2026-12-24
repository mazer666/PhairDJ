# Index of the acceptance records

This directory holds the acceptance records of PhairDJ: the proof that a requirement of
[`REQUIREMENTS.md`](../../REQUIREMENTS.md) is met. The rules that govern the records are in
[`README.md`](README.md); the status of every requirement is in
[`REQUIREMENT-COVERAGE.md`](REQUIREMENT-COVERAGE.md).

| Record | Milestone | Status | Requirement IDs | Notes |
|---|---|---|---|---|
| [`M0.md`](M0.md) | M0 — Project Foundation | accepted (with one criterion partially accepted) | — (the record of the foundation; the coverage table of baseline 0.1 carries no record path for it) | The foundation: gates, licence, documentation set. It is the first record of the directory and sets the house style. |
| [`M1.md`](M1.md) | M1 — Shell & Library | **pending owner decision** | LIB-001, LIB-002, LIB-003, LIB-004, LIB-005, LIB-007, LIB-008, LIB-009, UI-001, UI-002, UI-008, CORE-003, CORE-006, PLATFORM-007, SEC-004, PERF-004, PERF-006, DOC-004 | 2 requirements **accepted**, 12 **partially accepted**, 4 still **pending**. The record names the open points and the owner decision it needs. |
| [`M2-M7-SOFTWARE-VERIFICATION.md`](M2-M7-SOFTWARE-VERIFICATION.md) | M2 … M7 — Audio Engine, Rust Core, Beatgrid, Stems, Macros, Lyrics/MIDI/Extensibility | **pending owner decision** | LIB-006, PERF-006, MIXER-006, MIXER-008, MIXER-009, STEM-003, MACRO-001 … MACRO-008, PLUG-007, PLUG-008, MIDI-005, MIDI-007 | 17 requirements **partially accepted**; every criterion that needs real hardware is named as *pending hardware verification* and is **not** accepted. The record also names MACRO-004/005/006 as *not implemented* and the M3 Rust port as *not started*. |
| [`REQUIREMENT-COVERAGE.md`](REQUIREMENT-COVERAGE.md) | — | — | all 136 | The index of the acceptance state of every requirement of baseline 0.1. |

The M2 … M7 record is **not** an acceptance of the milestones: it is the software verification of the
implementation, with the hardware-dependent criteria kept apart and pending. The milestones are
accepted by the owner, in the record itself, and only after the hardware evidence of §9 exists.

**Not in this directory:** the milestone map. The requirements per milestone live in `ROADMAP.md`
(§M1 and the crosswalk in §"Which requirements belong to which milestone") and the raw material of the
milestones lives in `docs/project/`.

---

## How the next record — M2 — is to be built

The M2 record follows the same form as `M1.md`; the checklist below is the order in which the work is to
be done. It is short on purpose: the record is written **after** the verification was executed, never
before.

1. **The environment first.** Write down the machine, the operating system, the display, the audio device,
   the sample rate, the buffer size and the commit hash. A criterion that needs the reference host and
   cannot be measured there is written as *"not testable in this environment"* — with the reason — and
   never as *"passed"*.
2. **The header block.** Milestone, requirement IDs, status, date, baseline, branch and commit, build.
   The commit hash is the one the verification ran on; if the implementation is not committed yet, the
   record says so and the record stays *pending* (`README.md` §3.2 rule 2).
3. **§1 Deliverables checklist** — one row per deliverable: the file, and the result that was measured or
   asserted. The numbers come from the test output, not from an estimate.
4. **§2 Functional** — first the nine exit criteria of M2 (`ROADMAP.md` §M2) with a result and the
   evidence, then one entry per requirement with the status, the evidence, what was checked and what
   remains open. The three states are kept apart: *proven by an automated test*, *proven by inspection*
   (never a pass), *not testable in this environment*, *not measured*, *not implemented*.
5. **§3 Technical … §8 Interoperability** — the eight dimensions of `README.md` §2. A dimension that does
   not apply is marked *not applicable* with one line of reason; it is never omitted. M2 is the first
   milestone that touches the audio path, so §7 (security) and the device tests of the native engine need
   the named platform host.
6. **§4 Performance** — the budgets of `PERF-001 … PERF-009` are measured on the reference host. The
   repository's own benchmark pattern is `engines/phairdj-audio/benches/latency.rs`: a `criterion`
   benchmark declared as `[[bench]] … harness = false`. Every budget is written as *"measured X, budget
   Y, result Z"*.
7. **§9 Known limitations** — every deviation with the requirement, the criterion, the expected threshold,
   the measured value, the impact on the user and the remedy with its milestone. A deviation is never
   recorded as a fulfilled criterion.
8. **§10 Decision** — *accepted*, *accepted with documented limitation* or *rejected*, with the sign-off of
   the roles of `README.md` §3.2. The owner signs; engineering does not.
9. **§11 Evidence** — the commands with their start time and their result, the number of tests per target,
   the machine, and the state of the tree the evidence was produced from.
10. **The coverage table** is updated in the same change, and the identifier sets of
    `REQUIREMENTS.md` and the table are compared by a script; they must be identical.

**Rules that the M1 record had to learn the hard way**

- A number that was not measured is not written down. "Not measured yet" with the missing method is a
  valid sentence; an invented figure is not.
- The evidence of an uncommitted build does not count (`README.md` §4 rule 4). Commit first, then record.
- A criterion proven only by code inspection is marked *by inspection* and does not count as a pass.
- The stubs that remain are named with **file and function** and assigned to a milestone — a stub that is
  not named is a stub that counts as functionality.
