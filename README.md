# PhairDJ

> An open-source DJ application: two decks, phrase-aware mixing, local AI stems,
> and a workflow you can automate. Free, local, no subscriptions.

**Status:** Pre-release — the project foundation is in place, the audio engine milestone follows.
**Licence:** AGPL-3.0-or-later
**Platforms:** macOS (Apple Silicon) and Linux first, Windows later.

---

## What PhairDJ is

PhairDJ is a DJ software written in Rust. It aims at the workflow of a
professional DJ application — two decks, a mixer with EQ and filters, beat
aligned transitions, hot cues, loops, local stem separation — with three
commitments that the commercial tools in this space do not make:

1. **Open.** The whole application, including the audio engine, is free and
   open source under the AGPL-3.0-or-later licence.
2. **Local.** Your library, your analysis, your AI models, your data. No
   account, no cloud, no telemetry, no phone-home.
3. **Scriptable.** Every manual transition can be recorded as a macro and
   replayed later; an MCP bridge lets an AI agent drive the decks.

## Clean-room origin

PhairDJ is an independent, clean-room implementation. It is **not** a port,
a decompilation, or a re-skin of any commercial DJ product. Every behaviour
is derived from public documentation, from observation of publicly documented
behaviour, and from the requirements in this repository. No proprietary code,
assets, artwork, or trademarks of third-party products are included.

Algoriddim, DJ Pro and related names are trademarks of their respective
owners. This project is not affiliated with, endorsed by, or derived from
them; the name is used only to describe the category of software and the
feature set that PhairDJ implements independently.

## Feature scope

| Area | Scope |
| --- | --- |
| Decks | Two decks, transport, cueing, loops, hot cues, pitch fader, key lock |
| Mixer | Crossfader with configurable curves, three-band EQ, channel filters, master |
| Analysis | Beatgrid and BPM detection, phrase and section markers |
| Stems | Local stem separation (4/6 stems), no upload, cached locally |
| Macros | Record a manual transition, edit it, replay it beat-locked or exactly |
| Lyrics | Local LRC import, timed line display |
| MIDI | MIDI learn, keyboard control, controller mapping |
| Extensibility | CLAP plugin hosting, JavaScript scripting, MCP bridge for agents |
| Library | Local SQLite library, folder import, search, analysis state |

Deliberately out of scope: video mixing, streaming-service clients, cloud
libraries, accounts, and subscriptions.

## Repository layout

```text
PhairDJ/
├── core/            shared vocabulary: identifiers, settings, errors
│   ├── phairdj-core
│   ├── phairdj-library
│   └── phairdj-macros
├── engines/         media and protocol engines
│   ├── phairdj-audio      mixer and playback engine (native core + Rust facade)
│   ├── phairdj-midi
│   └── phairdj-stems
├── formats/         pure format transforms
│   └── phairdj-lyrics
├── platform/        host integrations
│   └── phairdj-plugins    CLAP, JavaScript and MCP hosts
├── apps/            executable shells
│   └── desktop            the application (plain Rust user interface, iced)
├── config/          shipped defaults, keymap, settings schema
├── docs/            architecture, decisions, acceptance, project planning
├── project/         machine-readable project plan
└── scripts/         repository gates
```

The dependency direction is strictly downward: `core` depends on nothing,
`formats` on `core`, `engines` on `core` and `formats`, `platform` on
the layers below, and `apps` on everything. The rule is enforced by
`scripts/validate-repo.sh` in CI.

## Documentation

| Document | Purpose |
| --- | --- |
| [REQUIREMENTS.md](REQUIREMENTS.md) | The requirements baseline with acceptance criteria |
| [ROADMAP.md](ROADMAP.md) | Milestones, gates and the release plan |
| [ARCHITECTURE.md](ARCHITECTURE.md) | System architecture and module boundaries |
| [QUALITY.md](QUALITY.md) | The acceptance model across all quality dimensions |
| [AGENTS.md](AGENTS.md) | How agents and contributors work in this repository |
| [GLOSSARY.md](GLOSSARY.md) | Domain vocabulary |
| [WHERE_TO_CHANGE.md](WHERE_TO_CHANGE.md) | Where to change what |
| [docs/adr/](docs/adr/) | Architecture decision records |
| [docs/acceptance/](docs/acceptance/) | Acceptance protocol and coverage |
| [docs/project/](docs/project/) | Project plan, risks, decision log |
| [docs/legacy/](docs/legacy/) | Archive of the previous PhraseDJ documents |

## Building and testing

The repository uses a Rust toolchain (see `rust-toolchain.toml`).

```bash
make ci        # the full gate: structure, formatting, lint, tests, native tests, licences
make ci-rust   # the gate without the native audio toolchain
make test      # the Rust test suite
make structure # the structural gate only
```

Requirements for the full gate: a Rust toolchain, CMake and a C++ compiler,
and the PortAudio development headers.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Contributions are licensed under
AGPL-3.0-or-later.

## Security and privacy

See [SECURITY.md](SECURITY.md) and [PRIVACY.md](PRIVACY.md). PhairDJ sends no
telemetry and requires no account.

## Third-party components

See [THIRD_PARTY.md](THIRD_PARTY.md) for the dependency inventory and the
licence compatibility statement.
