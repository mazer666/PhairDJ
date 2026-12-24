# Audit of the implemented features and of the documentation — 24 December 2026

Scope: the roles Chief Architect (ROLE-02), QA (ROLE-05) and Docs Lead
(ROLE-07). The audit reads the implementation of the milestones M2 to M7 and
compares it with the documentation. No production code was changed; only the
documentation was.

This record states what was **verified**, what was **not measurable** in the
environment used, and which gaps the audit itself found.

---

## 1. Verified locally

| Check | Command | Result |
|---|---|---|
| Structural gate | `bash scripts/validate-repo.sh` | all structural checks pass; 4 files are above the 600-line target of CODE-001, none above the hard maximum of 900 |
| Licence audit | `cargo deny check licenses` | `licenses ok`; 3 warnings for allow-list entries that the dependency set does not use (`AGPL-3.0-or-later`, `CC0-1.0`, `Unicode-DFS-2016`) |
| Requirement consistency | identifier set of `REQUIREMENTS.md` against `docs/acceptance/REQUIREMENT-COVERAGE.md` | identical: 135 identifiers, none missing, none invented |
| Dependency inventory | every row of `THIRD_PARTY.md` against the manifests and `Cargo.lock` | every version matches the lock file; one consumer list was wrong and was corrected |
| Placeholder modules | `platform/phairdj-plugins/src/clap/`, `platform/phairdj-plugins/src/js/` | 6 files that hold only the licence header — no implementation |

## 2. Not verifiable in this environment

| Item | Reason | Where it is verified |
|---|---|---|
| The audio path at runtime | no audio device and no display in the environment | hardware, `docs/acceptance/` |
| The native C++ test suite | CMake, PortAudio and libsndfile are not installed here | CI job *Native engine* |
| The MIDI path | no MIDI device | hardware, CI job *Rust* |
| The separation of a track | the model weights are not on the machine and the download needs network access | hardware, CI job *Rust* |
| Every latency, CPU and memory budget of `PERF-001 … PERF-009` | no reference host | the benchmarks of the workspace, run on the reference host |
| The MCP bridge against a real agent | no agent and no transport implementation | hardware |

## 3. Defects that the audit found

1. **Two implemented features had no requirement identifier.** The channel
   trim with the loudness based auto gain and the per-deck DJ effect rack
   were implemented, tested and shipped in the interface, but no
   `REQUIREMENTS.md` entry described them. `MIXER-008` and `MIXER-009` were
   added; no existing criterion was changed.
2. **`core/phairdj-library` declares `serde_json` and never uses it.** The
   row of `THIRD_PARTY.md` was corrected and the unused declaration named.
3. **`apps/desktop` was missing from the `serde_json` row.** The shell
   writes the controller profile (`apps/desktop/src/midi/profile.rs`) and
   speaks the tool protocol of the agent bridge with it.
4. **`THIRD_PARTY.md` described the CLAP host as "part of this
   repository".** The module `platform/phairdj-plugins/src/clap/` holds
   only licence headers. The text now says so.
5. **`WHERE_TO_CHANGE.md` named the schema version 3.** The library is at
   version 4 since the loudness columns were added.
6. **`WHERE_TO_CHANGE.md` promised an "integrity check" for the model
   download that does not exist.** `engines/phairdj-stems/src/model_download.rs`
   writes the file as it arrives; there is no SHA-256 comparison, and
   `STEM-003` criteria 1 and 2 cannot be proven.
7. **The module comment of the downloader claims it "verifies their
   integrity".** It does not. The comment overstates the implementation.
8. **The stem worker downloads the model weights by itself.** When the
   worker finds no model at the configured path, it fetches ~80 MB from
   Hugging Face. `STEM-002` criterion 4 says that no download is triggered
   by a separation run, and `SEC-002` names a single documented network
   exception. The download carries no audio, but it is a second network
   access of the project and it is not user-confirmed.
9. **`THIRD_PARTY.md` said the weights were downloaded "at the user's
   request".** The worker triggers the download on its own.
10. **The MCP bridge has no wire transport.** `platform/phairdj-plugins/src/mcp/`
    is the envelope — policy, permissions, rate limit, audit log — and the
    shell applies the actions in process. There is no JSON-RPC over
    standard input/output, so `PLUG-007` criterion 1 ("over the Model
    Context Protocol on a local transport") is not yet met.
11. **The soft takeover has no visible state.** `MidiHub::takeover()` and
    `SoftTakeover::is_pending()` exist and are asserted by the tests, but
    no panel reads them. `MIDI-007` criterion 3 ("the takeover state is
    visible in the interface") is not met.
12. **The change log was three milestones behind.** `CHANGELOG.md` named
    only the rebrand and the M1 shell; the engine, the studio, the
    analysis, the stems, the lyrics, the macros, the agent bridge and the
    MIDI work were undocumented. The entries are now present.
13. **`WHERE_TO_CHANGE.md` claimed that no change log exists.** It does.
14. **There is no acceptance record for M2 to M7.** The coverage table
    still carries 120 requirements as *pending*. The implementation is far
    ahead of the evidence; this is the single largest documentation gap of
    the project.
15. **A stale copy of the previous repository sits in the working
    directory.** `actions-runner/_work/PhraseDJ/` holds the old `pdj-*`
    tree. It is untracked and outside the gates, but it is a trap for the
    next contributor and for a future `grep`.

## 4. Open points

| Point | Consequence | Owner decision needed |
|---|---|---|
| The CLAP host and the script sandbox are empty modules | `PLUG-001` to `PLUG-006` cannot be started before a licence review of a CLAP library and of a script runtime | decide whether the plugin track stays in the baseline |
| The MCP bridge has no transport | an external agent cannot connect today | decide the transport (standard input/output first) and the JSON-RPC surface |
| The model weights are downloaded without a hash | `STEM-003` is a Preset requirement and cannot be accepted | decide whether the weights are bundled or verified against a recorded SHA-256 |
| 120 requirements are pending | no milestone can be released | decide the order in which the acceptance records are written |
| The auto gain, the trim and the effect rack have no device evidence | `MIXER-008` and `MIXER-009` need a reference host | name the reference host and the reference track |

## 5. What was changed in the documentation

| File | Change |
|---|---|
| `REQUIREMENTS.md` | `MIXER-008` and `MIXER-009` added; the index updated to 135 requirements |
| `docs/acceptance/REQUIREMENT-COVERAGE.md` | the two rows added, the counts updated, the change log extended |
| `docs/acceptance/INDEX.md` | the identifier count updated |
| `THIRD_PARTY.md` | the `serde_json` consumers corrected, the CLAP and JavaScript placeholders named, the model download described accurately |
| `WHERE_TO_CHANGE.md` | the stale change-log note removed, the schema version corrected, the model integrity claim corrected, the missing modules added |
| `CHANGELOG.md` | the entries of M2 to M7 added |
