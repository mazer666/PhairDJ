# ADR-0003 — Licence Change from MPL-2.0 to AGPL-3.0-or-later

**Status:** accepted
**Date:** 2026-12-21
**Owner role:** Chief Architect
**Related requirement IDs:** CORE-001, SEC-007, DOC-006

## Context

The workspace was originally distributed under MPL-2.0, a file-level
copyleft licence: modifications to the covered files must be published, but
the licence does not reach users who merely receive a binary built from the
code.

The owner's stated project goals make MPL-2.0 a poor fit:

* The project ships a **desktop application** and a **native audio engine**.
  Users receive a binary, not a source tree. MPL-2.0's file-level reciprocity
  never reaches them.
* The project intends to expose **an MCP bridge** and a **plugin host**, i.e.
  it wants third parties to build on top of PhairDJ. A network-use clause
  ("Users interacting with the software remotely ... receive the source of
  the covered work") is the clause that keeps such an ecosystem honest.
* The project is **entirely open source**, including the audio engine, with
  no proprietary or closed component in the plan.

The repository state already reflects the target licence and is consistent
with it:

* `Cargo.toml` declares `license = "AGPL-3.0-or-later"`, and every crate
  inherits it via `license.workspace = true`.
* `LICENSE` contains the AGPL-3.0 text and `LICENSES/AGPL-3.0-or-later.txt`
  holds the licence copy.
* Every source file (`.rs`, `.cpp`, `.hpp`, `.h`) carries
  `SPDX-License-Identifier: AGPL-3.0-or-later`; the gate checks this.
* `deny.toml` defines the allowed dependency licence set, and CI runs
  `cargo deny check licenses` (`make licenses`) plus `cargo audit`.

## Decision

1. **The workspace licence is AGPL-3.0-or-later**, for every crate and for
   the native engine sources under `engines/phairdj-audio/native/`.
   "or-later" grants recipients the option to redistribute under AGPL-3.0 or
   any later published version.
2. **All source files carry the SPDX header**
   `SPDX-License-Identifier: AGPL-3.0-or-later`. The header is mandatory in
   Rust and C++ sources alike and is verified by `scripts/validate-repo.sh`.
3. **Dependencies must be licence-compatible.** `deny.toml` permits
   permissive licences (MIT, BSD-2/3-Clause, ISC, Apache-2.0, Unicode,
   Zlib, CC0-1.0, CDLA-Permissive-2.0), MPL-2.0, and the AGPL family.
   `[advisories] yanked = "deny"` and `[bans] wildcards = "deny"` are
   enforced; `unknown-registry` and `unknown-git` are denied, so all
   dependencies come from crates.io or an explicitly allowed source.
4. **Linking is the compatibility mechanism, not a workaround.** Permissive
   and MPL-2.0 dependencies are used as ordinary libraries. A copyleft
   dependency with a linking exception (e.g. Apache-2.0 WITH LLVM-exception)
   may be linked. No dependency is vendored and patched to change its
   licence.
5. **The native C++ engine is in scope of the same licence.** This is
   deliberate: the engine is part of the "complete corresponding source" that
   AGPL requires to be offered together with the binary.
6. **No part of the project is published to a registry.** `publish.workspace = true`
   means "not published"; the AGPL grant applies to distribution of the
   application and the engine, not to a crates.io release.

## Consequences

### Positive

- The network-use clause covers the plugin and MCP ecosystem: a modified or
  networked deployment of PhairDJ must offer its source.
- The licence matches the project's actual distribution model (a binary
  application), which MPL-2.0 did not.
- The AGPL text covers the whole tree, including the C++ engine, so the
  licence story is uniform and machine-checkable.

### Negative / Trade-offs

- **AGPL is a strong copyleft.** Contributors who want to use PhairDJ as a
  library inside a proprietary product cannot do so without that product
  becoming AGPL-compatible. This is a deliberate, accepted cost.
- **Every dependency is a licence risk.** `cargo-deny` runs in CI, but a
  new dependency that pulls a non-permissive licence breaks the build, and
  the fix (replace the dependency) can take time.
- **The "or-later" variant requires the licence text to be shipped and the
  upstream version to be tracked**; version bumps of the licence text are a
  maintenance item.
- The licence obligation covers the vendored `vendor/mlx-sys` shim as
  well, which must stay original work.

## Alternatives Considered

- **Keep MPL-2.0:** Rejected — it does not reach binary recipients, which is
  the only way the project is distributed.
- **Use GPL-3.0-only instead of AGPL-3.0-or-later:** Rejected — the remote
  interaction clause is precisely the one that matters for the MCP bridge
  and for self-hosted deployments.
- **Dual-licensing (AGPL + a commercial licence):** Rejected for now — it
  needs legal setup and a contributor agreement that the project does not
  have; it can be revisited later without changing the code.
- **License only the Rust crates under AGPL and leave the native engine
  under a permissive licence:** Rejected — the native engine is part of the
  distributed work and needs one coherent licence story.
