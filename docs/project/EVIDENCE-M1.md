# Milestone Evidence — M1: Shell & Library

> What was built for which requirement, which test proves it, which measurement exists, and which points
> are **not** proven. The acceptance record itself is [`docs/acceptance/M1.md`](../acceptance/M1.md); this
> document is the map behind it.

| | |
|---|---|
| **Milestone** | M1 — Shell & Library (`ROADMAP.md`) |
| **Requirements** | LIB-001 … LIB-009 (without LIB-006), UI-001, UI-002, UI-008, CORE-003, CORE-006, PLATFORM-007, SEC-004, PERF-004, PERF-006, DOC-004 |
| **Branch / commit** | `feat/m1-shell-library` @ `20b708e` **+ uncommitted working tree** (28 paths; the digests are in `docs/acceptance/M1.md` §11.2) |
| **Date** | 2026-12-22 |
| **Machine** | Debian GNU/Linux 12, Intel Xeon Platinum, 2 vCPU, 5 GiB RAM, **no display, no audio device, no CMake, no PortAudio** |
| **Toolchain** | `rustc 1.100.1`, `cargo 1.100.1`, debug profile, `-j 1` |
| **Verdict** | pending owner decision — the acceptance record explains why |

---

## 1. Requirement → implementation → test → evidence

```mermaid
flowchart LR
  subgraph REQ["Requirements of M1"]
    R1["LIB-004<br/>schema versioning"]
    R2["UI-001<br/>Rust-only interface"]
    R3["CORE-006<br/>externalised config"]
    R4["LIB-005<br/>search and filtering"]
    R5["LIB-002 / LIB-003<br/>files stay in place, import"]
    R6["SEC-004 / PLATFORM-007<br/>private data, resolved paths"]
    R7["DOC-004 / UI-008<br/>diagnostics, surfaces"]
    R8["PERF-004 / PERF-006 / LIB-008<br/>measurements"]
  end

  subgraph IMPL["Implementation"]
    I1["core/phairdj-library/src/schema.rs<br/>connect.rs"]
    I2["apps/desktop/Cargo.toml<br/>scripts/validate-repo.sh"]
    I3["core/phairdj-core/src/config.rs<br/>config/schema/*.rs"]
    I4["core/phairdj-library/src/search.rs"]
    I5["core/phairdj-library/src/import.rs<br/>hash.rs, glob.rs"]
    I6["core/phairdj-core/src/config/diagnostics.rs"]
    I7["apps/desktop/src/panels/*.rs<br/>app.rs"]
    I8["no benchmark exists"]
  end

  subgraph TEST["Tests"]
    T1["library_migration.rs<br/>10 tests"]
    T2["validate-repo.sh §5<br/>cargo tree, strings scan"]
    T3["config/tests.rs 40<br/>schema/tests.rs 14<br/>schema_contract.rs 11"]
    T4["library_search.rs 11<br/>search.rs 16"]
    T5["library_scan.rs 18<br/>hash.rs 8, glob.rs 8"]
    T6["library_permissions.rs 3<br/>diagnostics.rs tests"]
    T7["app/tests.rs 18<br/>model.rs 20"]
    T8["—"]
  end

  subgraph EV["Evidence"]
    E1["exit 0, 0 failures"]
    E2["gate green, 0 engine symbols"]
    E3["65 tests green"]
    E4["27 tests green<br/>latency NOT measured"]
    E5["34 tests green"]
    E6["permissions 0600 / 0700"]
    E7["38 tests green"]
    E8["nothing — not measured"]
  end

  R1 --> I1 --> T1 --> E1
  R2 --> I2 --> T2 --> E2
  R3 --> I3 --> T3 --> E3
  R4 --> I4 --> T4 --> E4
  R5 --> I5 --> T5 --> E5
  R6 --> I6 --> T6 --> E6
  R7 --> I7 --> T7 --> E7
  R8 --> I8 --> T8 --> E8

  classDef open fill:#fde8e8,stroke:#c0392b,color:#7b241c
  classDef ok fill:#e8f6ef,stroke:#1e8449,color:#145a32
  class E4,E8 open
  class E1,E2,E3,E5,E6,E7 ok
```

