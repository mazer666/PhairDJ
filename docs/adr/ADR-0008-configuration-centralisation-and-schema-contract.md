# ADR-0008 — Configuration Centralisation and Schema Contract

**Status:** accepted
**Date:** 2026-12-21
**Owner role:** Chief Architect
**Related requirement IDs:** CORE-006, CORE-007, PLATFORM-007, UI-008, QA-006

## Context

PhairDJ has three configuration artefacts and one settings loader:

* `config/defaults.toml` — the shipped defaults, read-only at runtime:
  `[audio]`, `[mixer]`, `[platter]`, `[library]`, `[stems]`, `[lyrics]`,
  `[ui]`, `[network]`.
* `config/schema.json` — a JSON Schema (draft-07) describing the same
  shape, including enumerations for `sample_rate`, `buffer_size`,
  `stem_count`, `target_fps` and `default_mode`, and numeric bounds for
  `backup_count`, `stem_cache_gb` and `online_timeout_secs`.
* `config/keymap.toml` — the default keyboard map, mapping key names to
  intent strings such as `deck.A.toggle_play`.
* `core/phairdj-core/src/config.rs` — the loader. It defines the
  `Settings` struct with per-field `#[serde(default)]`, starts from the
  built-in `Default`, optionally loads `defaults.toml`, then merges the
  user's sparse `settings.toml` on top; user values win. Saving writes to a
  temporary file and renames it, so the user's file is never left half
  written.

The problem is that nothing currently keeps these three artefacts in sync:

* The schema is **not validated at runtime** and **not checked in CI** — no
  Rust code reads `config/schema.json`, and no test compares it against
  `config/defaults.toml` or against the `Settings` struct.
* The Rust `Settings` defaults and `config/defaults.toml` are two
  independent statements of the same values; a change in one can silently
  contradict the other.
* The schema declares `additionalProperties: false`, but the loader accepts
  unknown keys (serde's default is to ignore them), so a user file with a
  typo is silently accepted and silently ignored.
* Settings that are declared but not yet honoured exist already:
  `library.ignore_files` and `library.follow_symlinks` are documented in
  the defaults file and present in the struct, but the folder scanner
  (`core/phairdj-library/src/import.rs`) currently filters by file
  extension only and does not apply the ignore patterns. A setting that is
  ignored is indistinguishable from a setting that is broken.

A project whose configuration is the contract between the user and the
program cannot afford four different answers to "what is the default value
of `buffer_size`?".

## Decision

1. **There is exactly one source of truth for the shipped configuration:
   `config/defaults.toml`.** It is bundled with the application and is
   read-only at runtime. Business logic must not contain hard-coded values
   for anything that appears in it.
2. **The Rust `Settings` struct mirrors `config/defaults.toml` field for
   field**, and a test in `phairdj-core` asserts that every field of the
   struct exists in `defaults.toml` with the same value. The struct is the
   typed view; the TOML file is the authoritative content. A section that
   was added after this decision was written follows the same rule: the
   `[platter]` section with the length of the ramp of the vinyl brake and
   the range of the jog bend, and the `[mixer]` section with the four
   controls of the mixer (the split cue, the blend of the cue bus, the gain
   of the cue bus and the gain of the master output), live in the struct, in
   the defaults file and in the schema, and a section that misses one of the
   three is a defect.
3. **The merge order is fixed and total:** built-in `Default` →
   `config/defaults.toml` → the user's `settings.toml`. Later layers win,
   keys absent from a layer keep the value of the previous layer. The
   current implementation merges through `toml::Value`, so a partial user
   file is valid by construction.
4. **The user file is written atomically** (temporary file + rename) and is
   the only file the application writes to the settings location.
5. **`config/schema.json` is the contract and is enforced.**
   * The schema is validated in CI: `config/defaults.toml` and a
     representative user file are validated against the schema.
   * The schema is validated at runtime for the user's file when the
     application starts in a strict mode; a violation is reported with the
     offending key, and the offending value is rejected rather than
     silently ignored.
   * The schema and the `Settings` struct are kept in sync by a test, so a
     new field must exist in three places: the struct, the defaults file
     and the schema.
6. **Unknown keys are an error, not a silent no-op.** With
   `additionalProperties: false` in the schema, a typo in the user's file
   must be reported. This changes the current lenient behaviour and is
   intentional.
7. **Settings that are not yet honoured must be marked as such.** Either a
   setting is implemented and tested, or it is documented as
   "reserved / not yet applied" in the defaults file. A setting that
   documents behaviour the code does not implement is a defect; the current
   case is `library.ignore_files` and `library.follow_symlinks`, which
   the scanner does not yet honour.
8. **The keymap follows the same rule.** `config/keymap.toml` maps keys to
   intent strings; the intent vocabulary is defined once, in the code, and
   the file is validated against it. An intent that does not exist in the
   vocabulary is an error.
9. **The schema is versioned together with the settings format.** A change
   to the settings shape is a migration: the loader accepts the previous
   shape where it can, and the schema records the accepted versions.

## Consequences

### Positive

- One answer to "what is the default?", verifiable by a test rather than by
  reading three files.
- A typo in the user's settings file is reported instead of being ignored.
- The schema becomes the documentation of the settings surface; the
  defaults file becomes its content.
- The CI gate catches drift between the struct, the defaults file and the
  schema before it reaches a user.

### Negative / Trade-offs

- **Strictness can break existing user files** when the schema becomes
  strict. The migration has to be forgiving for one release: unknown keys
  produce a warning with a repair hint, and only clearly invalid *values*
  are rejected outright.
- **Three artefacts to update** for every new setting. That is the intended
  cost — it is the enforcement mechanism — but it slows the addition of
  settings.
- **Schema validation needs a JSON Schema implementation** as a
  dev-dependency of `phairdj-core`; this is a new dependency and has to
  pass the licence check in `deny.toml`.
- **Enforcing the schema at runtime** costs a little startup time and one
  more error path in the application shell.

## Alternatives Considered

- **Keep the schema as documentation only, validate nothing:** Rejected —
  a schema that is never checked is a comment with JSON syntax; it drifts
  and it gives false confidence.
- **Drop the schema and rely on the Rust struct alone:** Rejected — the
  struct cannot express the enumerations and bounds that the settings file
  actually needs, and the user file is edited by hand.
- **Generate the schema from the Rust struct instead of maintaining it:**
  Attractive, but rejected for now because the hand-written schema is more
  readable and already exists; the direction may be revisited if the drift
  proves too costly.
- **Keep silent tolerance of unknown keys:** Rejected — a silently ignored
  setting is a support issue that is invisible until the user complains
  that the setting "does nothing".
