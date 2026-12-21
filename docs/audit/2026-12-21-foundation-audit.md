# Audit of the project foundation — 21 December 2026

Scope: the rebrand of the repository from PhraseDJ to PhairDJ, the
restructuring of the workspace, the licence change, the replacement of the
frontend and the gates that were introduced with it.

This record states what was **measured**, what was **not measurable** in the
environment used, and which defects the audit itself produced.

---

## 1. Verified locally

| Check | Command | Result |
|---|---|---|
| Structural gate | `bash scripts/validate-repo.sh` | all structural checks pass |
| Gate really fails | violation injected (`pdj_/*` identifier in a crate), gate re-run | exit code 1 — the gate bites |
| Formatting | `cargo fmt --all -- --check` | exit 0 |
| Lint | `cargo clippy --all-targets -- -D warnings` | no findings |
| Tests | `cargo test -p phairdj-core -p phairdj-library -p phairdj-macros -p phairdj-lyrics -p phairdj-plugins` | 98 tests, 0 failures |
| Desktop build | `cargo build -p phairdj-desktop` | builds |
| Dependency audit | `cargo audit` | exit 0 — no vulnerability (7 warnings for unmaintained transitive crates) |
| Requirement consistency | ID set of `REQUIREMENTS.md` against `docs/acceptance/REQUIREMENT-COVERAGE.md` | identical: 133 identifiers, none missing, none invented |
| Requirement references | all IDs used in `ROADMAP.md`, `project/project.yaml`, `docs/project/PLAN.md` | every referenced ID exists |
| Project plan | `project/project.yaml` parsed with a YAML parser | valid, 9 milestones |
| Links | all relative Markdown links outside `docs/legacy/` | 0 broken links |
| File length (CODE-001) | all source files | none above 600 lines, none above the hard maximum of 900 |
| Native header | `g++ -fsyntax-only` on the public header and the portable engine sources | clean after the renaming |

## 2. Not verifiable in this environment

| Item | Reason | Where it is verified |
| --- | --- | --- |
| Native engine build and its C++ tests | no CMake, no PortAudio, no libsndfile, no GoogleTest in the environment | CI job *Native engine* |
| MIDI crate | no ALSA development headers | CI job *Rust* |
| macOS build | no macOS machine | CI job *Rust (macos-latest)* |
| The user interface at runtime | no display | manual acceptance |

## 3. Defects that the audit found

1. **2,654 build artefacts were committed.** `apps/desktop/src-tauri/target/` was part of the repository. Removed.
2. **The pipeline on `main` was red** before this work: the Rust jobs failed and the file-length check failed. The last run of the old pipeline (19 May 2026) ended in failure. The frontend job is gone with the TypeScript frontend.
3. **The pipeline never produced a verdict.** The self-hosted runner of the account is offline, so every job that requested it stayed queued forever. The matrix now uses the GitHub-hosted runners.
4. **A stale crate import** in the latency benchmark (`phairdj_engine_bridge` instead of `phairdj_audio`) survived the renaming and broke the build of the benchmarks.
5. **A dependency update broke the build.** `cargo update` moved `ort` to a release candidate with a changed session API. The version is now pinned.
6. **The lockfile contained yanked releases** and outdated transitive dependencies.
7. **A SQLite vulnerability.** `libsqlite3-sys` 0.30.1 and 0.35.0 carry CVE-2026-119375. `rusqlite` 0.44 brings the patched bindings. The unsigned duration is converted at the database boundary, because SQLite stores integers as signed 64-bit values.
8. **The structural gate was too strict.** It rejected the change log, which names the retired crate prefix on purpose. The rule now applies to code, configuration and file names.
9. **A runner image flakiness.** The package update of the runner image failed with a 403 from an additional package source. The step tolerates it now; the distribution sources are what the job needs.
10. **The macOS jobs are cancelled by the runner, not by the code.** The job *Native engine (macos-latest)* was cancelled twice by GitHub while it waited for a macOS runner. The native engine itself compiles on macOS — the job *Rust (macos-latest)* builds it before the Rust tests. What is therefore still missing is a macOS run of the C++ unit tests.

## 4. Open points

| Point | Consequence | Owner decision needed |
| --- | --- | --- |
| The audio engine is still C++ | The Rust core is the goal of milestone M3; until then the native library must be built and shipped with every package | confirm the exit criterion of ADR-0004 |
| The desktop shell has no transport | The mixer surface arrives with milestone M2 | none — planned |
| 98 tests for five crates | The engines (audio, MIDI, stems) have almost no automated coverage, because they need hardware or model files | decide whether a device test rig is set up |
| 7 unmaintained transitive crates | No fixed upgrade exists; they come from the ONNX runtime chain | decide whether the ONNX fallback stays in the dependency set |
