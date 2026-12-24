# Changelog

All notable changes to PhairDJ are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/spec/v2.0.0.html) with pre-releases
marked `-alpha`, `-beta` or `-rc`.

## [Unreleased]

### Changed — the repository becomes PhairDJ

The repository was renamed from **PhraseDJ** to **PhairDJ** and restructured.
The application is now an independent, clean-room implementation of a
professional DJ application; see [ADR-0001](docs/adr/ADR-0001-clean-room-reimplementation-of-a-dj-professional-clone.md).

- **Licence:** MPL-2.0 → **AGPL-3.0-or-later** for the whole workspace
  ([ADR-0003](docs/adr/ADR-0003-licence-change-mpl-2-0-to-agpl-3-0-or-later.md)).
- **Topology:** the flat `crates/` directory was replaced by the layered
  workspace `core/`, `engines/`, `formats/`, `platform/`, `apps/`
  ([ADR-0002](docs/adr/ADR-0002-workspace-topology-and-dependency-direction.md)).
- **Crate names:** `pdj-*` → `phairdj-*`, including the native C++ audio
  library `phairdj_audio` and its public header `phairdj_engine.h`.
- **User interface:** the Tauri shell with a TypeScript/React frontend was
  removed. The desktop application is plain Rust with the iced framework
  ([ADR-0005](docs/adr/ADR-0005-pure-rust-user-interface-with-iced-instead-of-tauri-and-typescript.md)).
- **Platform order:** macOS first, Linux second, Windows later
  ([ADR-0006](docs/adr/ADR-0006-platform-order-macos-then-linux-then-windows.md)).
- **Documentation:** the requirements baseline, the acceptance protocol, the
  architecture, the ADRs, the roadmap and the quality model replace the former
  specification set, which is preserved under `docs/legacy/`.
- **Gates:** `scripts/validate-repo.sh` enforces the topology, the dependency
  direction, the licence headers, the absence of the retired identifiers, the
  file length limits and the version consistency; CI runs it together with
  formatting, lint, tests, the native engine tests, the licence audit and the
  security audit.

### Removed

- The Tauri desktop shell, the TypeScript/React frontend, the Vite and pnpm
  build configuration, and the application icons of the retired shell.
- 2,654 build artefacts of `apps/desktop/src-tauri/target/` that had been
  committed to the repository by mistake.

### Added

- **Loudness based auto gain** — the studio now matches a track to a
  target loudness instead of leaving the level to the ear of the DJ:
  - `config/defaults.toml` and `phairdj-core::config` — the settings
    `audio.auto_gain_enabled`, `audio.auto_gain_target_lufs` and
    `audio.auto_gain_headroom_dbfs` with the shipped defaults (on,
    −14 LUFS, −1 dBFS) and the presets −14 LUFS Club, −16 LUFS Stream
    and −11 LUFS Loud.  A user file that was written before the auto
    gain existed keeps loading with the shipped defaults.
  - `engines/phairdj-audio` — `recommended_trim_linear_with_headroom()`,
    the auto gain with the headroom of the user; a test keeps the
    constants of the engine and the ones of the configuration aligned.
  - `apps/desktop` — the loudness the engine measured is stored in the
    library of the user and shown in the track list; a track that is
    loaded onto a deck is matched to the target loudness, and the AUTO
    button of the mixer strip matches it with one click.

- `REQUIREMENTS.md` — 133 requirements across 17 areas, each with acceptance
  criteria and a verification method.
- `ROADMAP.md`, `project/project.yaml`, `docs/project/` — the milestone
  plan, the machine-readable project plan, the risk register and the decision
  log.
- `ARCHITECTURE.md`, `docs/adr/`, `docs/design/BUILD-CONTRACT.md` — the
  architecture, eight decision records and the binding contract for every crate.
- `QUALITY.md`, `AGENTS.md`, `GLOSSARY.md`, `WHERE_TO_CHANGE.md` — the
  acceptance model, the working rules, the vocabulary and the change map.
- `apps/desktop` — the desktop shell in plain Rust.

### Added — M1: shell and library

- `core/phairdj-core/src/config/` — the settings loader, the schema
  validator (schema ↔ defaults ↔ Rust, both directions), the platform
  location provider and the diagnostic report.
- `core/phairdj-library/` — the SQLite library with the idempotent,
  content-hash based import, the search API, the versioned schema with its
  migration chain, the backup and integrity path and the analysis state.
- `apps/desktop/` — the iced shell with the library browser, the settings
  panel and the diagnostics panel, including the diagnostic dump export.
- `core/phairdj-library/benches/search_latency.rs` — the PERF-006 latency
  benchmark. It prints the query plan SQLite uses and fails when the p99
  exceeds the budget.
- `docs/acceptance/` — the acceptance records of M0 and M1, the index and
  the requirement coverage table.

### Fixed

- The structural gate rejects `.js` sources in addition to `.ts`, `.tsx`
  and `.jsx`.
- A data file that is a symbolic link is refused instead of being written
  through (SEC-004).
- The settings carry a `schema_version`; an unknown version is reported by
  name instead of being guessed.
