# PhairDJ Documentation Index

This directory holds the detailed documentation of PhairDJ. The root of the
repository holds the short, always-current documents; this directory holds the
living material around them.

All documentation is written in **English**.

---

## 1. Root documents

| Document | Purpose |
|---|---|
| [`../README.md`](../README.md) | Entry point: what the project is, how it is built |
| [`../QUALITY.md`](../QUALITY.md) | The quality and acceptance model: seven dimensions, budgets, deviations, who accepts |
| [`../AGENTS.md`](../AGENTS.md) | The working rules of the agent team, the roles, the review matrix, the environment rules |
| [`../GLOSSARY.md`](../GLOSSARY.md) | DJ, audio-engineering and project vocabulary with synonyms and distinctions |
| [`../WHERE_TO_CHANGE.md`](../WHERE_TO_CHANGE.md) | "Where do I change what?" — files, mandatory steps, gates |
| [`../CONTRIBUTING.md`](../CONTRIBUTING.md) | How to contribute: branches, commits, licence sign-off, local gates |
| [`../SECURITY.md`](../SECURITY.md) | Reporting a vulnerability, supported versions, what counts as a vulnerability |
| [`../PRIVACY.md`](../PRIVACY.md) | What the application stores, what leaves the machine, how data is deleted |
| [`../THIRD_PARTY.md`](../THIRD_PARTY.md) | Dependency inventory: Rust crates, native libraries, models, licences |
| [`../VERSION`](../VERSION) | The single source of the version string |
| [`../LICENSE`](../LICENSE), [`../LICENSES/`](../LICENSES) | AGPL-3.0-or-later, the full licence text |

Documents that other roles own and that are **not yet part of the repository**
Three further documents at the root of the repository belong to other roles
and are maintained by them:

| Document | Purpose | Owner |
|---|---|---|
| `REQUIREMENTS.md` | The requirement baseline: the normative statements, their identifiers, and their acceptance criteria | Product & Requirements Steward |
| `ROADMAP.md` | The milestones, their scope, and their exit conditions | Product & Requirements Steward |
| `ARCHITECTURE.md` | The architecture baseline: crates, layers, boundaries, and the invariants of the system | Chief Architect |

They are listed here so that the place of a rule is known. A rule that lives
in one of them is not repeated in another document.

---

## 2. Directories in `docs/`

| Directory | Content | Rule |
|---|---|---|
| `acceptance/` | The acceptance records of the features and milestones, plus the format description in [`acceptance/README.md`](acceptance/README.md) | Records are append-only; a correction is a new record, never a rewrite |
| `adr/` | Architecture Decision Records — a structural decision with its reasons and alternatives | One decision per file, numbered, never rewritten after acceptance |
| `cr/` | Change Requests — a material change to a requirement, a milestone scope or an acceptance criterion | Needs the approval of the Product & Requirements Steward |
| `design/` | Design material that is not yet an accepted decision | Drafts; an accepted design moves to `adr/` |
| `project/` | Project state: milestones, risks, status | Machine-readable state belongs here, not in prose |
| `audit/` | Audit reports and their findings | Findings are dated and reference the audited commit |
| `legacy/` | The archived documentation of the previous application | Read-only history; never edited, never deleted |

**The documents that exist today**

| Document | Content |
|---|---|
| [`acceptance/README.md`](acceptance/README.md) | The acceptance protocol: the rules, the mandatory form of a record, and the verdict values |
| [`acceptance/REQUIREMENT-COVERAGE.md`](acceptance/REQUIREMENT-COVERAGE.md) | Every requirement identifier with its status and the record that covers it |
| [`adr/ADR-0001`](adr/ADR-0001-clean-room-reimplementation-of-a-dj-professional-clone.md) | The clean-room reimplementation of a professional DJ clone |
| [`adr/ADR-0002`](adr/ADR-0002-workspace-topology-and-dependency-direction.md) | The workspace topology and the dependency direction |
| [`adr/ADR-0003`](adr/ADR-0003-licence-change-mpl-2-0-to-agpl-3-0-or-later.md) | The licence change to AGPL-3.0-or-later |
| [`adr/ADR-0004`](adr/ADR-0004-native-cpp-audio-engine-as-provisional-step-towards-a-rust-port.md) | The native C++ audio engine as a provisional step |
| [`adr/ADR-0005`](adr/ADR-0005-pure-rust-user-interface-with-iced-instead-of-tauri-and-typescript.md) | The pure Rust user interface with iced |
| [`adr/ADR-0006`](adr/ADR-0006-platform-order-macos-then-linux-then-windows.md) | The platform order: macOS, then Linux, then Windows |
| [`adr/ADR-0007`](adr/ADR-0007-separation-of-core-and-platform-through-traits.md) | The separation of core and platform through traits |
| [`adr/ADR-0008`](adr/ADR-0008-configuration-centralisation-and-schema-contract.md) | The centralisation of the configuration and the schema contract |
| [`design/BUILD-CONTRACT.md`](design/BUILD-CONTRACT.md) | The build contract of the workspace and of the native engine |
| [`project/PLAN.md`](project/PLAN.md), [`project/RISKS.md`](project/RISKS.md), [`project/DECISION-LOG.md`](project/DECISION-LOG.md) | The project plan, the risk register, the decision log |
| [`../project/project.yaml`](../project/project.yaml) | The machine-readable project state at the root of the repository |

