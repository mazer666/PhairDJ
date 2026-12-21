# Privacy Policy of PhairDJ

**Last updated:** 2026-12-21
**Applies to:** PhairDJ for macOS and PhairDJ for Linux, version 0.1.0

PhairDJ is a DJ application for people who own their music. The privacy
policy is therefore short, because the application does not do what most
applications do.

---

## 1. The short version

* PhairDJ **does not collect** personal data.
* PhairDJ **has no account**, and it asks for no registration.
* PhairDJ contains **no advertising, no analytics, and no telemetry**. There
  is no code in the repository that measures what you do and sends it away.
* PhairDJ **does not send** anything to a server by itself. The only network
  paths that exist are opt-in, and they are described in section 5.
* Your music **stays on your machine**. The analysis, the beat detection, the
  stem separation and the lyrics alignment all run locally.
* When you share something — through a plugin, a script, or the MCP bridge —
  **you** do it, and the application tells you what left the machine.

## 2. What PhairDJ stores, and where

Everything PhairDJ writes lives in the application data directory of your
user account. Nothing is written outside it, except the files you yourself
open, read, or save.

| What | Where | Why |
|---|---|---|
| Your settings | the application data directory — `settings.toml` | The settings of an application belong to the user. The shipped defaults live in the application itself and are never modified. |
| The library database | the application data directory — `library.db` | It holds the index of your collection: file paths, title, artist, duration, BPM, analysis and stem state. It is an index, not a copy of your music. |
| The stem cache | the application data directory — `cache/stems/<track>/` | The separated stems of a track. Derived data: it can be deleted at any time, and the original track is never modified. The cache is pruned to the size limit in the settings. |
| Downloaded AI models | the application data directory — `models/` | The separation model, fetched once by the application when you ask for it. It is a program artefact, not your data. |
| Your keymap | the application data directory — the user copy of the keymap | Your bindings are yours; the shipped defaults stay untouched. |
| Your macros | the application data directory — the macro store | Recorded transitions are your work. They are user data and are treated as precious. |
| The music itself | **wherever you keep it** | PhairDJ never copies, moves, or rewrites your audio files. |
| Log output | the console of the application | Diagnostics are written to the terminal, not to a file, and contain no audio content. |

**The exact directories**

| Platform | Application data directory |
|---|---|
| macOS | `~/Library/Application Support/PhairDJ/` |
| Linux | `~/.local/share/PhairDJ/` (data) and `~/.config/PhairDJ/` (settings) |

Windows is a later platform; the paths for it are documented in the settings
file once the platform is supported.

## 3. The permissions PhairDJ asks for

PhairDJ runs as a normal desktop application under your user account. It
reads the folders you point it at and writes only into its own application
data directory.

| Access | Why |
|---|---|
| The music folders you select | PhairDJ scans, analyses and plays the files you chose. |
| The application data directory | Settings, library index, stem cache, models, macros. |
| Audio devices | Playback, and the cue output in the headphones. |
| MIDI devices | Controller input and MIDI learn, when you use them. |

PhairDJ asks for **no network permission by default**. Where the platform
requires an explicit declaration for network access, it is only requested for
the opt-in paths of section 5.

## 4. The local analysis

The heart of the application is analysis that runs on your machine:

- **Beat and tempo detection** read the audio file. The result is a number in
  the library database.
- **Stem separation** runs through a local model. On Apple Silicon, MLX
  accelerates it; on other platforms, ONNX Runtime runs the same model. The
  model file is downloaded once from a public model host when you trigger the
  download; the download sends no information about you or your music.
- **Lyrics alignment** runs locally on the separated vocal stem when the
  model is available.

None of these steps sends audio, metadata, or identifiers anywhere. The
intermediate results stay in the application data directory.

## 5. The two opt-in network paths

Both are **off by default** and both are documented in
`config/defaults.toml`.

### 5.1 Online lyrics lookup

Setting: `[lyrics] online_lookup = false` (default).

When you switch it on, PhairDJ asks the configured lyrics service
(`[lyrics] online_service_url`, by default a public, account-free API) for
the lyrics of a track. The request contains **only** the artist, the title,
and the duration of the track, so that a matching timestamped lyric file can
be found. No audio, no file path, no identifier of your machine, and no
personal data are sent. Turning the setting off stops the requests
immediately.

### 5.2 Download of the AI model

When you trigger the download of the separation model, the model file is
fetched from a public model host. The request is an ordinary file download
and carries no information about you or your music.

### 5.3 Update check

The setting `[network] update_check = false` exists and is off by default.
No update check is implemented in the current version; when one is added, it
will be opt-in and will send nothing but a version check.

## 6. What you share yourself

PhairDJ has three extension points, and each of them can move data out of
the application — under your control, and never silently.

| Extension point | What you share | What PhairDJ does |
|---|---|---|
| **CLAP plugins** (a plugin you installed) | the audio and the control data you route through it | A plugin is third-party code in your own process. Choose plugins whose behaviour you trust, and use the mixer routing to limit what they see. |
| **JavaScript scripts** | whatever the script reads and sends | Scripts run in a sandbox. The script decides what it sends, and where it sends it. The script's own code is yours. |
| **MCP bridge** (an external AI agent) | the state the agent asks for and the actions it triggers | The bridge exposes a defined set of tools and records the actions in an audit trail. Whether you connect an agent at all is your decision, and the tools it can call are limited to what the bridge offers. |

If you connect an external service to one of these, that service receives
what you hand it. PhairDJ does not add anything to it and does not send
anything behind your back.

## 7. Deleting your data

PhairDJ stores nothing on a server, so there is nothing to delete there.

To remove what the application holds on your machine:

- **Settings and keymap** — delete `settings.toml` and the user keymap in
  the application data directory.
- **Library database** — delete `library.db`. It is an index; your music
  files are not affected.
- **Stem cache** — delete the `cache/` directory, or let the application
  prune it to the configured size limit.
- **Downloaded models** — delete the `models/` directory.
- **Macros** — delete the macro store in the application data directory.
- **Everything at once** — delete the application data directory. The
  application starts with the shipped defaults and an empty library.
- **The application itself** — remove the program files as your operating
  system describes.

Your music files are never touched by any of these steps, and the application
never deletes a file you opened.

## 8. Children

PhairDJ is a tool for adults. It collects no data, so there is nothing it
would collect from a child either.

## 9. Transparency and changes

PhairDJ is open source under the GNU Affero General Public License v3.0 or
later. Everyone can read what the application does with your data — the
source is the proof, not a promise. The licence text is in [`LICENSE`](LICENSE)
and [`LICENSES/AGPL-3.0-or-later.txt`](LICENSES/AGPL-3.0-or-later.txt).

Every change to this policy is a change in the repository, with the date in
the header of this file.

## 10. Contact

Questions about this policy or about the privacy of your music belong to the
maintainers of the project:

* through the issue tracker of the repository:
  <https://github.com/mazer666/PhairDJ/issues> — a privacy question is a
  public question, and it is answered there.
* **Open point for the project owner:** the stores ask for a contact address
  that a user without an account can reach. A postal address and an e-mail
  address of a person have to be entered here before the first publication;
  the repository address alone does not answer a user who has no account.