**How to read the diagram.** A full green path means *requirement → code → named test → passing test*. The
two red boxes are the measurements that do not exist: the search latency (PERF-006) and the start-up time
(PERF-004), together with the scale of LIB-008. Every other gap is named in the acceptance record, §2.2
("what remains open") and §9 (known limitations).

---

## 2. What was built for what

| # | Deliverable | File → requirement | Verified by |
|---|---|---|---|
| 1 | Settings loader with two layers, diagnosable errors, atomic write | `core/phairdj-core/src/config.rs` → CORE-006 | 40 tests in `core/phairdj-core/src/config/tests.rs` |
| 2 | JSON-schema validator, embedded schema, sparse and complete mode | `core/phairdj-core/src/config/schema.rs`, `schema/validator.rs` → CORE-006 | 14 tests in `config/schema/tests.rs` |
| 3 | Two-way contract between `config/schema.json`, `config/defaults.toml` and the Rust fields | `core/phairdj-core/tests/schema_contract.rs` → CORE-006 | 11 tests |
| 4 | Location provider, private directories and files, diagnostics data | `core/phairdj-core/src/config/diagnostics.rs` → PLATFORM-007, SEC-004, DOC-004 | 40 tests of `config/tests.rs`, 3 of `library_permissions.rs` |
| 5 | SQLite connection with WAL, foreign keys, 5 s busy timeout | `core/phairdj-library/src/connect.rs` → LIB-001 | 5 in-file tests; the pragma state itself is **proven by inspection** |
| 6 | Versioned schema, numbered migration chain, current version 2 | `core/phairdj-library/src/schema.rs` → LIB-004 | 10 tests in `library_migration.rs`, 11 in-file |
| 7 | Recursive scan, idempotent import by content hash, ignore globs | `core/phairdj-library/src/import.rs`, `hash.rs`, `glob.rs` → LIB-002, LIB-003 | 18 tests in `library_scan.rs`, 8 + 8 in-file |
| 8 | Search over title, artist, album plus BPM range, in the database | `core/phairdj-library/src/search.rs` → LIB-005 | 11 tests in `library_search.rs`, 16 in-file |
| 9 | Backup by `VACUUM INTO`, integrity check, missing-file report | `core/phairdj-library/src/maintenance.rs` → LIB-007 | 7 tests in `library_maintenance.rs`, 4 in-file |
| 10 | Analysis, stem and lyrics states as enumerated columns | `core/phairdj-library/src/schema.rs` → LIB-009 | `library_contract.rs` (7), `library_crud.rs` (15) |
| 11 | The iced shell: library panel with search and scan, settings panel, diagnostics panel | `apps/desktop/src/app.rs`, `model.rs`, `view.rs`, `panels/*.rs` → UI-001, UI-008, DOC-004 | 38 unit tests of the desktop binary |
| 12 | A start that never panics: broken config, missing database, missing folder | `apps/desktop/src/main.rs`, `app.rs` → UI-001 | `app/tests.rs::a_missing_database_starts_the_application`, `a_broken_database_is_reported_and_the_application_starts`, `a_broken_user_file_is_reported_and_the_application_starts` |
| 13 | The web-view gate for the shell | `scripts/validate-repo.sh` §5 → UI-001 | the gate itself: `ok the desktop shell has no web view dependency` |

**Total:** 35 Rust files changed (9 modified, 26 new) plus 8 other paths (manifests, `Cargo.lock`, `config/defaults.toml`, `config/schema.json`, `scripts/validate-repo.sh`); the new Rust files hold 7 349 lines together with the added lines of the modified ones.

---

## 3. The measurements that exist

