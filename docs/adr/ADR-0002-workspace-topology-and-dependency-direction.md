# ADR-0002 — Workspace Topology and Dependency Direction

**Status:** accepted
**Date:** 2026-12-21
**Owner role:** Chief Architect
**Related requirement IDs:** CORE-005, CORE-007, QA-004

## Context

PhairDJ has nine crates that differ radically in what they are allowed to
know:

* pure vocabulary and settings (`core/phairdj-core`),
* a persistent store (`core/phairdj-library`),
* a domain feature with no I/O beyond the store (`core/phairdj-macros`),
* media/protocol engines (`engines/phairdj-audio`, `engines/phairdj-midi`,
  `engines/phairdj-stems`),
* a pure format transform (`formats/phairdj-lyrics`),
* host integrations (`platform/phairdj-plugins`),
* the executable shell (`apps/desktop`).

Without an enforced topology, the usual failure mode of a growing Rust
desktop project appears: the UI crate starts calling the database directly,
the core crate starts depending on an engine, and the "core" becomes
untestable without a windowing system and an audio device.

The repository already contains the enforcement mechanism:
`scripts/validate-repo.sh` derives the layer of every crate from its
directory and rejects any path dependency that points into a forbidden layer:

| Layer | May depend on |
| --- | --- |
| `core` | `core` |
| `formats` | `core`, `formats` |
| `engines` | `core`, `formats`, `engines` |
| `platform` | `core`, `formats`, `engines`, `platform` |
| `apps` | all |

The same script rejects the retired top-level directories `crates/`,
`native/` and `tools/`, which is what keeps the old layout from creeping
back in.

## Decision

1. **The workspace is organised in five layers**, matching the directories
   `core/`, `formats/`, `engines/`, `platform/`, `apps/`. The
   dependency direction is strictly downward; there are no cycles and no
   upward edges, ever.
2. **The layer of a crate is defined by its directory, not by a
   `[package]` field.** The directory is the single source of truth so
   that the structural gate and the human reader agree.
3. **The rule is machine-enforced** by `scripts/validate-repo.sh`, which
   runs in CI as the `structure` job and as `make structure`. A change
   that introduces an upward edge does not merge; it needs a new ADR that
   changes the topology rule itself.
4. **Every crate inherits the workspace identity**: `version.workspace`,
   `edition.workspace`, `rust-version.workspace`, `license.workspace`,
   `authors.workspace`, `repository.workspace` and
   `publish.workspace = true` (i.e. not published to a registry). The gate
   fails if a crate hard-codes its own licence or publication flag.
5. **Cross-layer communication happens through types owned by the lower
   layer.** `core/phairdj-core` owns `TrackId`, `Deck`, `Gain`,
   `PhraseKind`, `Settings` and the project-wide `Error` type; higher
   layers convert their own errors into it. A higher layer never exports a
   type that a lower layer then has to know about.
6. **`core/phairdj-core` may not perform I/O outside configuration
   loading.** Its only file access is reading `config/defaults.toml` and
   the user's `settings.toml`. No network, no audio, no UI, no database.

## Consequences

### Positive

- The domain core can be unit-tested headlessly: no window, no audio device,
  no database file required.
- Replacing an engine (the planned Rust audio port, see
  [ADR-0004](ADR-0004-native-cpp-audio-engine-as-provisional-step-towards-a-rust-port.md))
  is a change inside `engines/` and does not touch `core/` or `apps/`.
- The gate turns "layers" from a diagram in a document into a property that
  is checked on every push, on every platform.
- `publish = false` everywhere keeps the workspace private by default and
  makes an accidental crates.io publication impossible.

### Negative / Trade-offs

- The rule is expressed as a directory convention plus a shell script rather
  than in the type system, so it is checked at CI time, not at compile time.
- Layering means some convenience is deliberately unavailable: the desktop
  app cannot reach into the stems cache directly, it must ask
  `phairdj-stems`.
- A crate that wants to be in two layers has to be split, which occasionally
  creates crates that are small enough to feel like overhead. The build
  contract in `docs/design/BUILD-CONTRACT.md` keeps that overhead bounded
  by requiring each crate to carry tests and a documented public surface.

## Alternatives Considered

- **A single crate with modules:** Rejected — it would make the layer
  boundary a naming convention only, and the "core" could not be tested or
  reused without the whole application.
- **Enforcing the topology with a custom lint instead of a shell script:**
  Rejected for now — the shell script already runs in every CI job and is
  understandable without extra tooling; a lint can be added later if the
  rule set grows.
- **Allowing `apps/` to bypass layers for prototypes:** Rejected — the
  bypass is exactly what turns a prototype into permanent structure.
