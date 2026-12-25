# Security Policy

PhairDJ is a local application: it reads your music, it plays it, and it
analyzes it on your machine. The security model follows from that: the
application has no accounts, no cloud service, and no telemetry, and the
untrusted things are the *inputs* — audio files, MIDI messages, plugin
bundles, scripts, MCP tool calls, and the settings file.

---

## 1. Reporting a vulnerability

**Do not report a vulnerability through a public issue, a pull request, a
discussion, or any other public channel.** A public report that contains
exploit details gives every reader of the repository the same information.

Use the private reporting channel of the repository:

- GitHub Private Vulnerability Reporting:
  <https://github.com/mazer666/PhairDJ/security/advisories/new>

If that channel is not available to you, open a **public issue that contains
no exploit details** — no proof of concept, no payload, no reproduction steps
— and ask for a private contact in that issue. The maintainers then continue
the report in private.

### What to include

- the affected component (crate, native module, plugin host) and the version
  or commit
- the impact: crash, memory corruption, sandbox escape, unintended file
  access, unintended network access, data disclosure
- minimal reproduction steps or a proof of concept, with all personal data
  removed
- the platform and the hardware involved

### What to expect

1. An acknowledgement of the report.
2. An assessment with a severity taken from the scale in
   [`QUALITY.md`](QUALITY.md) (S0 to S4), and a decision whether it is a
   vulnerability of the project.
3. A fix, or a mitigation plan with a date.
4. A coordinated disclosure: the report is published after the fix is
   available, unless the maintainers decide otherwise for the safety of
   users.

The maintainers are volunteers; no response time can be guaranteed. The
response targets of the project are documented in the acceptance records.

## 2. Supported versions

| Version | Supported | Notes |
|---|---|---|
| 0.1.0 | yes | The current release line of the project |
| earlier builds, forks, or local builds | no | Reproduce the issue against the current release before reporting it |

There is no long-term-support branch at this stage of the project. When a
release line with a longer support window exists, this table is updated in the
same change.

## 3. What counts as a vulnerability

- **Memory safety in the native engine or across the FFI boundary** — the
  C++ engine under `engines/phairdj-audio/native` and the Rust bindings in
  `engines/phairdj-audio/src/ffi.rs`.
- **A sandbox escape** — plugin code, a JavaScript script, or an MCP tool call
  that reaches beyond its permission into the file system, the process, or
  the network.
- **Memory exhaustion or a crash from untrusted input** — a crafted audio
  file, a malformed MIDI message, a malicious plugin bundle, or a hostile
  settings or library file that makes the application crash or hang.
- **Unintended file access** — reading or writing files outside the paths
  the user granted: the music folders, the application data directory, and
  the files the user picks in a dialog.
- **Unintended network access** — any request that the application makes
  without the user having enabled it. The application is offline by default
  and every network path is opt-in.
- **A data leak** — user data (music, library metadata, settings, macros)
  leaving the machine through a path that is not documented in
  [`PRIVACY.md`](PRIVACY.md).
- **A misleading permission model** — an MCP tool or plugin capability that
  does more than its name and its documentation say.

## 4. What does not count as a vulnerability

- A crash or a wrong output caused by a corrupted or unsupported media file,
  when there is no security impact — that is a bug report, not a
  vulnerability. Report it as a normal issue.
- A finding that requires an already-compromised machine or an attacker who
  already has the user's privileges.
- The output of an automated scanner without a demonstrated impact in this
  application.
- Performance problems, resource consumption of the user's own material, or
  a slow analysis.
- A missing hardening measure without a demonstrable exploitation path.
- A feature request or a usability complaint.
- A licence question — that belongs to the licensing process, not to this
  policy.

## 5. Security properties the project maintains

| Property | Where it is enforced |
|---|---|
| Offline by default; every network path opt-in and off by default | `config/defaults.toml` → `[network]`, `[lyrics]` |
| No telemetry, no analytics, no account | no such code exists in the repository |
| Untrusted input handling for media, MIDI, plugins, scripts and MCP calls | `engines/phairdj-audio`, `engines/phairdj-midi`, `platform/phairdj-plugins` |
| Agent bridge: permission-gated, rate-limited, safe-mode-aware, audited | `platform/phairdj-plugins/src/mcp/`, `apps/desktop/src/mcp.rs` |
| Plugin and script isolation — **planned for Phase 2, not in place yet** | `platform/phairdj-plugins/src/js/`, `platform/phairdj-plugins/src/clap/` (placeholders; no host, no sandbox, no runtime loading) |
| Audited actions of the agent bridge | `platform/phairdj-plugins/src/mcp/audit.rs` |
| Dependency licence and vulnerability gates | `deny.toml`, `cargo deny check licences`, `cargo audit`, CI jobs "Licences" and "Security audit" |
| No TypeScript or web view in the shipped application | `scripts/validate-repo.sh` |

A change that weakens one of these properties needs the review of the
Security Engineer and an update of this document.

The extensibility surface of the project is not of one kind, and the
table above says which part of it is real today:

- **`platform/phairdj-plugins/src/mcp/` is the live surface.**  It is
  the bridge for external agents.  Every call is checked against the
  permissions the user granted, the default policy grants nothing, the
  bridge is rate limited, the safe mode keeps the tools that move the
  decks out of reach, and every call is written to the audit log
  (`platform/phairdj-plugins/src/mcp/audit.rs`).  The desktop shell
  adds the default-deny access of the user and the safe mode
  (`apps/desktop/src/mcp.rs`).
- **`platform/phairdj-plugins/src/js/` and
  `platform/phairdj-plugins/src/clap/` are placeholders of Phase 2.**
  They carry no host, no sandbox, no scanner and no watchdog yet, and
  the application loads neither a JavaScript plugin nor a CLAP plugin
  at runtime.  No isolation is claimed by them today: the property
  holds only once the hosts exist and have been reviewed and audited.

## 6. Disclosure policy

- The maintainers work with the reporter on a private fix.
- A public advisory is written when the fix is released, unless the reporter
  asks for a different timeline or the maintainers judge that an immediate
  disclosure would endanger users.
- The reporter is credited in the advisory unless they prefer otherwise.
- The advisory names the affected versions, the impact, and the fixed
  version.

## 7. Security-relevant files

- [`SECURITY.md`](SECURITY.md) — this document
- [`PRIVACY.md`](PRIVACY.md) — what data exists, and where it is stored
- [`AGENTS.md`](AGENTS.md) — ROLE-06 Security Engineer, the review matrix
- [`QUALITY.md`](QUALITY.md) — the security and privacy acceptance dimension
- [`THIRD_PARTY.md`](THIRD_PARTY.md) — the dependency inventory
- `deny.toml` — the machine-enforced licence allow list