| Measurement | Value | How it was produced |
|---|---|---|
| Tests of the three crates of M1 | **257 passed, 0 failed** | `cargo test -j 1 -p phairdj-library -p phairdj-core -p phairdj-desktop` → exit 0 |
| Tests of the workspace without the three crates that cannot link here | **275 passed, 0 failed** | `cargo test -j 1 --workspace --exclude phairdj-audio --exclude phairdj-midi --exclude phairdj-stems --all-features` → exit 0 |
| Lint | **0 findings** | `cargo clippy -j 1 -p phairdj-library -p phairdj-core -p phairdj-desktop --all-targets -- -D warnings` → exit 0 |
| Structural gate | **all checks pass** | `bash scripts/validate-repo.sh` → exit 0 |
| Script sources in the repository | **0** (`.ts`, `.tsx`, `.js`, `.jsx`), 0 `package.json` | full scan of the working tree |
| Web-view crates in the lockfile | **0** | `grep` over `Cargo.lock` |
| JavaScript-engine symbols in the built binary | **0** for JavaScriptCore, QuickJS, duktape, mozjs, V8, webkit2gtk, servo, electron | `strings` over `/tmp/phairdj-target/debug/phairdj` |
| Runtime dependencies of the shell | `iced` + the two workspace crates | `cargo tree -p phairdj-desktop --edges normal` |
| Longest hand-written file | **597 lines** (`apps/desktop/src/app.rs`), 500 lines (`import.rs`) | `wc -l`; the target is 600, the hard maximum 900 |

## 4. The measurements that do **not** exist

| Measurement | Budget | Why it is missing |
|---|---|---|
| Search latency, p99 over 1 000 queries at 10 000 tracks | 50 ms (PERF-006) | no benchmark exists; the method is in `docs/acceptance/M1.md` §2.4 |
| Search latency, p99 at 100 000 tracks | 200 ms (PERF-006) | same |
| Start-up to the first interactive frame | 2 s (PERF-004) | no benchmark, no display, not the reference host |
| Scrolling 100 000 entries | 30 fps (LIB-008) | no fixture, no display |
| Database size at 100 000 tracks | 200 MB (LIB-008) | no fixture |
| Test coverage | QA-001 | `cargo llvm-cov` is a CI step; no report was produced here |
| Licence report | — | `cargo deny check licenses` is the CI job *Licences* |

**No number is written for any of them.** The record says "not measured" and names the method that would
close it.

---

## 5. The environment conditions that mattered

| Condition | Consequence for the acceptance |
|---|---|
| **No display** | the window could never be opened: AC-M1-01, the usability dimension and the accessibility dimension are *not run* |
| **No audio device** | nothing of the audio path could be exercised (M1 contains no audio path) |
| **No macOS machine** | the macOS half of AC-M1-01 is *not testable*; the CI job *Rust (macos-latest)* is the substitute |
| **No CMake, no PortAudio** | `phairdj-audio` cannot be built, so the workspace run must exclude it |
| **Debian 12 (glibc 2.36)** | `phairdj-stems` fails to link: `rust-lld: undefined symbol: __isoc23_strtoll` — the ONNX runtime expects a newer glibc; the workspace run must exclude it too |
| **Not the reference host (ASM-04)** | no measurement taken here closes a performance criterion |
| **The implementation is not committed** | by `docs/acceptance/README.md` §4 rule 4 the evidence is not yet reproducible from the repository; the owner has to commit and re-point the record |

---

## 6. What is **not** proven

1. **AC-M1-01** — the start of the window on macOS and on the Linux reference machine (no display, no macOS
   machine). The start-up *logic* is covered by 38 desktop tests.
2. **AC-M1-03 / PERF-006** — the p99 search latency. The search is proven correct; the latency is not
   measured at all.
3. **AC-M1-04 / CORE-006** — `config/defaults.toml` has **no schema version field**, which criterion 1
   asks for.
4. **AC-M1-06** — the full `cargo test --workspace --all-features` cannot be executed here; the run
   without the three crates that fail to link is green (275 tests).
