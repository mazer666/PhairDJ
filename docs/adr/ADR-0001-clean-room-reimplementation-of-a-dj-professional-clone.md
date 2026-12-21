# ADR-0001 — Clean-Room Reimplementation of a DJ Professional Clone

**Status:** accepted
**Date:** 2026-12-21
**Owner role:** Chief Architect
**Related requirement IDs:** CORE-001, CORE-003, CORE-004, DOC-002

## Context

The owner decided that PhairDJ is a **rebranding and clean-room reimplementation**
of the *functional category* "professional DJ software" as it is publicly
documented by several vendors. The reference to a well-known commercial DJ
product describes the **feature set and the interaction model**, not a codebase.

That creates a permanent architectural and legal constraint that every later
decision has to respect:

* The project must never contain source code, assets, artwork, fonts, sample
  data, icons, sounds or other artefacts copied from a commercial product.
* The project must never use the vendor's name, product name, logos or other
  trademarks as its own identity or in a way that suggests affiliation.
* Behaviour must be *derived*, not *transcribed*: from public documentation,
  from publicly observable behaviour that is described in documentation, from
  published format specifications, and from the requirements written down in
  this repository.
* Third-party licences must be compatible with the project's own licence
  (see [ADR-0003](ADR-0003-licence-change-mpl-2-0-to-agpl-3-0-or-later.md)).
  Permissively licensed crates may be *used*; the upstream AGPL licence text
  in `LICENSE` is a project artefact, not a copy of anybody else's licence
  choice applied to third-party code.

The repository already carries the mechanisms that make this verifiable:
`scripts/validate-repo.sh` fails the build if the retired identifiers of
the previous product appear outside `docs/legacy/`, and the whole of
`docs/legacy/` is an explicitly quarantined, read-only archive of the
previous identity.

## Decision

1. **PhairDJ is an independent implementation of a documented behaviour
   model.** Every feature of PhairDJ is specified in `REQUIREMENTS.md` and
   implemented from scratch. The reference product is used as a *category
   reference* in documentation only, phrased as "a DJ professional clone" in
   the sense of "software for the professional DJ workflow".
2. **No third-party code, assets or marks enter the repository.** The only
   permitted reuse is a dependency with a licence compatible with AGPL-3.0-or-later
   that is consumed through Cargo (or a system package), not vendored source.
   The `vendor/` directory is limited to build shims that are themselves
   original work.
3. **Provenance is a first-class documentation topic.** Any feature whose
   *behaviour* is modelled on publicly documented behaviour of the category
   records, in the corresponding design document, which public source it was
   derived from. The derivation record does **not** contain code excerpts.
4. **The previous product identity is archived, not deleted.** `docs/legacy/`
   keeps the historical documentation for traceability; it is excluded from
   identifier checks and is never a build input.
5. **The name "PhairDJ" is the only product identity.** No compatibility
   layer, migration path, configuration import or naming alias for the
   previous identity is provided.

## Consequences

### Positive

- The project can be published as an independent AGPL work without a
  trademark or copyright dispute, and every contributor can work from the
  written requirements instead of from a reverse-engineered artefact.
- The structural gate turns "do not copy" from a social rule into a machine
  check: identifiers, licence headers and file length are all verified on
  every push.
- The requirement baseline becomes the single source of truth for scope,
  which keeps the ADRs and the implementation from diverging.

### Negative / Trade-offs

- Slower feature velocity: behaviour has to be specified and re-derived
  instead of being read off an existing implementation.
- The archive in `docs/legacy/` still contains historical text that names
  the previous identity; it must be kept quarantined, and any future
  tooling that indexes the whole repository has to exclude it explicitly.
- A behavioural specification written from public documentation will never be
  byte-identical to any existing product, so "does it feel like the real
  thing?" can only be answered by the acceptance protocol, not by comparison.

## Alternatives Considered

- **Re-license and re-skin an existing open-source DJ engine:** Rejected —
  it would defeat the purpose of the rebranding decision and would import a
  maintenance burden and a licence history that does not match the owner's
  intent.
- **Write the application from scratch but keep the previous documentation as
  the specification source:** Rejected — the archived documentation describes
  an implementation, not the requirements; using it as a specification would
  blur the provenance boundary that this ADR establishes.
- **Defer the clean-room question until the first release:** Rejected —
  provenance decisions taken late force rewrites of the whole repository
  history; the constraint is cheap to honour now and expensive to retrofit.