`cr/` and `audit/` are reserved for change requests and audit reports; they
are empty at this moment.

---

## 3. Reading paths by role

**Owner / product decisions**

1. [`../README.md`](../README.md) — what the project is
2. [`../QUALITY.md`](../QUALITY.md) — what "accepted" means, and who accepts it
3. [`../AGENTS.md`](../AGENTS.md) — who does what, and who may block
4. `docs/cr/` — the open and accepted change requests
5. `docs/acceptance/` — the evidence of the milestones that were accepted
6. `docs/audit/` — the findings that are still open

**Developer (new to the repository)**

1. [`../AGENTS.md`](../AGENTS.md) — the universal rules and the roles
2. [`../WHERE_TO_CHANGE.md`](../WHERE_TO_CHANGE.md) — the file that owns the change you want to make
3. [`../GLOSSARY.md`](../GLOSSARY.md) — the domain vocabulary
4. [`../CONTRIBUTING.md`](../CONTRIBUTING.md) — the local gates
5. The crate manifest and the source of the layer you work in; the layer
   direction (`core` → `formats` → `engines` → `platform` → `apps`) is
   enforced by `scripts/validate-repo.sh`

**Reviewer**

1. [`../AGENTS.md`](../AGENTS.md) — section 4, the review matrix: which roles
   must look at which change
2. [`../QUALITY.md`](../QUALITY.md) — the seven dimensions the review must
   cover
3. [`../WHERE_TO_CHANGE.md`](../WHERE_TO_CHANGE.md) — the mandatory steps for
   the change type in front of you
4. The relevant acceptance record in `docs/acceptance/`

**Auditor / reviewer of the open-source posture**

1. [`../LICENSE`](../LICENSE) and [`../LICENSES/`](../LICENSES) — the
   licence of the project
2. [`../THIRD_PARTY.md`](../THIRD_PARTY.md) — the dependency inventory and
   the licence of every component
3. [`../SECURITY.md`](../SECURITY.md) — the reporting path and the trust
   boundaries
4. [`../PRIVACY.md`](../PRIVACY.md) — what data exists and where it is stored
5. `deny.toml` — the machine-enforced licence allow list
6. The CI jobs in [`../.github/workflows/ci.yml`](../.github/workflows/ci.yml):
   Structure, Rust, Native engine, Licences, Security audit

---

## 4. Documentation policy

**Same-change rule.** A change that makes any document stale is incomplete.
The documentation update belongs in the same commit:

| Change | Document to update |
|---|---|
| Behaviour of the product | the requirement baseline (owned by the Product & Requirements Steward) and the acceptance criteria in [`../QUALITY.md`](../QUALITY.md) |
| Structure, boundaries, a new crate or engine | an ADR in `adr/` and [`../WHERE_TO_CHANGE.md`](../WHERE_TO_CHANGE.md) |
| A default, limit, or threshold | `config/defaults.toml`, `config/schema.json`, `core/phairdj-core/src/config.rs` |
| A new or changed dependency | [`../THIRD_PARTY.md`](../THIRD_PARTY.md) and `deny.toml` |
| A new data format, path, or persisted file | [`../PRIVACY.md`](../PRIVACY.md) |
| A new trust boundary or network access | [`../SECURITY.md`](../SECURITY.md) and [`../PRIVACY.md`](../PRIVACY.md) |
| A milestone, a status, a finding | `project/`, `audit/`, and the acceptance record in `acceptance/` |
| New vocabulary | [`../GLOSSARY.md`](../GLOSSARY.md) |
| A contribution process change | [`../CONTRIBUTING.md`](../CONTRIBUTING.md) |

**Single source of truth.** A rule, a number, or a path is written in exactly
one place. The version string lives in `VERSION`; the defaults live in
`config/`; the licence lives in `LICENSE`; the dependency inventory lives in
`THIRD_PARTY.md`. A second copy is a second source of truth and is removed.

**No invented facts.** A document states what the repository does, not what it
is supposed to do. When the code and the document disagree, the code is
changed or the document says the difference. A performance figure appears only
with a measurement and its method (`QUAL-001`).

**Historical material stays.** Documents in `legacy/`, accepted ADRs, and
acceptance records are not rewritten. A correction is a new document that
refers to the old one.

**Size discipline.** Hand-written documents stay short enough to be read:
target ≤ 600 lines, hard maximum 900 lines (`CODE-001`). A document that
grows beyond that is split — one document, one topic.

---

## 5. Conventions

- English, one sentence per idea, no marketing language.
- Relative links between documents; a link must resolve.
- File names are lowercase with hyphens (`WHERE_TO_CHANGE.md` is an exception
  that is already established at the root).
- A document states facts, then the reason, then the consequence. No
  narrative.
