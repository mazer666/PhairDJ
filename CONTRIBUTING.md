# Contributing to PhairDJ

Thank you for contributing. PhairDJ is developed with the help of coding
agents, but every contribution follows the same rules as a human one: the
requirements come first, the code is real, and the evidence is written down.

The project is licensed under **AGPL-3.0-or-later**. See
[`LICENSE`](LICENSE) and [`LICENSES/AGPL-3.0-or-later.txt`](LICENSES/AGPL-3.0-or-later.txt).

---

## 1. Before you change anything

1. Read [`README.md`](README.md) and [`AGENTS.md`](AGENTS.md).
2. Read [`WHERE_TO_CHANGE.md`](WHERE_TO_CHANGE.md) — it tells you which files
   own the change you have in mind, and which gates have to run afterwards.
3. Read [`QUALITY.md`](QUALITY.md) — it defines what "accepted" means.
4. Read the requirement for the behaviour you want to change. The requirement
   baseline (`REQUIREMENTS.md`) is maintained by the Product & Requirements
   Steward; if the behaviour is not covered by a requirement, that is a
   conversation to start before writing code.
5. Use the vocabulary of [`GLOSSARY.md`](GLOSSARY.md).

## 2. Contribution licence agreement

Every contribution is made under the AGPL-3.0-or-later licence of the
project. By submitting a pull request you confirm that:

- you are the author of the contribution, or you have the right to submit it
  under those terms,
- you accept that the contribution is distributed under
  **AGPL-3.0-or-later**,
- the contribution does not contain code from a source whose licence is
  incompatible with AGPL-3.0-or-later (permissive licences, LGPL and GPL with
  the additional permission of linking, and the licences listed in
  `deny.toml` are acceptable; "source available", proprietary, or
  non-commercial licences are not),
- you have added every new dependency to [`THIRD_PARTY.md`](THIRD_PARTY.md).

New dependencies need a licence check, a security check, and a review by the
Chief Architect and the Security Engineer before they are merged.

## 3. Branches and commits

**Branches**

- `main` is the branch of the project and is only written by the project
  owner.
- Work on a topic branch named `<type>/<short-topic>`, for example
  `feature/beatgrid-detection` or `fix/decoder-seek`.
- Keep the branch focused on one topic. A branch that changes behaviour,
  refactors a module, and updates the documentation of two unrelated areas is
  hard to review and will be asked to split.

**Commits**

- Conventional Commits: `<type>(<scope>): <subject>`, with an optional
  body and footer.

  ```text
  feat(audio): add sample-accurate hot cue triggering
  fix(library): keep analysis state after a failed import
  docs(glossary): distinguish sync from key lock
  refactor(core): split config.rs into audio and library modules
  test(stems): cover the stitch of a four-stem result
  chore: pin the vendored mlx-sys bindings
  ```

- Types in use: `feat`, `fix`, `docs`, `refactor`, `test`, `perf`,
  `build`, `ci`, `chore`.
- The subject line is imperative, in the lower case, without a trailing
  period.
- One logical change per commit.
- The body explains *why*, when the reason is not obvious from the diff.
- Every commit carries a `Signed-off-by:` line (`git commit -s`) — the
  Developer Certificate of Origin. You keep your copyright; you grant the
  licence for the contribution.
- **The project owner creates the commits on `main` and pushes.** If you work
  with an agent, the agent prepares the change and the owner commits it.

## 4. What a change must contain

- [ ] The behaviour matches the requirement, or a Change Request in
      `docs/cr/` accompanies the change.
- [ ] The layer boundaries are respected (`core` → `formats` → `engines` →
      `platform` → `apps`); the structural gate enforces this.
- [ ] Tests exist for the behaviour that changed, and they pass.
- [ ] No stub, dummy return value, or mock simulation is presented as
      working functionality (`QA-003`).
- [ ] Configuration, defaults, and thresholds stay in `config/`; nothing is
      hard-coded in a module.
- [ ] New dependencies are reviewed and recorded in `THIRD_PARTY.md`.
- [ ] Hand-written source files stay within `CODE-001` (target ≤ 600 lines,
      hard maximum 900).
- [ ] Every new source file carries
      `SPDX-License-Identifier: AGPL-3.0-or-later`.
- [ ] The documentation that describes the change is updated in the same
      commit (`QUALITY.md`, `AGENTS.md`, `GLOSSARY.md`,
      `WHERE_TO_CHANGE.md`, `PRIVACY.md`, `THIRD_PARTY.md`, as applicable).
- [ ] No measured value is stated that was not measured (`QUAL-001`).
- [ ] No acceptance criterion was weakened.

## 5. Local verification

The Makefile mirrors what the CI pipeline runs.

```bash
make ci-rust   # structure gate, formatting, clippy, tests — no native toolchain needed
make ci        # the full gate, including the native engine build and its tests
```

Individually:

```bash
make structure   # bash scripts/validate-repo.sh
make fmt-check   # cargo fmt --all -- --check
make lint        # cargo clippy --workspace --all-targets --all-features -- -D warnings
make test        # cargo test --workspace --all-features
make test-native # CMake build of the C++ engine plus ctest
make licenses    # cargo deny check licences
make audit       # cargo audit
```

**Notes for constrained environments**

- `make ci-rust` is the gate to run first; it needs no native library.
- The native engine is built with CMake into
  `engines/phairdj-audio/native/build`; the Rust build finds it through
  `PHAIRDJ_AUDIO_LIB_DIR`, which the Makefile exports.
- Without network access, configure the native build with
  `-DPHAIRDJ_FETCH_GTEST=OFF`; GoogleTest is otherwise fetched at configure
  time.
- On a small machine, run one cargo command at a time and cap the jobs
  (`--jobs 2`). Two cargo processes in the same workspace block each other.
- `make licenses` and `make audit` need `cargo-deny` and `cargo-audit`.

## 6. System dependencies

| Purpose | macOS | Debian / Ubuntu |
|---|---|---|
| Rust toolchain | `rustup` | `rustup` |
| CMake | `brew install cmake` | `sudo apt-get install cmake` |
| C++ toolchain | Xcode command line tools | `sudo apt-get install build-essential` |
| PortAudio (audio I/O) | `brew install portaudio` | `sudo apt-get install portaudio19-dev` |
| libsndfile (audio files) | `brew install libsndfile` | `sudo apt-get install libsndfile1-dev` |
| pkg-config | `brew install pkg-config` | `sudo apt-get install pkg-config` |

The UI is plain Rust (iced). There is no Node toolchain, no `pnpm`, and no
TypeScript in this repository — a change that reintroduces one is rejected by
the structural gate.

## 7. Security rules for contributors

- **Never report a vulnerability through a public issue.** Use the private
  channel described in [`SECURITY.md`](SECURITY.md).
- Treat every input as untrusted: audio files, MIDI messages, plugin bundles,
  scripts, MCP tool calls, and the settings file.
- Do not add a network call without a review by the Security Engineer, a
  default-off configuration, and an entry in [`PRIVACY.md`](PRIVACY.md).
- Do not add telemetry, analytics, or an automatic cloud request. PhairDJ is a
  local application.
- Do not log file contents, user names, or track metadata beyond what a
  local diagnostic needs.
- Do not weaken the sandbox of a plugin, of a script, or of the MCP bridge.
- Do not commit secrets, tokens, or personal data into the repository, and
  keep secrets out of the configuration files.
- The audio callback must stay allocation-free and lock-free.

## 8. Code of conduct

Be kind. Beginners are welcome. Bad-faith contributions are not. Technical
arguments are settled with measurements, not with seniority.