5. **AC-M1-08 / SEC-004** — a symbolic link in the place of a data file is **not** refused; the target is
   written through. This is a finding for the security role, not a measurement gap.
6. **AC-M1-08 / DOC-004** — the diagnostic view lacks the platform, the audio backend, the effective audio
   configuration, the inference backend and the library counts, and there is **no exported dump**.
7. **AC-M1-09** — the stub list of `QUALITY.md` §1 is unchanged for the modules outside the shell; the
   remaining stubs are named with file and function in `docs/acceptance/M1.md` §2.5 and belong to M5, M6
   and M7.
8. **UI-002** — there is no theme module: no dark token set, no colour check.
9. **LIB-003, LIB-005, LIB-007, LIB-009** — the folder watcher, the key filter with the Camelot mapping,
   the scheduled backup with the rolling retention, the cue points and the manual edits are not implemented.
10. **LIB-008** — nothing of the scale requirement exists.
11. **The gate** — `scripts/validate-repo.sh` §5 does not cover `.js` files.

---

## 7. Where the raw evidence lives

| Evidence | Where |
|---|---|
| The acceptance record with the criteria, the limitation list and the sign-off | [`docs/acceptance/M1.md`](../acceptance/M1.md) |
| The coverage table with the status of every requirement | [`docs/acceptance/REQUIREMENT-COVERAGE.md`](../acceptance/REQUIREMENT-COVERAGE.md) |
| The protocol the record follows | [`docs/acceptance/README.md`](../acceptance/README.md) |
| The audit of the foundation that preceded this milestone | [`docs/audit/2026-12-21-foundation-audit.md`](../audit/2026-12-21-foundation-audit.md) |
| The console output of the runs of §3 | the session that produced this file; the commands and their results are listed in `docs/acceptance/M1.md` §11.1 |
| The state of the tree the evidence was produced from | `docs/acceptance/M1.md` §11.2 (two digests) |

---

## 8. The traceability in one line per requirement

```
LIB-001  connect.rs / schema.rs          -> library_crud.rs, library_contract.rs   -> pragmas proven by inspection only
LIB-002  import.rs (read-only)            -> library_scan.rs::a_scan_never_touches_the_audio_files
LIB-003  import.rs, hash.rs, glob.rs      -> library_scan.rs (18 tests)             -> no watcher, 1 000 files unproven
LIB-004  schema.rs (version 2, MIGRATIONS) -> library_migration.rs (10 tests)        -> accepted
LIB-005  search.rs                        -> library_search.rs (11) + 16 in-file     -> no key filter, latency not measured
LIB-007  maintenance.rs                   -> library_maintenance.rs (7)              -> no schedule, no retention
LIB-008  —                                -> —                                       -> not implemented
LIB-009  schema.rs (state columns)        -> library_contract.rs, library_crud.rs    -> no cue points, no edits
UI-001   apps/desktop/Cargo.toml          -> validate-repo.sh §5, cargo tree, strings -> accepted
UI-002   —                                -> —                                       -> no theme module
UI-008   panels/*.rs, app.rs              -> app/tests.rs (18) + model.rs (20)       -> no macro editor, no filters in the UI
CORE-003 import.rs, diagnostics.rs        -> library_scan.rs, config/tests.rs       -> macro store missing
CORE-006 config.rs, config/schema/*.rs    -> config/tests.rs (40), schema_contract.rs -> no schema version field
PLATFORM-007 config/diagnostics.rs        -> config/tests.rs, app/tests.rs           -> no data-root override, no syscall trace
SEC-004  config/diagnostics.rs            -> library_permissions.rs (3)               -> symlink not refused
PERF-004  —                               -> —                                       -> not measured
PERF-006  —                               -> —                                       -> not measured
DOC-004  panels/diagnostics.rs            -> app/tests.rs, config/tests.rs           -> no dump, incomplete view
```
