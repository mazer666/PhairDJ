# Where to Change What

This file is written for someone who does **not** know the whole codebase.
Each section names the files to touch, the mandatory steps, and the gates that
have to run afterwards.

Keep this file current: when a change moves a responsibility to a different
file, this document is changed in the same commit.

> Status note: the requirement baseline (`REQUIREMENTS.md`), the roadmap
> (`ROADMAP.md`) and the architecture baseline (`ARCHITECTURE.md`) are
> maintained by other roles. Change them there — never keep a second copy of
> the same rule in another document. The change log exists
> (`CHANGELOG.md`, Keep a Changelog format); the release notes are written
> from it when a release is prepared.

---

## The map of the repository

This map only says where the code lives. The rules of the layering, the
threading model and the latency budget live in `ARCHITECTURE.md` and in
`docs/adr/`; they are not repeated here.

| Layer | Crate | What it holds |
|---|---|---|
| `core/` | `phairdj-core` | the shared vocabulary: the identifiers, the settings model, the error hierarchy |
| `core/` | `phairdj-library` | the local library database: the schema, the import, the search, the beatgrid |
| `core/` | `phairdj-macros` | the transition macros: the recording, the replay, the store |
| `formats/` | `phairdj-lyrics` | the lyrics formats: LRC and the forced-alignment data |
| `engines/` | `phairdj-audio` | the safe Rust façade over the native C++ engine in `engines/phairdj-audio/native/` |
| `engines/` | `phairdj-midi` | the MIDI devices, the raw-byte parser and the mapping |
| `engines/` | `phairdj-stems` | the local stem separation: the backends, the job queue, the cache |
| `platform/` | `phairdj-plugins` | the plugin hosts: CLAP, JavaScript and the MCP bridge |
| `apps/` | `phairdj-desktop` | the desktop shell (iced): the panels and the DJ studio |

The dependency direction is `core` → `formats` → `engines` → `platform` →
`apps`; the structural gate `scripts/validate-repo.sh` enforces it.

---

## I want to change a default setting, limit, or threshold

**Where**

- `config/defaults.toml` — the shipped, read-only defaults
- `config/schema.json` — the JSON schema that describes the settings file
- `core/phairdj-core/src/config.rs` — the loader of the settings: the
  merge of the user overrides, the version check and the atomic write
- `core/phairdj-core/src/config/sections.rs` — the typed settings model
  (`Settings`, `AudioSettings`, `LibrarySettings`, `MixerSettings`,
  `PlatterSettings`, `StemsSettings`, `LyricsSettings`, `UiSettings`,
  `NetworkSettings`) and the default of every section; the module is
  re-exported by `config.rs`, so the public API is the same from both places.
  `LibrarySettings` holds the music folders of the library: the music
  root (`music_root`, the first folder) and the other folders
  (`music_roots`, a list of paths, empty in a fresh installation,
  Wave 51).  The helpers `all_music_roots()` (the folders without
  duplicates), `add_music_root()` and `remove_music_root()` keep the
  list clean; `Settings::resolved_music_roots()` expands the home
  directory of every folder
  `UiSettings` holds the state of the quick library of the studio
  (`quick_library_expanded`), which the window reads at the start and
  writes when the pill of the quick library turns around, and the state
  of the drawers of the studio (`deck_a_drawer`, `deck_b_drawer` and
  `studio_drawer`), which the window reads at the start and writes when
  a drawer is opened or closed
- `core/phairdj-core/src/config/drawer_state.rs` — the states of the
  drawers of the studio: the drawer of a deck
  (`DeckDrawerState` — none, cues, fx, loops, grid, stems) and the
  drawer of the studio (`StudioDrawerState` — none, sampler, macros).
  The names of the states are the names in the file of the user; a name
  that is not a drawer is refused by the schema before it reaches this
  module.  The shell maps the states onto the drawers of the session
  (see `apps/desktop/src/drawers.rs`)
- `core/phairdj-core/src/config/` — the directory lookup and the
  diagnostics of the resolved paths.  `config/paths.rs` resolves the
  paths of the user in two ways: `user_config_directory()` and
  `resolve_user_settings_path()` resolve the path **without** writing
  anything into the directory of the host, `user_settings_path()` keeps
  creating that directory.  The name of the settings file lives in the
  constant `SETTINGS_FILE_NAME`.  A test that must not read the
  configuration of the machine it runs on uses
  `Config::load_with_user_file()` (`core/phairdj-core/src/config.rs`):
  the loader then reads the file the caller names, and the file of the
  host is never touched (Wave 52).
- `core/phairdj-core/src/config/time_display.rs` — the settings of the
  time readout of a deck: the threshold of the warning about the end of a
  track and the mode the readout starts in
- `core/phairdj-core/src/config/auto_gain.rs` — the settings of the
  loudness based auto gain: the target loudness, the headroom and the
  presets the user chooses from
- `core/phairdj-core/src/config/meters.rs` — the settings of the level
  meter of the master: the floor of the scale, the threshold of the
  limiter, the time of the peak hold and the time of the clip latch
  (`MeterSettings`), plus the points of the scale the meter names
- `core/phairdj-core/src/config/mixer.rs` — the settings of the mixer
  session: the split cue, the blend of the cue bus, the gain of the cue
  bus and the gain of the master output (`MixerSettings`), their defaults
  and their bounds; the studio reads the defaults from here, so that a
  value exists in exactly one place
- `core/phairdj-core/src/config/timing.rs` — the timing thresholds of
  the shell: the window of the double click (`ui.double_click_ms`), the
  wait of the faders before the file of the user is written
  (`mixer.save_debounce_ms`), the interval of the tick of the studio
  (`ui.studio_tick_ms`) and the limit of the quick library
  (`ui.quick_library_limit`), their defaults, their bounds and the
  helpers that turn a millisecond value into a duration.  A threshold of
  the shell belongs here and not in a module of the shell, so that the
  shell reads it from `phairdj_core::config` (AGENTS.md, rule 1.5)
- `core/phairdj-core/src/config/platter.rs` — the settings of the
  platter and the vinyl brake: the length of the ramp of the brake and
  the range of the jog bend (`PlatterSettings`), the ranges the user
  chooses from (`JogBendPreset`, ±25 %, ±50 %, ±75 %), plus the mapping
  of the position of a control onto the bend
- `core/phairdj-macros/src/config.rs` — the thresholds that belong to the
  macro crate alone (the schema has no `macros` section yet); this module
  is the only place where they are named
- `apps/desktop/src/panels/settings.rs` — the presentation of the settings
- `apps/desktop/src/panels/settings/music_folders.rs` — the editor of the
  music folders of the library: the field of the music root, the button
  that opens the native dialog of the system (`Browse ...`) and the list
  of the other folders with their remove buttons (Wave 51)
- `apps/desktop/src/panels/music_folders.rs` — the pills of the music
  folders: the button that opens the native dialog of the system
  (**+ Add Folder**) and one pill per folder, with the button that
  takes the folder out of the library again (Wave 51).  The row
  carries the button **Clean orphans** as well (Wave 52): it removes
  the tracks that no folder of the library covers any more
- `apps/desktop/src/app/folder_picker.rs` — the native dialog of the
  system that picks a music folder (Wave 51): `/usr/bin/osascript` on
  macOS, `zenity` or `kdialog` on Linux.  The dialog blocks, so it runs
  in a thread of its own; the shell keeps no dialog dependency
- `apps/desktop/src/app/music_folder_tests.rs` — the tests of the music
  folders of the library: a picked folder joins the library and the
  file of the user, a folder that is already there is not added twice,
  a folder can be taken out again, and a closed dialog is not a failure
- `apps/desktop/src/panels/settings/meters.rs` — the metering and clip
  latch section of the settings panel: the floor of the scale, the
  threshold of the limiter, the time of the peak hold and the time of
  the clip latch
- `apps/desktop/src/panels/settings/platter.rs` — the platter and vinyl
  brake section of the settings panel: the length of the ramp of the
  brake and the ranges of the jog bend
- `core/phairdj-core/src/config/platter.rs` — the ranges of the jog bend
  the panel offers (`JogBendPreset`, ±25 %, ±50 %, ±75 %) and the limits
  they may not cross; the panel itself only reads them from
  `phairdj_core::config`
- `apps/desktop/src/app/settings_apply.rs` — the settings that take effect
  without a restart of the shell
- `apps/desktop/src/app/settings_writer.rs` — the one writer of the
  settings file of the user: it builds the complete snapshot of the
  window (`snapshot`) and keeps the writes in order (`request`,
  `write_task`, `write_now`, `flush`).  Every change of the window that
  is written into the settings file goes through this module, so that
  two writes cannot overwrite each other
- `apps/desktop/src/app/settings_writer.rs` and
  `apps/desktop/src/app/update/settings.rs` — the **order of the
  answers** of the writes (Wave 49): the task of a write answers with
  the number of the write it wrote and the settings it wrote
  (`SavedSettings`), and the window drops an answer that is older than
  the write it already took over (`AppState::latest_saved_sequence`) or
  older than a write that was asked for and brings its own answer
  (`settings_writer::asked_sequence`).  A dropped answer changes
  nothing: the panel keeps its values and the audio streams are not
  opened again with the settings of an old write
- `apps/desktop/src/app/settings_writer_tests.rs` — the tests of the
  writer and of the order of its answers: the newest answer opens the
  audio streams again, a late answer changes nothing, and an answer
  that is older than the one the window holds is dropped
- `apps/desktop/src/app/boot.rs` — the start-up that resolves the settings
  and the directories

**Mandatory steps**

1. Change the value in `config/defaults.toml`.
2. Change the matching field, default and validation in
   `core/phairdj-core/src/config/sections.rs`.
3. Update `config/schema.json` (it rejects unknown keys).
4. Never hard-code the value anywhere else, and never in a UI file.

**Gates**

`make structure` · `make ci-rust` · `make licenses` (if a dependency
changed as well)

---

## I want to change the audio latency or the audio buffer

**Where**

- `config/defaults.toml` → `[audio] sample_rate`, `[audio] buffer_size`
- `engines/phairdj-audio/native/src/portaudio_backend.cpp` — device and
  buffer handling
- `engines/phairdj-audio/native/src/portaudio_runtime.cpp` — the
  process-wide owner of the PortAudio library
- `engines/phairdj-audio/native/src/engine.cpp` — the audio callback and the
  ring buffer wiring
- `engines/phairdj-audio/native/src/dsp.cpp` — the sample-rate conversion
  and the filter primitives
- `engines/phairdj-audio/native/src/deck_chain.cpp` — the signal chain of
  one deck (deck, EQ, effects, pitch)
- `engines/phairdj-audio/native/src/mixer.cpp` — the mixer and the
  crossfader
- `engines/phairdj-audio/native/src/limiter.cpp` — the limiter at the end
  of the master chain
- `engines/phairdj-audio/native/src/time_stretch.cpp` — the time stretching
  behind the pitch fader
- `engines/phairdj-audio/native/src/fx.cpp` — the tempo-synced effects
- `engines/phairdj-audio/native/include/phairdj_engine.h` — the C interface
  (it includes `phairdj_engine_types.h`, `phairdj_engine_analysis.h`,
  `phairdj_engine_sampler.h`, `phairdj_engine_preview.h`,
  `phairdj_engine_fx.h` and `phairdj_engine_platter.h`, so including it
  exports the whole ABI)
- `engines/phairdj-audio/src/ffi.rs` — the raw bindings that mirror the
  header
- `engines/phairdj-audio/src/lib.rs` — `EngineConfig`, `Engine` façade
- `engines/phairdj-audio/src/types.rs` — the public value types of the
  bridge
- `engines/phairdj-audio/src/mixer.rs` — the mixer controls of the façade
- `engines/phairdj-audio/src/devices.rs` — the enumeration and the selection
  of the output devices
- `engines/phairdj-audio/src/tempo.rs` — the key lock (master tempo)
- `engines/phairdj-audio/src/fx.rs` — the effect controls of the façade
- `engines/phairdj-audio/src/cue.rs` — the cue bus
- `engines/phairdj-audio/benches/latency.rs` — the benchmark harness
- `engines/phairdj-audio/tests/dsp_acceptance/slip_and_roll.rs` — the
  offline acceptance of the beat-roll and of the slip mode: the region of
  the roll holds the deck and keeps the output continuous, the hidden
  playhead runs over the region, and the release of the slip mode snaps
  the playhead forward to the track.  The measured values are written down
  in `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §14
- `engines/phairdj-audio/tests/dsp_acceptance/stereo_metering.rs` — the
  measurement that proves that the meters of the engine separate the two
  channels: a file with a signal in the left channel and silence in the
  right one is rendered offline, and the meters of the deck and of the
  master must report the signal on the left side and silence on the right
  side.  The measured values (deck A left 0.98853 / right 0.00000, master
  left 0.91994 / right 0.00000) are written down in
  `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §12.5
- `engines/phairdj-audio/tests/dsp_acceptance/crossfader_blend.rs` — the
  measurement of the audible blend of two decks: both decks play at the same
  time, both faders are open and the crossfader sits at the quarter point,
  and the render must carry the analytic sum of the two decks for every
  curve (constant power, linear, scratch cut).  Deck A carries a constant
  level and Deck B a tone of another frequency, so the two contributions are
  told apart in the render.  The measured values are written down in
  `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §12.7
- `engines/phairdj-audio/tests/dsp_acceptance/split_cue.rs` — the offline
  measurement of the split cue of the headphone bus (MIXER-010): a cued deck
  with a closed fader and a second deck on the master bus are rendered
  through `Engine::render_cue_block()`, and with the split engaged the left
  channel must carry the mono sum of the cue bus (0.1875) and the right
  channel the mono sum of the master bus (0.5), without a cross-leakage
  between the two.  Releasing the split brings the normal stereo blend back.
  The measured values are written down in
  `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §12.8
- `engines/phairdj-audio/tests/dsp_acceptance/priming.rs` — the deterministic
  priming of the offline render: a block is rendered only when every deck has
  delivered all of it, and the wait ends after a deadline, so that a
  measurement never depends on the scheduling of the producer thread and
  never hangs the suite.  The helpers of this module carry no test of their
  own — they are the reason why the measurement of the blend and of the
  slip mode is reproducible
- `apps/desktop/src/dj/audio_config.rs` — the audio configuration of the
  studio
- `apps/desktop/src/dj/reopen.rs` — the live reopening of the audio streams
- `scripts/check-rt-safety.sh` — the static audit of the realtime paths:
  the list of the functions that run in the audio callback, the list of
  the functions that do not run there, and the discovery that finds every
  `noexcept` function whose name looks like the name of a realtime
  function

**Mandatory steps**

1. Change the header first, then the FFI declarations, then the safe façade.
   The two sides must stay in sync character by character.
2. Keep the audio callback free of allocation, locks and system calls.
3. A new function of the callback goes into the list of the audited
   functions of `scripts/check-rt-safety.sh`; a new function of the
   control thread whose name looks like the name of a realtime function
   goes into the list of the functions that are not realtime, with the
   reason why.  The discovery of the script fails the gate for a
   function that is in neither list.
3. Rebuild the native library (the Rust build links it dynamically).
4. Measure the latency on real hardware; a change without a measurement is
   not accepted (`QUALITY.md`, section 4).

**Gates**

`make test-native` (CMake build plus `ctest`) · `make ci-rust` ·
`make dsp-verify` (the offline render-and-analyse suite of the engine and
the test of the crossfader curves, one after the other) ·
`bash scripts/check-rt-safety.sh` (the audit of the realtime paths) ·
a latency measurement on the reference machine

---

## I want to add a new engine or a new crate

**Where**

- the new crate, in the layer that owns it: `core/`, `formats/`,
  `engines/`, `platform/` or `apps/`
- `Cargo.toml` (workspace) — the `members` list
- the manifest of the new crate — it must inherit `license.workspace = true`
  and `publish.workspace = true`
- `THIRD_PARTY.md` — every new dependency
- `docs/adr/` — the decision, its reasons and its alternatives
- `WHERE_TO_CHANGE.md` — this file, so the next person finds the engine
- `GLOSSARY.md` — when the engine introduces new domain vocabulary

**Mandatory steps**

1. Check the layer direction: `core` may only use `core`; `formats` may
   use `core` and `formats`; `engines` may use `core`, `formats` and
   `engines`; `platform` adds `platform`; `apps` adds `apps`.
2. Put the engine behind an owned interface (a trait in the crate that
   defines the boundary), never behind a direct dependency on a third-party
   library.
3. Add the SPDX header to every source file.
4. Keep every source file within `CODE-001` (≤ 600 lines target, 900 hard
   maximum).

**Gates**

`make structure` (topology, licence inheritance, headers, file length) ·
`make ci-rust` · `make licenses` · review by the Chief Architect

---

## I want to add or change a user interface element

**Where**

- `apps/desktop/src/main.rs` — the iced application, the window settings and
  the module tree of the shell
- `apps/desktop/src/view.rs` — the layout of the window
- `apps/desktop/src/app.rs` and `apps/desktop/src/app/` — the state of the
  shell and its behaviour: `apps/desktop/src/app/boot.rs` (start-up),
  `apps/desktop/src/app/io.rs` (reads and writes),
  `apps/desktop/src/app/hotkeys.rs` (the shortcuts; it also decides whether a
  key belongs to the list of the library before the map of the window gets
  it — `the_key_belongs_to_the_list`),
  `apps/desktop/src/app/typing.rs` (the guard that keeps the keyboard
  with the DJ while he types in a text field, and the state of the
  gesture of the mouse that arms it),
  `apps/desktop/src/app/double_click.rs` (the double click of the DJ on
  the row of a track: it loads the track onto the deck that has the
  focus; the window of the double click is the setting
  `ui.double_click_ms` of the core),
  `apps/desktop/src/app/library_selection.rs` (the track the DJ has
  selected: a click on a row selects it, the arrow keys move the
  selection through the tracks the panel shows, the home key takes it to
  the first row, the end key to the last one, the page keys walk a page
  at a time, and the enter key loads the selected track onto the deck
  that has the focus; the place of the selection in the list is kept as
  well, so that a filter that hides the selected track moves the
  selection to the row that took its place instead of throwing it back
  to the first row; the list follows the selection, so that a filter
  that moves the selection brings its row onto the screen),
  `apps/desktop/src/app/library_scroll.rs` (the scroll of the two lists
  of tracks: the stable names of the scrollables, the shared height of
  a row of a track (`LIBRARY_ROW_HEIGHT`), the number of rows of a page
  (`measured_page_rows`, derived from the height of the area that shows
  the rows), the measurements the lists report, and the offset that
  brings the selected row into view),
  `apps/desktop/src/app/library_scroll_tests.rs` (the tests of that
  arithmetic: the exact offsets for an empty list, a list at the top,
  in the middle and at the bottom, and the size of a page),
  `apps/desktop/src/app/library_selection_tests.rs` (the tests of the
  selection: the click, the arrow keys, the enter key and the filter
  that moves the selection),
  `apps/desktop/src/app/library_navigation_tests.rs` (the tests of the
  navigation of the list: the home key, the end key, the page keys, the
  clamping on a short list, the guard of the typing and the scroll task
  that a filter answers when it moves the selection),
  `apps/desktop/src/app/drop.rs` (a dropped file),
  `apps/desktop/src/app/midi.rs` (the events of the controller),
  `apps/desktop/src/app/library_filter.rs` (the filters of the list: the
  search text, the harmonic filter and the crate filters, including the
  entry **All Tracks** that takes every crate filter away),
  `apps/desktop/src/app/settings_apply.rs`,
  `apps/desktop/src/app/audio_devices.rs`,
  `apps/desktop/src/app/analysis.rs`,
  `apps/desktop/src/app/paths.rs` (where the shipped configuration files are
  looked up), `apps/desktop/src/app/report.rs` (the diagnostic report)
- `apps/desktop/src/app/update.rs` and `apps/desktop/src/app/update/` — the
  answer to a message of the window: `update.rs` is the dispatcher and
  `update/shortcuts.rs` (the keyboard and the reference of the
  shortcuts), `update/library.rs` (the filters, the crates and the scan),
  `update/settings.rs` (the settings of the user) and `update/studio.rs`
  (the studio, the controller and the files that are dropped) carry the
  answers themselves.  A new message of the window gets its answer in the
  module that owns its topic
- `apps/desktop/src/app/message.rs` — the messages of the window
  themselves: a message names what the user did and carries what the
  answer needs.  The answer of a write of the settings file carries the
  number of the write (`SavedSettings`), so that the window can
  recognise an answer that arrives late (Wave 49)
- `apps/desktop/src/model.rs` — the pure part of the shell (the sorting and
  the formatting of the track list, and the hand-over of a track of the
  library to the studio)
- `apps/desktop/src/theme.rs`, `apps/desktop/src/theme/tokens.rs` and
  `apps/desktop/src/theme/studio.rs` — the colour tokens and the widget
  styles of the interface; no colour is named outside this module
- `apps/desktop/src/dj/preview.rs` — the preview of a track of the library on
  the cue bus: the button that starts it, the button that stops it and the
  state that is cleared when the preview ends by itself
- `apps/desktop/src/dj/session.rs` — the history of the session: the tracks of
  the library that played, the badge of a played track and the button that
  forgets the history.  The history lives in the run of the program and is
  never written to the disk.  The button that forgets it is the `CLR PLAYED`
  button of the library panel (`apps/desktop/src/panels/library.rs`); it only
  exists when the session played something
- `apps/desktop/src/dj/clone_deck.rs` — the instant double: the clone of a
  deck puts the same track onto the other deck, with the same tempo, the
  same key lock and the same place in the track.  A deck that plays is
  replaced only after the user confirmed it a second time.  The clone is
  reachable from the keyboard (`Intent::CloneDeck`, intent string
  `deck.A.instant_double`) and from a controller
  (`MidiTarget::CloneDeck`)
- `apps/desktop/src/app/library_drag.rs` — the drag of a track of the library
  into a manual crate: the track in the hand, the crate under the mouse and
  the cancellation of a drag that ends anywhere else
- `apps/desktop/src/panels/library.rs` — the frame of the library panel:
  the track list, the search field and the import
- `apps/desktop/src/panels/library/rows.rs` — the table of the tracks of
  the library: the row of every track with its grip, its title, its key,
  its audition, its load buttons, its pads and its crate.  The title and
  the artist are the area the DJ clicks: a single click selects the
  track, and the double click loads the track onto the deck that has the
  focus.  The row of the selected track wears the accent of the
  interface as its border.  Every row of the table and the head of it
  carry the shared height of a row of a track
  (`LIBRARY_ROW_HEIGHT`), so that the scroll of the list is exact
- `apps/desktop/src/panels/library/actions.rs` — the tools above the table:
  the search field, the actions of the library (**Rescan** scans every
  music folder of the library, Wave 51), the filter of the keys and
  the report of the last scan
- `apps/desktop/src/panels/studio/deck/filter.rs` — the filter of a deck and
  its resonance: the sweep with its readout, the `RES` row with the slider of
  the resonance (0.5 … 10.0) and the readout `Q 0.71`
- `apps/desktop/src/panels/settings.rs` — the resolved paths and the music
  root editor (the editor itself lives in
  `apps/desktop/src/panels/settings/music_folders.rs`)
- `apps/desktop/src/panels/diagnostics.rs` — the state of the application
  and the section *Live Audio Telemetry*: the truth of the engine that the
  tick read last
- `apps/desktop/src/panels/shortcuts.rs` — the reference of the keyboard
  shortcuts: every action of the vocabulary (`Intent::all()`), grouped into
  deck A, deck B, sampler and mixer & view, with the name of the action and
  the key combination of every binding.  The line of the quick library
  (**Expand / Compact Quick Library**) stands in the group **Mixer & View**
  with the name of its action (`action_label`) and its group
  (`category_of`).  An action without a key stands in
  the reference with the badge **UNBOUND**; a line that differs from the
  shipped map carries the badge **CUSTOM** and the button **Revert**.  The
  reference is
  opened by the `KEYS` button of the header (`apps/desktop/src/view.rs`)
  and by the shortcut `Ctrl+/`; the panel it opens is `Panel::Shortcuts`
  and it closes back to the panel the DJ came from
  (`apps/desktop/src/app/shortcuts.rs`).  The search field of the panel
  narrows the reference down to the lines that fit to the text (the
  key combination, the name of the action, the intent string or the word
  *unbound*, read without regard to the case); a group without a line
  that fits is not
  shown.  The button **Rebind** of a line arms the action, the next key
  the DJ presses becomes its key and the copy of the user is written
  with it; **Cancel** (or the escape key) stops the waiting.  The button
  **Revert** brings the shipped binding of that one line back and leaves
  the other changes of the user in place.  The button
  **Reset all** releases the changes of the user and brings the shipped
  bindings back
- `apps/desktop/src/dj/telemetry.rs` — the rows of the live telemetry of
  the engine (status, underruns, peaks, clips, transport, playhead, loop,
  slip mode, recorder, sampler).  The rows are read by the diagnostics
  panel and by the exported report, so the panel and the bug report never
  disagree
- `apps/desktop/src/app/report.rs` — the diagnostic report and the export
  with its section *live audio telemetry*
- `apps/desktop/src/panels/mod.rs` — the list of the panels
- `apps/desktop/src/panels/studio.rs` — the DJ studio panel; the row of the
  decks (deck A, the mixer and deck B) keeps the width it needs and scrolls
  sideways when the window is narrower, so the outer edge of a deck is never
  cut away; the width of the row, the width of the mixer and the gaps of the
  row live in this file
- `apps/desktop/src/panels/studio/decks_row.rs` — the row of the decks: it
  keeps the height of its content (a deck is never cut, the mixer keeps its
  panic mute, and the tabs of the drawer of a deck stay whole) and it
  scrolls **sideways only** — the wheel of the mouse moves the studio and
  not the row; the band under the row belongs to the scrollbar
- `apps/desktop/src/panels/studio/layout.rs` — the vertical budget of the
  studio: every part of the studio has its share of the height of the window
  of 840 pixels, and the sum of the shares stays inside the panel of the
  window, so the quick library stands above the lower edge of the window and
  the studio never scrolls; the heights of the rows of text and of the
  buttons are estimates that guard the budget, they do not measure the
  window; the budget is asked for with the flag of the expanded quick
  library (`studio_height(expanded)`), because an expanded quick library is
  taller than the panel on purpose: the studio scrolls then and the decks
  stay at the top of it; the budget of the row of the decks
  (`decks_row_height()`) is the taller of the card of a deck and the column
  of the mixer, plus the band of the scrollbar
- `apps/desktop/src/panels/studio/mixer.rs` — the mixer column of the
  studio: the meter of the master output, the crossfader with the curve of
  the session, the gain of the master, the blend and the gain of the cue bus
  side by side, and the panic mute; the column is wide enough for its two
  halves and low enough for the quick library; the height of the column
  (`MIXER_COLUMN_HEIGHT`) is the estimate that guards the budget of the row
  of the decks — the column has to stay lower than the card of a deck, or
  the row of the decks grows and the studio scrolls
- `apps/desktop/src/panels/studio/crossfader.rs` — the pills of the curve of
  the crossfader (*POWER*, *LINEAR*, *CUT*); they stand in the row of the
  mixer next to the name of the curve, and they keep the narrow padding of a
  label, so they stay inside the card
- `apps/desktop/src/panels/studio.rs` — the mixer column of the studio:
  the blend of the cue bus (*CUE MIX*), the gain of the cue bus (*CUE
  GAIN*) and the **SPLIT** button next to them, the switch that sends the
  cue bus to the left channel of the headphones and the master bus to the
  right one; the state of the switch lives in
  `apps/desktop/src/dj/mixer_state.rs`, the engine owns it and the studio
  reads it back (`apps/desktop/src/dj/readback.rs`)
- `apps/desktop/src/panels/studio/deck.rs` — one deck of the studio; the
  width of a deck (`DECK_WIDTH`) is the sum of its tempo strip, its platter,
  its channel strip, the gaps between them and the padding of its card, so a
  deck is never squeezed until a label of it breaks; the height of the card
  (`DECK_CARD_HEIGHT`) is the sum of the same parts in the other direction,
  and the waveform of a deck is a slim overview bar of 34 px
  (`WAVEFORM_HEIGHT`)
- `apps/desktop/src/panels/studio/deck/fx.rs` — the effect rack of a deck:
  the pills of the four effects, the controls of the effect in front and
  the mix of the rack
- `apps/desktop/src/panels/labels.rs` — the labels of the buttons: a label
  stays on one line (`one_line`) and a button that carries a short sign
  gets the padding of a small button (`tool_padding`), so a word is never
  broken in the middle
- `apps/desktop/src/drawers.rs` — the drawers of the studio and of a deck:
  the hot cue pads, the effect rack, the loops, the beatgrid editor and the
  stems of a deck, and the performance sampler and the transition macros of
  the studio.  A drawer is closed when the application starts without a
  setting of the user; the state of the open drawer lives in the window
  (`apps/desktop/src/app.rs`) and is kept between two starts
  (`apps/desktop/src/app/drawer_state.rs`).  The module also maps a drawer
  of the session onto the state of the file of the user and back
  (`DeckDrawer::state`, `DeckDrawer::from_state` and their counterparts of
  the studio)
- `apps/desktop/src/panels/studio/deck/drawer.rs` — the tabs of the drawer
  of a deck and the body of the open drawer
- `apps/desktop/src/panels/studio/deck/tempo.rs` — the tempo strip of a deck:
  the pitch fader, the range of the pitch and the readouts of the tempo;
  the strip is wide enough for its longest label (**KEY LOCK**), the sync
  button and the range of the pitch share a row, and the tap stands on a
  row of its own above the half and the double of the tempo, so that no
  word of the strip is broken (`TAP` was broken into *TA* / *P*)
- `apps/desktop/src/panels/studio/deck/channel.rs` — the channel strip of a
  deck: the equaliser, the filter with its resonance and the fader of the
  channel; every column of the strip has the same width and its fader the
  same height (`FADER_HEIGHT`), so the labels under the faders stand under
  each other on one line; the gaps between the columns
  (`EQ_COLUMN_SPACING`, `STRIP_SPACING`) are the room the strip takes from
  the mixer
- `apps/desktop/src/panels/shortcuts/summary.rs` — the summary bar of the
  reference of the shortcuts (the pills *All*, *Custom* and *Unbound*) and
  the prompt that asks what shall happen to a key that another action holds
- `apps/desktop/src/panels/studio/deck/hot_cues.rs`,
  `apps/desktop/src/panels/studio/deck/beat_roll.rs`,
  `apps/desktop/src/panels/studio/deck/loops.rs` and
  `apps/desktop/src/panels/studio/deck/mixer.rs` — the cue
  pads, the beat-roll pads, the auto loop and the mixer strip of a deck
- `apps/desktop/src/panels/studio/deck/header.rs` — the readouts above the
  platter of a deck: the beat counter, the time of the track, the remaining
  time and the length of the track, the pill that names the deck with the
  focus and the **CLONE** button that puts the track of the deck onto the
  other one
- `apps/desktop/src/platter.rs` — the vinyl jog wheel of a deck: the disc of
  vinyl, its grooves, the bezel in the colour of the deck, the label of the
  spindle and the marker of the playhead; the radii of the parts of the
  wheel (`platter_geometry`) are a pure function of the size of the wheel;
  the wheel is **one canvas**: the disc, the label and the time of the
  track are drawn into it (`PlatterProgram::draw`), because a read-out
  that stands beside the wheel can be covered by it — on macOS the stack of
  a canvas and a column lost the geometry of the canvas, and the DJ saw
  the time of a deck without its record
- `apps/desktop/src/panels/studio/ending_alert.rs` — the alert of the mixer
  about the deck whose track ends soon, and the gesture that rescues the set
- `apps/desktop/src/panels/studio/master_meter.rs` — the level meter of the
  master output: the bars, the scale with its numbers, the LEDs of the
  limiter and the badge of the clip
- `apps/desktop/src/panels/studio/level_bars.rs` — the shared helper that
  draws a level bar: the part of the scale a level fills, the colours of
  the zones it crosses and the marker of the peak that was held; the
  meter of the master and the meter of a channel are drawn by it
- `apps/desktop/src/panels/studio/deck/level_meters.rs` — the meters of a
  channel of a deck: the stereo level bars (left and right), the peak
  that was held and the badge of the clip (left and right counted apart),
  next to the channel fader
- `apps/desktop/src/panels/library.rs` — the load button of a track: it
  loads onto the deck that has the focus
- `apps/desktop/src/panels/studio/macros.rs` — the strip of the transition
  macros
- `apps/desktop/src/panels/studio/quick_library.rs` — the compact library of
  the studio; its load button loads onto the deck that has the focus.  The
  crate column lives in
  `apps/desktop/src/panels/studio/quick_library/crates.rs` and the track
  table in `apps/desktop/src/panels/studio/quick_library/table.rs`.  The
  title of a track is the area the DJ clicks: a single click selects the
  track, and the double click loads the track onto the deck that has the
  focus.  Every row of the table and the head of it carry the shared
  height of a row of a track (`LIBRARY_ROW_HEIGHT`), so that the scroll
  of the list is exact.  The quick library stands compact by default
  (`height(expanded)`): the pill **EXPAND** / **COMPACT** in the head row
  of the table grows the table to `EXPANDED_TABLE_HEIGHT` for a DJ who
  browses the crates and the tracks; the flag of the window
  (`AppState::quick_library_expanded`) carries the state of the pill, and
  the message `Message::ToggleQuickLibraryExpanded` turns it
- `apps/desktop/src/app/quick_library.rs` — the persistence of the state of
  the quick library: the setting `ui.quick_library_expanded` of the user
  (`settings_with_quick_library`, `persist_quick_library_expanded`).  The
  state is read at the start (`app/boot.rs`) and written when the pill
  turns around (`app/update/studio.rs`), so that the quick library is the
  way the DJ left it.  The file of the user is written as a whole, never
  edited in place
- `apps/desktop/src/app/drawer_state.rs` — the persistence of the state of
  the drawers: the settings `ui.deck_a_drawer`, `ui.deck_b_drawer` and
  `ui.studio_drawer` of the user (`settings_with_drawer_state`,
  `persist_drawer_state`, `drawers_from_settings`).  The state is read at
  the start (`app/boot.rs`) and written when a drawer is opened or closed
  (`app/update/studio.rs`), so that the studio shows the drawers the way
  the DJ left them.  The file of the user is written as a whole, never
  edited in place, and the write goes through the one writer of the
  settings file (`app/settings_writer.rs`)
- `apps/desktop/src/panels/studio/harmonic_badge.rs` — the harmonic badge in
  the centre of the studio: the relation of the two keys (`MATCH`,
  `HARMONIC`, `CLASH`), the switch of the harmonic filter of the library and
  the button that matches the library with the key of the focused deck
- `apps/desktop/src/dj/harmonic.rs` — the harmonic relation between the two
  decks, taken from the Camelot wheel of the library
  (`phairdj_library::camelot`), so that the badge of the studio and the
  smart crates cannot disagree
- `apps/desktop/src/dj.rs` — the studio: two decks and the mixer, driven by
  the real engine
- `apps/desktop/src/dj/decks.rs` — the accessors of the decks of the studio:
  the deck of a place, the keys that are on the decks and the mutable access
  a deck needs
- `apps/desktop/src/dj/audio_config.rs` — the audio configuration of the
  studio
- `apps/desktop/src/dj/auto_gain.rs` — the loudness based auto gain of a
  deck: the matching of a track to the target loudness of the user
- `apps/desktop/src/dj/loudness.rs` — the loudness measurement of a track
- `apps/desktop/src/dj/trim.rs` — the channel trim of a deck: the range, the
  decibel label and the reset to 0 dB
- `apps/desktop/src/panels/settings/auto_gain.rs` — the auto gain in the
  settings panel: the switch, the target presets and the headroom
- `apps/desktop/src/dj/loaded_track.rs` — the track that is loaded into a
  deck
- `apps/desktop/src/dj/beatgrid.rs` — the beatgrid of a deck
- `apps/desktop/src/dj/beatgrid_edit.rs` — the manual editing of the
  beatgrid of a deck: the downbeat under the playhead and the fine
  shift of the grid
- `apps/desktop/src/dj/constructors.rs` — the ways a studio comes into being
- `apps/desktop/src/dj/fx.rs` — the effects of a deck: the echo, the
  reverb, the slots of the rack and the switch between them
- `apps/desktop/src/dj/fx_modulation.rs` — the modulated effects of a
  deck: the flanger and the phaser, their parameters and the values
  they send to the engine
- `apps/desktop/src/dj/handles.rs` — what every message of the studio does
- `apps/desktop/src/dj/hot_cues.rs` — the four hot cue pads of a deck
- `apps/desktop/src/dj/key_lock.rs` — the key lock (master tempo) of a deck
- `apps/desktop/src/dj/loops.rs` — the auto loop of a deck and its sizes
- `apps/desktop/src/dj/macro_controls.rs` — the controls a macro drives
- `apps/desktop/src/dj/macros.rs` — the transition macros of the studio
- `apps/desktop/src/dj/messages.rs` — the messages of the studio and the
  commands it sends
- `apps/desktop/src/dj/background_messages.rs` — the answers of the work
  that runs in the background: the waveform, the analysis, the lyrics,
  the separation of the stems and the load of a sample
- `apps/desktop/src/dj/platter_control.rs` — the jog bend and the vinyl
  brake of a deck: the thresholds of the two controls, the forwarding
  to the engine and the watchdog that puts the bend back when the hand
  leaves the platter
- `apps/desktop/src/dj/meters.rs` — the arithmetic of the level meter of the
  master: the decibel scale, the peak hold and the clip latch, and the
  same peak hold for every channel of a deck
  (`refresh_channel_peak_hold()`)
- `apps/desktop/src/dj/readback.rs` — the one pass that reads the engine:
  the snapshot of the truth of the engine, the narrow door it is read
  through (`EngineTelemetrySource`) and the one place that applies it to
  the studio (`sync_from_engine_snapshot()`), among them the mixer strip
  of a deck and the position of the crossfader
- `apps/desktop/src/dj/mixer_state.rs` — the state of the mixer, among them
  the settings of the meter, the state of the clip latch and the held
  peak of every channel: `master_peak_hold` and `master_peak_hold_age`
  hold the left and the right channel of the master apart, exactly like
  `channel_peak_hold` does for a deck
- `apps/desktop/src/dj/pitch.rs` — the range of the tempo fader of a deck
- `apps/desktop/src/dj/reopen.rs` — the live reopening of the audio streams
- `apps/desktop/src/dj/stems.rs` — the separated stems of a deck
- `apps/desktop/src/dj/sync.rs` — the continuous sync lock between the two
  decks
- `apps/desktop/src/dj/types.rs` — the values the studio hands around
- `apps/desktop/src/dj/waveform.rs` — the waveform of a deck
- `apps/desktop/src/dj/waveform_store.rs` — the waveform of a loaded track:
  the cache of the library and its invalidation when the file changed
- `apps/desktop/src/dj/macro_arm.rs` — the armed macro: the macro that
  waits for the boundary of a phrase of a deck
- `apps/desktop/src/platter.rs` — the jog wheel of a deck: the click that
  toggles the transport, the turn of the wheel that bends the deck and
  the indicator of the bend and of the vinyl brake; the size of the wheel
  (`PLATTER_SIZE`) is the one part of a deck that never shrinks
- `apps/desktop/src/platter_bend.rs` — the maths of the hand on the
  platter: the angle of the pointer, the angle of a turn and the bend
  that a turn is worth
- `apps/desktop/src/waveform.rs` — the waveform of a deck and the peak
  meters
- `apps/desktop/src/waveform/loop_overlay.rs` — the shaded region of a
  running loop on the waveform of a deck: the translucent field over the
  frames the loop plays, with the brackets of the in and the out point
- `apps/desktop/src/phase_waveform.rs` — the zoomed waveform strip of the
  two decks
- `apps/desktop/src/camelot.rs` — the Camelot wheel and the harmonic fit
- `apps/desktop/src/midi.rs` — the MIDI hub of the shell
- `apps/desktop/src/midi/controls.rs` — the controls a MIDI control drives
- `apps/desktop/src/midi/target.rs` — the table of the targets a MIDI
  control can drive (`MidiTarget`) and the groups of the interface
  (`TargetGroup`)
- `apps/desktop/src/midi/hub.rs` — the hub of the shell: the device
  session, the bindings, the profile and the soft takeover
- `apps/desktop/src/midi/map.rs` — the binding map and the state of the
  MIDI learn
- `apps/desktop/src/midi/binding.rs` — the two kinds of binding (note and
  control change) and their stable names
- `apps/desktop/src/midi/profile.rs` — the built-in controller presets and
  the profile file of the user (`midi_profile.json`)
- `apps/desktop/src/midi/takeover.rs` — the soft takeover of the continuous
  controls
- `apps/desktop/src/midi/takeover_tests.rs` — the proof of the takeover
  for **every** continuous control of the reference profile (the
  `ddj_flx4_style` preset binds 38 of them)
- `apps/desktop/src/panels/settings/midi.rs` — the mapping table, the
  learn action and the controller presets in the interface
- `apps/desktop/src/mcp.rs` — the agent bridge of the shell: the access of
  the user, the safe mode and the audit log
- `apps/desktop/src/mcp/backend.rs` — the actions of the agent tools, carried
  out by the studio
- `apps/desktop/src/panels/settings/mcp.rs` — the agent bridge in the
  settings panel
- `apps/desktop/src/panels/lyrics.rs` and `apps/desktop/src/panels/lyrics/`
  — the lyrics panel of the studio (the *now* and the *next* line)
- `apps/desktop/src/drop.rs` — the audio files the user drops on the window
- `core/phairdj-core/src/types.rs` — shared value types that the interface
  uses (identifier types, normalised values)
- `core/phairdj-core/src/macro_channels.rs` — the single source of truth of
  the channels a transition macro may drive: the names of the channels, the
  control each of them drives, whether it belongs to the mixer or to a
  deck, and the range of the values it accepts.  The studio
  (`apps/desktop/src/dj/macro_controls.rs`), the bridge of the agents
  (`platform/phairdj-plugins/src/mcp/`) and the schema of the tool
  `create_macro` read the table from there
- `core/phairdj-core/src/macro_channels_tests.rs` — the tests of that
  table; they live in their own file so that the vocabulary stays short
  and readable (CODE-001)
- `config/keymap.toml` — the keyboard and controller bindings
- `core/phairdj-core/src/config/keymap.rs` — the vocabulary of the keyboard
  map: the `Intent` enum, the reading of an intent string and the writing of
  it back.  A new action of the studio needs a new intent there and a
  binding for it in `config/keymap.toml`.  The module is split into four
  files below `core/phairdj-core/src/config/keymap/`: `key_spec.rs` (the
  key of the keyboard), `binding.rs` (one binding and the outcomes of a
  rebinding), `map.rs` (the map and what the window does with it) and
  `persist.rs` (the file of the map).  The public path of every item stays
  `phairdj_core::config::keymap`
- `core/phairdj-core/src/types.rs` — the shared counts of the studio
  (`HOT_CUE_SLOT_COUNT`, `SAMPLER_PAD_COUNT`); a new kind of pad of the
  studio gets its count there, so that the keyboard map can name every pad
- `config/defaults.toml` → `[ui]` — display-related defaults, the
  threshold of the warning about the end of a track
  (`ending_soon_seconds`), the mode the time readout starts in
  (`time_remaining_mode`), the state of the quick library of the
  studio (`quick_library_expanded`) and the state of the drawers of the
  studio (`deck_a_drawer`, `deck_b_drawer` and `studio_drawer`)
- `core/phairdj-core/src/config/time_display.rs` — the settings of the
  time readout of a deck: the threshold of the warning about the end of
  a track and the mode the readout starts in

**Mandatory steps**

1. Keep the product logic out of the interface. The interface reads state and
   sends intent; the logic lives in `core/`, `engines/` or `platform/`.
2. Add a keyboard binding for every new action, using the intent-string
   format `<namespace>.<scope>.<action>[.argument]`.
3. Make the element reachable by keyboard alone and give it an accessible
   name (`QUALITY.md`, section 6).
4. Check that the element reflects the real engine state and never a
   simulated one.

**Gates**

`make ci-rust` · a manual walkthrough of the new flow on real hardware ·
accessibility review

---

## I want to change the behaviour of a deck or of the studio

**Where**

- `apps/desktop/src/dj/beatgrid.rs` — the beatgrid of a deck and the phase
  alignment
- `apps/desktop/src/dj/beatgrid_edit.rs` — the manual editing of the
  beatgrid: the downbeat under the playhead (`SetDownbeat`), the fine
  shift of the grid (`ShiftBeatgrid`) and the storage of both as a
  manual override
- `apps/desktop/src/panels/studio/deck/grid_edit.rs` — the row with the
  `GRID` buttons of a deck: the downbeat and the two shifts
- `apps/desktop/src/dj/filter.rs` — the channel filter of a deck and its
  resonance: the range of the resonance (0.5 … 10.0), the default of the
  deck (the Butterworth value), the clamp, the readout (`Q 0.71`) and the
  handlers (`set_filter()`, `set_filter_resonance()`, `reset_filter()`,
  `reset_filter_resonance()`)
- `apps/desktop/src/dj/filter_readout.rs` — the readout of the sweep of the
  filter: `FLAT`, `LPF 1.0kHz` or `HPF 632 Hz`.  The corner frequency comes
  from the engine (`DeckMixerState::filter_cutoff_hz`), the module holds no
  copy of the curve of the filter
- `apps/desktop/src/dj/beat_counter.rs` — the bar and beat counter of a
  deck: the four LEDs of the beat and the number of the bar
- `apps/desktop/src/dj/time_display.rs` — the time of a deck: the time
  that is left, the time that ran, the threshold of the warning about the
  end of a track and the text of the alert of the mixer
- `apps/desktop/src/panels/studio/deck/header.rs` — the readouts above
  the platter of a deck: the LEDs of the beat counter, the bar number and
  the time of the track
- `apps/desktop/src/panels/studio/ending_alert.rs` — the alert of the
  mixer about the deck whose track ends soon, and the *BLEND* gesture that
  rescues the set
- `apps/desktop/src/dj/focus.rs` — the focused deck of the studio: the deck
  the next action belongs to (`focused_deck`, `focused_deck_label()`,
  `set_focused_deck()`, `toggle_focused_deck()` and the notice of a refused
  deck)
- `apps/desktop/src/dj/macro_transition.rs` — the built-in transitions
  (*Cut*, *Echo Out*, *Filter Sweep*, *SmoothBlend*) and the **rescue
  blend** (`rescue_blend()`): the blend into the other deck because a track
  runs out
- `apps/desktop/src/dj/messages.rs` — the messages of the studio, among them
  `RescueBlend`, `SetFocusedDeck`, `ToggleFocusedDeck` and `ResetClipLatch`
- `apps/desktop/src/dj/meters.rs` — the level meter of the master: the
  decibel scale, the peak hold, the limiter and the clip latch
  (`refresh_clip_latch()`, `reset_clip_latch()`)
- `apps/desktop/src/dj/meters.rs` — the clip latch of the channels of a
  deck: the left and the right channel count their clips apart with the
  same helper as the master output (`refresh_channel_clip_latch()`,
  `reset_deck_clip_latch()` clears both sides of a deck)
- `apps/desktop/src/dj/meters.rs` — the wording of the badge of a clip
  (`clip_badge_label()`): the master output and the decks share it, so
  both badges read `CLIP L×3 R×2` in the same way
- `apps/desktop/src/dj/meters.rs` — the true peak hold of the master
  output: the left channel and the right channel hold their peak apart,
  with the same helper and the same time of the peak hold as the deck
  channels (`refresh_master_peak_hold()`)
- `apps/desktop/src/dj/meters.rs` — the peak hold of every channel of a
  deck: the same helper and the same time of the peak hold as the master
  (`refresh_channel_peak_hold()`)
- `apps/desktop/src/dj/mixer_state.rs` — the state of the mixer, among them
  `meter`, `clip_latch_remaining` and `clip_events`
- `apps/desktop/src/app/mixer_session.rs` — the persistence of the four
  controls of the mixer (the split cue, the blend of the cue bus, the gain
  of the cue bus and the gain of the master output) in the settings file of
  the user: `persist_mixer()`, `persist_mixer_edit()`, `flush_due()`,
  `flush_if_dirty()` and the window of the studio `MIXER_SAVE_DEBOUNCE`; a
  fader waits for that window, a switch is written right away, and a fader
  that still waits at the end of the session is written without waiting
- `apps/desktop/src/app.rs` — the `Drop` of the state of the window
  (`impl Drop for AppState`): it calls `mixer_session::flush_if_dirty()`, so
  that a control the DJ changed in the last moments of the session is not
  lost when the application ends
- `apps/desktop/src/app/update.rs` — the mixer that changed is written into
  the settings file, and the tick of the studio (33 ms) writes the fader
  that rested
- `apps/desktop/src/dj/mixer_state.rs` — the state of the meters of the
  channel strips, among them `channel_clip_latch`, `channel_clip_events`,
  `channel_peak_hold` and `channel_peak_hold_age`; the clip latches carry
  one entry per deck and one per channel (left and right), the peak holds
  do the same
- `apps/desktop/src/dj/mixer_state.rs` — the held peaks of the master
  output: `master_peak_hold` and `master_peak_hold_age` carry one entry
  for the left channel and one for the right channel
- `apps/desktop/src/panels/studio/master_meter.rs` — the meter in the
  interface: the bars, the numbers of the scale, the LED of the limiter and
  the badge of the clip (`CLIP L×3 R×2`); the two bars carry the peak hold
  of their own channel and the `PK` readout names the louder of the two
- `apps/desktop/src/panels/studio/level_bars.rs` — the drawing of a level
  bar that the meter of the master and the meter of a channel share
- `apps/desktop/src/panels/studio/deck/level_meters.rs` — the per-deck
  stereo level bars (left and right) with the true L/R peak holds, and the
  badge of the clip next to them: it names the side that reached the full
  scale (`CLIP L×3 R×2`) with the same helper the badge of the master uses
- `apps/desktop/src/dj/channel_meter_tests.rs` — the tests of the clip
  latch of the decks: the left and the right channel count their clips
  apart, and a reset clears both sides of a deck
- `apps/desktop/src/dj/hot_cues.rs` — the eight hot cue pads of a deck, in
  two banks of four
- `apps/desktop/src/dj/loops.rs` — the auto loop and its sizes; the
  read-back of the loop of every deck lives in `dj/readback.rs`
- `apps/desktop/src/dj/loop_tests.rs` — the tests of the read-back of the
  loop: the loop of the engine reaches the deck, and the deck follows the
  engine when it drops the loop
- `apps/desktop/src/dj/readback.rs` — the one pass that reads the engine:
  `EngineSnapshot` is the whole truth of the engine at one moment,
  `EngineTelemetrySource` is the narrow door it is read through, and
  `sync_from_engine_snapshot()` is the one place that applies it to the
  studio (the playhead and the transport of a deck, the loop that runs on
  it, the hidden playhead of the slip mode, the mixer strip of the deck,
  the position of the crossfader and the curve it follows, the level
  meters and their latches, the
  pads of the sampler, the underruns and the timer of the
  recorder).  The engine is the one that knows whether a loop runs, so
  the region that the interface shows is the region that runs (DECK-001)
- `apps/desktop/src/dj/readback_support.rs` — the helpers that the tests
  of the read-back share
- `apps/desktop/src/dj/readback_studio_tests.rs` — the tests of the
  read-back of the studio: the meters, the sampler, the recorder, the
  curve of the crossfader and the edge cases
- `apps/desktop/src/dj/readback_tests.rs` — the tests of the read-back: the
  truth of the engine reaches every deck at once, the decks keep their
  truth apart, a loop that the engine dropped is gone, a studio without an
  engine invents nothing, and the clip latch counts the clips of the
  engine
- `apps/desktop/src/dj/live.rs` — the tick of the studio, which reads the
  engine through the read-back (`refresh()`)
- `engines/phairdj-audio/src/mixer.rs` — `Engine::loop_region()`: the
  in-point and the out-point of the loop of a deck, `None` when the deck
  holds no loop
- `apps/desktop/src/dj/slip.rs` — the slip mode, the hidden playhead and the
  beat-roll pads
- `apps/desktop/src/dj/key_lock.rs` — the key lock (master tempo)
- `apps/desktop/src/dj/sync.rs` — the continuous sync lock between the two
  decks
- `apps/desktop/src/dj/pitch.rs` — the range of the pitch fader
- `apps/desktop/src/dj/fx.rs` — the effect controls of a deck
- `apps/desktop/src/dj/fx_modulation.rs` — the effect controls of the
  flanger and of the phaser
- `apps/desktop/src/dj/crossfader.rs` — the curve the crossfader follows:
  the curve of the session, the curve of the engine and `next_curve()`,
  the curve that follows a curve in the cycle of the mixer.  The curve of
  the session lives in the mixer (`dj/mixer_state.rs`), because the mixer
  owns the crossfader, and it is read back from the engine in
  `dj/readback.rs`
- `apps/desktop/src/dj/stems.rs` — the stem mixer of a deck
- `apps/desktop/src/dj/sampler.rs` — the four pads of the performance
  sampler and the choke group that lives in the studio; the state of the
  pads is read back from the engine in `dj/readback.rs`
- `apps/desktop/src/dj/sampler_kit.rs` — the persistence of the kit of the
  performance sampler (the file `sampler_kit.json`)
- `apps/desktop/src/panels/studio/sampler.rs` — the pads of the
  performance sampler in the interface
- `apps/desktop/src/panels/sampler_pads.rs` — the load of a sample from
  the library into a pad
- `engines/phairdj-audio/src/sampler.rs` — the façade of the performance
  sampler
- `engines/phairdj-audio/native/src/sampler.cpp` — the slots of the
  performance sampler in the real-time path
- `apps/desktop/src/dj/macros.rs` and `apps/desktop/src/dj/macro_controls.rs`
  — the recording and the firing of the transition macros
- `apps/desktop/src/dj/handles.rs` — what every message of the studio does
- `engines/phairdj-audio/src/tempo.rs` — the key lock in the engine
- `engines/phairdj-audio/src/fx.rs` — the effect controls of the façade
- `engines/phairdj-audio/src/cue.rs` — the cue bus of the engine
- `engines/phairdj-audio/src/mixer.rs` — the mixer controls of the façade
- `engines/phairdj-audio/src/mixer.rs` — `Engine::deck_mixer_state()`,
  `Engine::crossfader()` and `Engine::crossfader_curve()`: the read-back
  of the mixer chain of a deck (the equaliser, the trim, the fader, the
  filter, the DJ effects), the effective position of the crossfader and
  the curve it follows
- `engines/phairdj-audio/native/include/phairdj_engine.h` — `PhairdjDeckMixerState`
  and the getters of the C ABI (`phairdj_engine_get_deck_mixer_state()`,
  `phairdj_engine_get_crossfader()`, `phairdj_engine_get_crossfader_curve()`)
- `engines/phairdj-audio/native/src/mixer.cpp` — the implementation of the
  read-back; it reads the atomics of the deck chain and holds no lock
- `engines/phairdj-audio/native/src/deck_chain.cpp` — the signal chain of
  one deck
- `engines/phairdj-audio/native/src/time_stretch.cpp` — the time stretching
  behind the pitch fader
- `engines/phairdj-audio/native/src/fx.cpp` — the effects of the native
  engine
- `engines/phairdj-audio/native/src/mixer.cpp` — the mixer and the
  crossfader of the native engine

**Mandatory steps**

1. The studio drives the real engine. Every control change is forwarded to
   `engines/phairdj-audio`; a value that exists only in the user interface
   is a defect (`QUALITY.md`, section 1).
2. The position of a cue point and of a loop comes from the engine and
   stays sample-accurate; it is never estimated in the interface.
3. The key lock and the sync lock live in the engine. The user interface
   shows their state, it does not implement them.
4. Keep the decision logic separable from the engine call, so that the
   behaviour can be tested without an audio device.
5. The tick of the studio reads the loop of every deck back from the
   engine (`Engine::loop_region()`): the region that the interface shows
   is the region that runs, and a deck whose loop the engine drops runs
   no loop — the beat-roll on it is over as well.
6. The four controls of the mixer are settings of the user: they are
   written into the settings file, and the start-up reads them back into
   the studio.  A fader that moves waits for the window of the studio
   (`MIXER_SAVE_DEBOUNCE`) and is written once, so that a burst of steps
   does not fill the disk with the same write; a switch that is thrown is
   a decision and is written right away.

**Gates**

`make ci-rust` · `make test-native` for a change in the native engine · a
walkthrough with a real audio device and a second pair of ears

---

## I want to change the jog bend or the vinyl brake of a deck

**Where**

- `engines/phairdj-audio/native/include/phairdj_engine_platter.h` — the C
  ABI of the two platter controls (`phairdj_engine_set_jog_bend()`,
  `phairdj_engine_vinyl_brake()`)
- `engines/phairdj-audio/native/src/deck_platter.hpp` and
  `engines/phairdj-audio/native/src/deck_platter.cpp` — the jog bend and
  the ramp of the vinyl brake
- `engines/phairdj-audio/native/src/deck.cpp` — the place where the jog
  bend and the brake change the effective speed of a deck
  (`mix_constant_rate()`, `mix_braking_frames()`)
- `engines/phairdj-audio/native/src/deck_transport.cpp` —
  `Deck::start_vinyl_brake()`: the length of the ramp and its fade-out
- `engines/phairdj-audio/native/src/engine_platter.cpp` — the
  implementation of the C ABI
- `engines/phairdj-audio/native/src/engine_defaults.hpp` — the accepted
  ranges of the jog bend and of the brake
- `engines/phairdj-audio/src/platter.rs` — the façade of the façade:
  `Engine::set_jog_bend()`, `Engine::vinyl_brake()`
- `engines/phairdj-audio/native/tests/platter_test.cpp` — the tests of the
  native engine
- `engines/phairdj-audio/tests/platter.rs` — the tests of the Rust façade
- `config/defaults.toml` and `config/schema.json` — the `[platter]`
  section: the length of the ramp of the brake and the range of the bend
- `core/phairdj-core/src/config/platter.rs` — the settings of the platter
  (`PlatterSettings`) and the mapping of the position of a control onto
  the bend
- `apps/desktop/src/dj/platter_control.rs` — the studio side: the bend is
  clamped to the range of the settings, and the brake uses the length of
  the ramp of the settings

**Mandatory steps**

1. The jog bend multiplies the effective speed of a deck; the tempo ratio
   of the user is not touched by it. A bend that changes the tempo slider
   is a defect.
2. The ramp of the vinyl brake is advanced by the audio callback, frame by
   frame. It may not allocate, may not take a lock and may not call the
   system; a new function of the callback belongs in
   `scripts/check-rt-safety.sh`.
3. The brake fades the signal out at the end of its ramp, so that the
   pause that follows it cannot click.
4. The deck plays at the exact speed of its tempo slider again when the
   bend goes back to 1.0.
5. The length of the ramp and the range of the bend are settings of the
   user: they live in `config/defaults.toml` and are read through
   `phairdj_core::config`. A module that names one of them a second time
   is a defect.

**Gates**

`make test-native` · `bash scripts/check-rt-safety.sh` · `make ci-rust`

---

## I want to change the transition macros

**Where**

- `core/phairdj-macros/src/recorder.rs` — the recording of the control
  changes of the user
- `core/phairdj-macros/src/clock.rs` — the `SampleClock` of the crate: the
  position of a macro is counted in samples of the engine, not in beats of
  the interface
- `core/phairdj-macros/src/transition.rs` — the transition presets
  (*Smooth Blend*, *EQ Bass Swap*, *Echo Out*) and the mode of a
  transition.  The
  names of the channels they drive are **not** written here: they come from
  the curated set of `core/phairdj-core/src/macro_channels.rs`, and the
  helpers `CHANNEL_CROSSFADER`, `eq_low_channel()` and `echo_wet_channel()`
  are only the names of the crate of the macros for the studio and the
  bridge of the agents
- `core/phairdj-macros/src/replay.rs` — the beat-anchored replay
- `core/phairdj-macros/src/document.rs` — the JSON document of a macro
- `core/phairdj-macros/src/store.rs` — the portable store of the macros
- `core/phairdj-macros/src/config.rs` — the thresholds and the schema
  version of the macro crate
- `apps/desktop/src/dj/macros.rs` — the recording and the firing in the
  studio
- `apps/desktop/src/dj/macro_controls.rs` — the controls that a macro drives;
  the channel of the resonance of the filter of a deck is
  `deck.N.filter_resonance`.  A macro that an agent writes may only name the
  channels of the curated set, and that set lives in
  `core/phairdj-core/src/macro_channels.rs`: **the names of the channels,
  the scope of every channel (mixer or deck) and the range of its values
  live in the core crate** — the studio, the bridge of the agents and the
  schema of the tool `create_macro` read them from there, so that they
  cannot disagree about a name or about a range.  A new channel of the
  studio has to be added there; the bridge refuses a step that names a
  channel outside the set, and the studio replays only the steps it
  knows (PLUG-007, MACRO-008).
- `apps/desktop/src/dj/macro_transition.rs` — the built-in transitions of the
  mixer and the **rescue blend**: the blend into the other deck that the
  track-ending alert offers
- `apps/desktop/src/panels/studio/macros.rs` — the strip of the macros

**Mandatory steps**

1. The macro store is user data: it is never lost, and every document
   carries the schema version (MACRO-002).
2. A new document version needs a reader for the older versions. A document
   with an unknown newer version is refused, never guessed at.
3. The replay is anchored on the beatgrid, so a macro fired on another track
   follows the beat of that track.
4. The thresholds of the crate stay in `core/phairdj-macros/src/config.rs`
   until the settings schema owns them.

**Gates**

`make ci-rust` · the round-trip test (write, reopen, read back) · a
recorded and replayed transition on real hardware

---

## I want to change the phase waveform strip (the zoom of the two decks)

**Where**

- `apps/desktop/src/phase_waveform.rs` — the strip itself: the two decks
  around their playhead, the window that is visible and the ticks of the
  beatgrid (`visible_bin_range()`, `beat_ticks_in_window()`)
- `core/phairdj-core/src/config/phase_zoom.rs` — the zoom levels of the strip
  (0.5x, 1x, 2x, 4x), the bounds of the setting (0.5 … 4.0), the clamping of a
  factor and the width of the window that follows it (`zoom_window_seconds()`,
  `zoom_in()`, `zoom_out()`, `clamp_zoom_factor()`)
- `core/phairdj-core/src/config/sections.rs` — the zoom of the user as a
  setting: `UiSettings::phase_zoom_factor`
- `config/defaults.toml` and `config/schema.json` — the shipped zoom of the
  strip (`[ui] phase_zoom_factor`) and its bounds
- `apps/desktop/src/phase_waveform/zoom.rs` — the re-export of the core
  module, so that the shell and the core name the same levels
- `apps/desktop/src/dj/phase_zoom.rs` — the factor in the state of the
  studio: `DjState::phase_zoom_factor()`,
  `DjState::set_phase_zoom_factor()`, `zoom_phase_waveform_in()`,
  `zoom_phase_waveform_out()`
- `apps/desktop/src/app/phase_zoom.rs` — the persistence of the zoom in the
  settings file of the user (`persist_zoom()`, `persist_changed_zoom()`)
- `apps/desktop/src/app/boot.rs` — the start-up reads the zoom of the user
  into the studio
- `apps/desktop/src/app/update.rs` — the zoom that changed is written into
  the settings file
- `apps/desktop/src/dj/messages.rs` — `DjMessage::ZoomPhaseWaveformIn` and
  `DjMessage::ZoomPhaseWaveformOut`
- `apps/desktop/src/dj/update.rs` — the answer of the studio to the two
  messages
- `apps/desktop/src/panels/studio.rs` — the strip and the two buttons that
  zoom it (`phase_strip_view()`, `phase_zoom_controls()`)
- `apps/desktop/src/dj/phase_zoom_tests.rs` — the tests of the factor of the
  studio
- `apps/desktop/src/app/phase_zoom_tests.rs` — the tests of the zoom of the
  user in the settings file
- `apps/desktop/src/panels/studio/layout_tests.rs` — the test that the strip
  and its buttons build together

**Mandatory steps**

1. The playhead of a deck stays in the middle of the strip at every zoom
   level: the window grows and shrinks around it, it never moves away from
   the centre line.
2. The window is the base window divided by the factor; the beats of the
   beatgrid are counted in the window of the level, so a tick never sits
   outside of the window that is drawn.
3. A factor is always one of the shipped levels; the zoom stops at the
   tightest and at the widest level instead of running past them.
4. The factor is the truth of the session and lives in the state of the
   studio; a module that keeps a second copy of it is a defect.
5. The levels, the bounds and the clamping live in
   `core/phairdj-core/src/config/phase_zoom.rs`; the shell reads them from
   there and never hard-codes a level of its own.
6. The zoom is a setting of the user: it is written into the settings file
   when the DJ zooms the strip — with the buttons or with a shortcut — and
   the start-up reads it back into the studio.

**Gates**

`cargo test -p phairdj-desktop -- --test-threads=1` · `cargo clippy -p
phairdj-desktop --all-targets -- -D warnings` · `bash scripts/check-file-size.sh`

---

## I want to change the offline analysis (tempo, beatgrid, waveform)

**Where**

- `engines/phairdj-audio/src/analysis.rs` — the offline analysis of a file
  (tempo and the start of the beatgrid)
- `engines/phairdj-audio/native/src/bpm.cpp` — the tempo detection of the
  native engine
- `engines/phairdj-audio/native/src/decoder.cpp` — the decoding of the file
- `engines/phairdj-audio/src/lib.rs` — the façade of the analysis
- `core/phairdj-library/src/beatgrid.rs` — the persistence of the beatgrid
  (schema version 3)
- `core/phairdj-library/src/waveforms.rs` — the cached waveform of a track
  (schema version 8)
- `core/phairdj-library/src/schema.rs` — the schema and its version
- `apps/desktop/src/analysis.rs` — the analysis of a track and the storage
  of its grid
- `apps/desktop/src/app/analysis.rs` — the analysis of the tracks that are
  not finished yet: a track without a tempo, without a key or without a
  loudness
- `apps/desktop/src/dj/waveform_store.rs` — the waveform of a loaded track
  and the cache of the library

**Mandatory steps**

1. The analysis is offline: it must not interrupt the playback.
2. The manual override of the user wins over the detected beatgrid
   (BPM-003), and the two are stored separately.
3. A change of the stored beatgrid needs a schema version bump and a
   migration path; an existing library must still open.
4. Report the real-time factor only when it was measured on the machine in
   question.

**Gates**

`make ci-rust` · `make structure` · a migration test on a copy of a real
library · a measured result on real hardware

---

## I want to change a requirement, or change product behaviour

**Where**

- `REQUIREMENTS.md` — the requirement baseline (owned by the Product &
  Requirements Steward)
- `docs/cr/` — the Change Request that describes the change; the folder
  comes into being with the first Change Request
- `QUALITY.md` — when an acceptance criterion is added, removed or relaxed
- `ROADMAP.md` — when a milestone scope moves (owned by the Product &
  Requirements Steward)
- the implementation that carries the behaviour
- `docs/acceptance/` — the acceptance record of the changed behaviour

**Mandatory steps**

1. Find the requirement. If the behaviour should actually change, write a
   Change Request first.
2. Never weaken an acceptance criterion as an implementation detail. A
   weakening is itself a change request and needs the Product &
  Requirements Steward, and the owner for milestone gates.
3. Update the acceptance scenarios, then implement, then record the evidence.

**Gates**

review by the Product & Requirements Steward and the QA Engineer ·
`make ci-rust` · an acceptance record in `docs/acceptance/`

---

## I want to change the licence of the project or of a dependency

**Where**

- `Cargo.toml` → `[workspace.package] license`
- `LICENSE` and `LICENSES/AGPL-3.0-or-later.txt`
- the SPDX header in every source file (search for
  `SPDX-License-Identifier:`)
- `deny.toml` → `[licenses] allow`
- `THIRD_PARTY.md`
- `SECURITY.md` and `PRIVACY.md` when the licence appears in the text

**Mandatory steps**

1. A licence change of the project itself is an owner decision.
2. A new dependency needs a licence check against the allow list of
   `deny.toml` before it may be added.
3. Update the third-party list in the same change.
4. An allowance that no dependency needs is removed: `cargo deny check
   licenses` must report no `license-not-encountered` warning, because an
   allowance nobody uses is a hole in the review and not a permission.
5. `THIRD_PARTY.md` §8 names exactly the licences of the allow list of
   `deny.toml`; a licence that is allowed but not listed there — or the
   other way round — is a stale document.

**Gates**

`make structure` · `make licenses` · `make audit` · `make ci-rust` (the
Rust-only gate runs the licence gate as well)

---

## I want to add a dependency

**Where**

- `Cargo.toml` — the workspace dependency table; individual crates inherit it
  with `workspace = true`
- the manifest of the crate that uses it
- `THIRD_PARTY.md` — the dependency row (component, version, licence, purpose)
- `deny.toml` — when the licence is not yet in the allow list
- `vendor/mlx-sys` — only for the pinned Apple MLX bindings

**Mandatory steps**

1. Explain why the standard library or the current dependencies cannot solve
   it.
2. Check the licence compatibility with AGPL-3.0-or-later.
3. Check the maintenance and security posture, and the binary and platform
   cost.
4. Check that the new dependency does not break the layer direction.
5. Record it in `THIRD_PARTY.md`, with the version taken from the
   `Cargo.lock` of the repository — never from memory.

**Gates**

`make ci-rust` · `make licenses` · `make audit` · review by the Chief
Architect and the Security Engineer

---

## I want to change the library database, the stem cache, or the macro store

**Where**

- `core/phairdj-library/src/schema.rs` — the schema, the schema version
  (currently 8), the `AnalysisState` and `StemsState` enumerations, and the
  loudness columns of schema version 4 (`loudness_lufs`, `peak_dbfs`,
  `true_peak_dbfs`)
- `core/phairdj-library/src/beatgrid.rs` — the persistence of the beatgrid
  of a track (the beatgrid table of schema version 3)
- `core/phairdj-library/src/connect.rs` — opening, querying, deleting
- `core/phairdj-library/src/import.rs` — scan and import
- `core/phairdj-library/src/search.rs` — the search query
- `core/phairdj-library/src/smart_crates.rs` and
  `core/phairdj-library/src/smart_crates_store.rs` — the smart crates: the
  saved filter and its evaluation (schema version 5)
- `core/phairdj-library/src/manual_crates.rs` and
  `core/phairdj-library/src/manual_crates_store.rs` — the manual crates: the
  named, ordered membership the user fills by hand
- `core/phairdj-library/src/phrases.rs` — the phrases and the sections of a
  track (the phrase table of schema version 7)
- `core/phairdj-library/src/waveforms.rs` — the cached waveform of a track
  (the waveform table of schema version 8)
- `core/phairdj-library/src/hot_cues.rs` — the hot cue points of a track
  (the hot cue table of schema version 10): the frame of a cue point and
  the sample rate it was counted in
- `core/phairdj-library/src/cache.rs` — the numbers of the cache of the
  library and the explicit clear of the waveform cache
- `core/phairdj-library/src/glob.rs` — the matching of the ignore patterns
- `core/phairdj-library/src/hash.rs` — the content hash that identifies a
  duplicate
- `core/phairdj-library/src/maintenance.rs` — the backup snapshot and the
  integrity check
- `core/phairdj-library/src/cleanup.rs` — the cleanup of the library: the
  removal of the tracks that no folder of the library covers any more
  (Wave 52)
- `engines/phairdj-stems/src/paths.rs` — the layout of the stem cache
- `apps/desktop/src/dj/waveform_store.rs` — the waveform of a loaded track:
  the cache of the library and its invalidation when the file changed
- `apps/desktop/src/dj/macro_arm.rs` — the armed macro: the macro that
  waits for the boundary of a phrase of a deck
- `apps/desktop/src/app/cache.rs` — the numbers of the cache and the clear
  of the waveform cache in the shell
- `apps/desktop/src/panels/settings/cache.rs` — the "Cache & Analysis"
  section of the settings panel: the numbers, the analysis of the pending
  tracks and the confirmed clear of the waveform cache
- `core/phairdj-macros/src/store.rs` — the persistence of macros
- `core/phairdj-macros/src/document.rs` — the document format of a macro
- `core/phairdj-macros/src/config.rs` — the schema version of the macro
  store
- `config/defaults.toml` → `[library] backup_count`, `[library]
  stem_cache_gb`

**Mandatory steps**

1. A schema change needs a version bump and a migration path; an existing
   library must still open.
2. The derived caches (stems, waveforms) may be regenerated and may be
   deleted; the macro store is user data and must never be lost.
3. Add the round-trip test: write, reopen, read back.
4. A clear of a cache touches the table of that cache and nothing else; the
   tracks, the crates, the phrases, the beatgrids and the measurements of
   the user survive it. The clear of the waveform cache is confirmed by
   the user before it happens.

**Gates**

`make ci-rust` · a migration test on a copy of a real library ·
`make structure`

---

## I want to remove the tracks of a folder that is no longer there

**Where**

- `core/phairdj-library/src/cleanup.rs` — the cleanup of the library:
  `Library::remove_tracks_in_folder()` (the tracks under a folder that
  the DJ took out of the library) and
  `Library::remove_tracks_outside_roots()` (the tracks that no folder of
  the library covers any more).  Both answer with a `RemovalReport`
  that names the tracks that left the library and the tracks that
  stayed, with the reason why they stayed.
- `apps/desktop/src/app/io.rs` — `clean_orphan_tracks()`: the shell
  opens the database of the user and runs the cleanup
- `apps/desktop/src/app/update/library.rs` — the answers of the shell:
  `cleanup_roots()` (the folders of the library, resolved),
  `protected_tracks()` (the tracks on the decks and the track of the
  preview) and `clean_orphan_tracks()` / `orphan_tracks_cleaned()`
- `apps/desktop/src/app/message.rs` — the messages `CleanOrphanTracks`
  and `OrphanTracksCleaned(Result<RemovalReport, String>)`
- `apps/desktop/src/app.rs` — the state carries the message of the last
  cleanup (`cleanup_notice`)
- `apps/desktop/src/panels/music_folders.rs` — the button
  **Clean orphans** in the row of the folders
- `apps/desktop/src/panels/library/actions.rs` — the report of the last
  cleanup in the panel of the library
- `apps/desktop/src/app/orphan_tests.rs` — the tests of the cleanup

**Mandatory steps**

1. The audio files of the user are **never** touched: the cleanup only
   removes rows of the library.  The rows that belong to a track (the
   beatgrid, the phrases, the waveform, the cue points, the membership
   of the manual crates) leave with it.
2. A track that is loaded on a deck (or that the preview plays) stays
   in the library: the set of the DJ is never broken while it plays.
3. A track that another folder of the library still covers stays as
   well.
4. A library without a folder is never cleaned: without a folder of its
   own the library knows nothing about its tracks.

**Gates**

`make ci-rust` · a test with a track on a deck · `make structure`

---

## I want to change the kit of the performance sampler

**Where**

- `apps/desktop/src/dj/sampler_kit.rs` — the file of the kit
  (`sampler_kit.json`), its format, its revision and the security
  posture of the write
- `apps/desktop/src/dj/sampler.rs` — the pads of the studio, the events
  that write the kit and the restore of the kit at the start
- `apps/desktop/src/app/boot.rs` — the start of the application: the
  path of the kit and the restoration of the pads
- `apps/desktop/src/dj/sampler_kit_tests.rs` — the tests of the file of
  the user

**Mandatory steps**

1. The kit lives in the configuration directory of the platform, next to
   the settings of the user; it is written with the permissions of a
   private file (0600) and it is replaced in one step — a temporary file
   and a rename — so that a half written kit can never be read.
2. A symbolic link in the place of the kit is refused, exactly as the
   controller profile refuses it (`SEC-004`).
3. A kit that cannot be read is reported and never guessed. The file of
   the user is not overwritten in that session: the user repairs it or
   removes it.
4. The files the kit names belong to the user. They are never copied,
   moved, renamed or rewritten by the application.
5. Add the round-trip test: write, reopen, read back — plus the test of
   the permissions of the file and the test of a damaged kit.

**Gates**

`make ci-rust` · `make structure`

---

## I want to change the library preview (the audition on the cue bus)

**Where**

- `engines/phairdj-audio/native/src/preview.cpp` — the player itself: the
  decode on the control thread, the publication of the decoded audio and
  the mixing into the cue bus
- `engines/phairdj-audio/native/src/preview.hpp` — the thread model of the
  player and the handoff between the control thread and the callback
- `engines/phairdj-audio/native/src/mixer.cpp` — the place where the
  preview joins the cue bus
- `engines/phairdj-audio/native/src/engine_defaults.hpp` — the length of
  the preview (`PREVIEW_MAX_SECONDS`)
- `engines/phairdj-audio/native/include/phairdj_engine_preview.h` — the C
  interface of the preview
- `engines/phairdj-audio/src/preview.rs` — the façade of the preview
- `engines/phairdj-audio/native/tests/preview_test.cpp` — the tests of the
  player and of the C interface
- `engines/phairdj-audio/tests/preview.rs` — the tests of the façade
- `scripts/check-rt-safety.sh` — the audited list of the realtime
  functions (`PreviewPlayer::mix_into`)

**Mandatory steps**

1. The preview is mixed into the cue bus and into nothing else: the house
   output never carries the audition of a library track, and neither deck
   is disturbed by it.
2. The decoding happens on the control thread. The audio callback
   allocates nothing, locks nothing and calls no system
   (`QUALITY.md`, section 1); the new mixing function therefore belongs
   to the audited list of `scripts/check-rt-safety.sh`.
3. The preview plays the beginning of the track only — an audition is not
   a playback, and a whole track would cost far more memory than the
   audition needs.
4. A preview that is already running is replaced by a new one, and a stop
   silences the cue bus at once.
5. Add the test: the preview is audible in the cue bus, the house output
   stays silent, a stop silences the preview, a new preview replaces the
   running one, and an invalid path is reported instead of crashing.

**Gates**

`make ci-rust` · `make structure`

---

## I want to change the recording of the master mix

**Where**

- `apps/desktop/src/dj/recorder.rs` — the state of the recorder, the
  name of a recording file, the timer of the button and the start and
  the stop of a recording; the recorder owns the wording of its own
  messages, and `is_recorder_notice` tells the studio whether a message
  belongs to it
- `apps/desktop/src/dj/recorder_tests.rs` — the tests of the recorder
- `apps/desktop/src/dj/readback.rs` — the tick of the studio reads the
  running time of the recorder from the engine, together with the rest of
  the truth of the engine, in one pass
- `apps/desktop/src/dj/reopen.rs` — the reopening of the audio streams,
  which closes a running recording first
- `apps/desktop/src/dj/messages.rs` — the message `ToggleRecording`
- `apps/desktop/src/panels/studio.rs` — the REC button of the studio
- `apps/desktop/src/view.rs` — the badge of the recorder in the header
- `core/phairdj-core/src/config/paths.rs` — the recordings folder of the
  user
- `engines/phairdj-audio/src/recorder.rs` — the capture itself: the
  ring buffer, the writer thread and the WAV file

**Mandatory steps**

1. The capture belongs to the engine and never to the interface: the
   audio callback copies the master frames into a ring buffer, a writer
   thread writes the file. No allocation, no lock and no system call
   belong in the callback (`AUDIO-005`).
2. The file of a recording belongs to the user. It is written into the
   recordings folder of the user and never changed again by the
   application.
3. The name of a recording carries the moment of the recording, and a
   second recording in the same second does not overwrite the first one.
4. A running recording is closed before the audio streams are opened
   again: a change of the device must never truncate a file of the user.
5. The capture that had to drop frames says so in the notice of the
   studio; a number that was not measured is never written down.
6. Add the test: a recording writes a readable WAV file on the disk, the
   timer of the button follows the frames of the engine, and the
   reopening of the streams closes the recording.

**Gates**

`make ci-rust` · `make structure`

---

## I want to change the stem separation (model, backend, cache)

**Where**

- `engines/phairdj-stems/src/backend.rs` — the `StemBackend` trait, the
  request and result types, and the backend selection
- `engines/phairdj-stems/src/mlx.rs` — the Apple Silicon path
- `engines/phairdj-stems/src/onnx.rs` — the portable path
- `engines/phairdj-stems/src/model_download.rs` — the model download. The
  file is written to a temporary file and is only moved into place when its
  SHA-256 digest matches the recorded one
- `engines/phairdj-stems/src/model_integrity.rs` — the SHA-256 digest of the
  weights, the recorded digest of the upstream project and the check that
  every model file has to pass before it is used for an inference
- `engines/phairdj-stems/src/queue.rs` — the job queue
- `engines/phairdj-stems/src/worker.rs` — the worker that runs a job
- `engines/phairdj-stems/src/status.rs` — the state of a job and its events
- `engines/phairdj-stems/src/analysis.rs` — the analysis of the audio file
- `engines/phairdj-stems/src/stitch.rs` — the stitch of the separated parts
- `engines/phairdj-stems/src/paths.rs` — the cache layout
- `config/defaults.toml` → `[stems] model`, `[stems] stem_count`,
  `[stems] max_parallel_jobs`

**Mandatory steps**

1. Keep the backend behind the `StemBackend` trait; the rest of the
   application must not know which backend runs.
2. A model change means a new model artefact, a licence check for the
   weights, and an entry in `THIRD_PARTY.md`.
3. The analysis runs in the background and must not interrupt playback.
4. Report the real-time factor only when it was measured on the machine in
   question.
5. The weights are only downloaded when the user asks for it: the button
   "Download Stems Model" in the settings of the application starts the
   download, a separation never fetches the weights on its own. The
   download is the second network access of the project (the first is the
   optional lyrics lookup); it is named in `THIRD_PARTY.md` and in
   `PRIVACY.md`, and it carries no audio with it.
6. A model file is only used for an inference when its SHA-256 digest
   matches the digest recorded in
   `engines/phairdj-stems/src/model_integrity.rs`. A new model therefore
   needs a new recorded digest.

**Gates**

`make ci-rust` · `make structure` · a measured throughput result on real
hardware for every supported backend

---

## I want to change the lyrics resolution or the online lookup

**Where**

- `formats/phairdj-lyrics/src/lib.rs` — the resolution chain, the source
  enum and the line types
- `config/defaults.toml` → `[lyrics] online_lookup`,
  `[lyrics] online_service_url`, `[lyrics] whisper_model`
- `PRIVACY.md` — the description of what is sent when the lookup is enabled

**Mandatory steps**

1. The online lookup stays opt-in and off by default.
2. When it is enabled, only the documented fields leave the machine; the
   privacy document says which ones.
3. Every new source of lyrics data needs a licence and a privacy check.

**Gates**

`make ci-rust` · review by the Security Engineer · the privacy text updated
in the same change

---

## I want to change the MIDI handling or the keymap

**Where**

- `engines/phairdj-midi/src/lib.rs` — device enumeration and session
  handling
- `engines/phairdj-midi/src/parser.rs` — the raw MIDI bytes and the
  semantic events they carry
- `config/keymap.toml` — the shipped bindings and the intent-string format.
  The performance layer of the studio lives here as well: `Shift+F9` and
  `Shift+F10` place the auto loop of four beats on deck A and deck B,
  `Ctrl+Alt+1` … `Ctrl+Alt+4` trigger the pads of the performance
  sampler, `Ctrl+Alt+Q` / `Ctrl+Alt+E` switch the quantize of a deck and
  `Ctrl+Alt+S` / `Ctrl+Alt+D` switch the slip mode of a deck.  `Ctrl+/`
  opens and closes the reference of the shortcuts (intent
  `view.toggle_shortcuts`), and `Ctrl+B` expands and compacts the quick
  library of the studio (intent `view.toggle_quick_library`).  A binding
  on a character key always carries a modifier, and the modifiers of a
  binding have to match exactly
- `core/phairdj-core/src/config/keymap_intent.rs` — the vocabulary of the
  actions: the deck an action belongs to and the action itself, with the
  intent string that names it in the file of the key map.  A new action
  comes in here; the path of the type is
  `phairdj_core::config::keymap::Intent`.
- `core/phairdj-core/src/config/keymap.rs` — the reading of the file and
  the refusal of a binding that names an unknown
  intent (the loader of the file; the file itself is the source of truth
  of the bindings).  The loader lives in
  `core/phairdj-core/src/config/keymap/persist.rs`, the map itself in
  `core/phairdj-core/src/config/keymap/map.rs`; the public path of every
  item stays `phairdj_core::config::keymap`.  The
  intent `mixer.toggle_cue_split` is the shortcut
  that splits the cue bus; the shipped binding is `Ctrl+Shift+M`.  The
  intent `view.toggle_shortcuts` is the one intent the window answers
  itself: it opens and closes the reference of the shortcuts and never
  reaches the studio.  The intent `view.toggle_quick_library` is the
  second one: the quick library of the studio is a list of the window,
  and the engine knows nothing of it.  The same module holds the rebinding of a key
  (`Keymap::rebind`), the way back for a single action
  (`Keymap::revert_intent` — the custom binding of the action is
  released and the shipped key comes back), the questions the reference
  asks (`Keymap::keys_of`, `Keymap::action_of_key`,
  `Keymap::is_customized`), the overrides of the user
  (`Keymap::overrides_of`), the writing of the file of the user
  (`Keymap::save_to`, atomic and with the permissions of a private file)
  and the rule that a key that carries text needs a modifier
  (`KeySpec::may_bind`)
- `apps/desktop/src/app/keymap.rs` — the dispatch of an intent to a
  message of the studio (`intent_message`).  The intent
  `deck.A.loop_4` places the auto loop of four beats at the playhead and
  takes it away again when it already runs in that size
  (`DjMessage::SetLoopBeats`); the intent `sampler.pad.1` triggers the
  first pad of the performance sampler (`DjMessage::TriggerSample`).
  `intent_message` answers `None` for the intent the window answers
  itself (`Intent::ToggleShortcutsHelp` and
  `Intent::ToggleQuickLibraryExpanded`)
- `apps/desktop/src/app/hotkeys.rs` — the shortcuts of the studio: the
  key press becomes an intent, and `window_message` names the message of
  the window for the intent that belongs to the window (the quick
  library of the studio) instead of the engine
- `core/phairdj-core/src/config/pitch_range.rs` — the ranges of the tempo
  fader of a deck (±8 %, ±16 %, ±100 %) and the helpers of the cycle
- `apps/desktop/src/app/keymap.rs` — the keyboard map of the window: the
  resolution of a key press to an intent and the message of the studio
  every intent stands for.  The map of the window is the live map: it
  holds the shipped bindings and the overrides of the user, and a key
  the DJ rebinds is in force at once (`rebind_and_save`,
  `reset_and_save`).  The reference of the shortcuts reads the map and
  the shipped map (`core_map()`, `shipped_map()`) and writes the way
  back for one line (`revert_and_save`).  The copy of the user lives next
  to the settings of
  the user, in `keymap.toml` (`user_keymap_path`); a key in its list
  `released` has lost its shipped binding
- `apps/desktop/src/app/shortcuts.rs` — the logic of the reference: the
  search, the rebinding that waits for a key, the escape key that
  cancels it, the revert of a single action and the reset that brings
  the shipped bindings back
- `apps/desktop/src/midi.rs` — the MIDI hub of the shell
- `apps/desktop/src/midi/target.rs` — the table of the targets a MIDI
  control can drive (`MidiTarget`) and the groups of the interface
  (`TargetGroup`).  The targets of the window live here as well:
  `QuickLibraryExpandToggle` expands and compacts the quick library of
  the studio, and `ShortcutsToggle` opens and closes the reference of
  the shortcuts
- `apps/desktop/src/midi/controls.rs` — the controls a MIDI control drives
  and the takeover behaviour (among them `FocusDeckToggle`, the target that
  moves the focus to the other deck, `CueSplitToggle`, the trigger that
  splits the cue bus of the mixer and releases the split again,
  `QuickLibraryExpandToggle` and `ShortcutsToggle`, the two triggers that
  drive the window itself and never the studio,
  `FilterResonance`, the continuous
  target that drives the resonance of the filter of a deck, `JogBend`, the
  continuous target that bends a deck, `VinylBrake`, the trigger that
  brakes a deck, and the targets of the effect rack: `FxSlotCycle`, the
  trigger that walks through the echo, the reverb, the flanger and the
  phaser, and the continuous targets `FxFlangerRate`, `FxFlangerDepth`,
  `FxFlangerFeedback`, `FxPhaserRate`, `FxPhaserDepth`,
  `FxPhaserFeedback`, `FxEchoFeedback` and `FxReverbDecay`)
- `apps/desktop/src/midi/control_map.rs` — the binding of the notes and the
  continuous controls of a controller to those targets
- `apps/desktop/src/midi/hub.rs` — the hub: the device session, the
  bindings, the active preset and the profile file
- `apps/desktop/src/midi/map.rs` — the binding map and the state of the
  MIDI learn
- `apps/desktop/src/midi/binding.rs` — the kinds of binding and their
  stable names
- `apps/desktop/src/midi/profile.rs` — the built-in controller presets
  (PhairDJ Default, 2-Deck Standard, DDJ-FLX4 Style) and the profile file
  of the user
- `apps/desktop/src/midi/beat_roll.rs` — the sizes of the beat-roll pads of
  a controller
- `apps/desktop/src/midi/takeover.rs` — the soft takeover of the continuous
  controls
- `apps/desktop/src/midi/takeover_tests.rs` — the proof of the takeover
  for **every** continuous control of the reference profile (the
  `ddj_flx4_style` preset binds 38 of them)
- `apps/desktop/src/app/midi.rs` — what the window does with the events of
  the controller.  The actions of the window (`WindowAction`) are
  answered here as well: `QuickLibraryExpandToggle` expands and compacts
  the quick library of the studio and writes the new state into the
  settings of the user, and `ShortcutsToggle` opens and closes the
  reference of the shortcuts
- `apps/desktop/src/app/hotkeys.rs` — the keyboard shortcuts of the studio
  (the adapter of the keyboard subscription; the bindings live in
  `config/keymap.toml`, among them `Tab`, which moves the focus from one
  deck to the other, and `Ctrl+=` / `Ctrl+-`, which zoom the phase
  waveform strip).  The key press comes into the window as a message
  (`Message::KeyPressed`): the window reads the map that is in force at
  the moment of the key press, and the keys of a search field or of a
  binding that waits for a new key never reach the studio.  The keys of
  the list of the library stand the other way round: the list asks for
  them before the map of the window does
  (`the_key_belongs_to_the_list`), so that the arrow keys, the home key,
  the end key, the page keys and the enter key belong to the list — but
  only while the keyboard is not the DJ's
- `apps/desktop/src/app/typing.rs` — the guard that keeps the keyboard
  with the DJ while he types.  Every text field of the shell is named in
  `TextField` (the search fields of the quick library and of the library
  panel, the name of a manual crate, the name of a macro, the name of a
  hot cue, the bounds of the tempo, the music folder and the search field
  of the reference of the shortcuts).  The guard stands from the first
  character of the DJ until he leaves the field: the escape key, a field
  that is sent, a panel that is changed or the mouse give the keyboard
  back to the studio.  A new text field of the shell gets its name here
  and the guard follows it; the tests live in
  `apps/desktop/src/app/hotkeys_tests.rs`
- `apps/desktop/src/panels/field.rs` — every text field of the shell is
  built here (`field::text_field`).  The field gets the stable identity
  of `iced` that belongs to its name (`typing::id_of`) and it reports
  the click of the DJ (`Message::TextFieldClicked`), so that the guard
  stands from the click on and not only from the first character on.  A
  new text field of the shell is built through this helper, otherwise it
  has no identity and the guard cannot see it
- `apps/desktop/src/app/typing.rs` — the constraint of `iced` 0.13 is
  written down here: the focus of a text field lives in the state of the
  widget, `iced::application` hands the window no tree of widgets, and
  `iced` 0.13 has no task that reports the focus of a widget.  The
  window therefore cannot ask whether a field has the focus and answers
  with the click of the DJ instead
- `apps/desktop/src/panels/settings.rs` — the presentation of the mapping
  and the MIDI learn action
- `apps/desktop/src/panels/settings/midi.rs` — the mapping table, the learn
  action and the controller presets
- `core/phairdj-core/src/types.rs` — shared action identifiers

**Mandatory steps**

1. A new action gets a stable intent string; renaming an intent string is a
   breaking change for the user keymap.
2. Every intent of the vocabulary needs a binding in `config/keymap.toml`
   and a message in `apps/desktop/src/app/keymap.rs` — or, for an action
   of the window, a message in `apps/desktop/src/app/hotkeys.rs`; a binding
   that names an unknown intent is refused when the file is read.
3. MIDI input is untrusted input: a malformed message must not crash the
   process.
4. Test the mapping with a real controller before accepting it.

**Gates**

`make ci-rust` · a test with a real controller · a negative test with
malformed messages

---

## I want to change the plugin, script, or MCP boundary

**Where**

- `platform/phairdj-plugins/src/lib.rs` — the common `Plugin` interface and
  the discovery entry point
- `platform/phairdj-plugins/src/clap/` — the CLAP host, scanner and watchdog
  (**an empty placeholder today**: no CLAP library is a dependency)
- `platform/phairdj-plugins/src/js/` — the script API and the sandbox
  (**an empty placeholder today**: no script runtime is a dependency)
- `platform/phairdj-plugins/src/mcp/` — the MCP tools, the permissions, the
  rate limiter and the audit trail
- `platform/phairdj-plugins/src/mcp/arguments.rs` — the arguments of the
  tools and the parser that refuses a malformed document
- `platform/phairdj-plugins/src/mcp/hot_cues.rs` — the names of the cues
  (`play`, `hot_cue_1` to `hot_cue_8`) and the slot of a pad
- `platform/phairdj-plugins/src/mcp/tools.rs` — the catalogue of the tools
  and the schema of their arguments
- `platform/phairdj-plugins/src/mcp/tools_tests.rs` — the tests of the
  catalogue: the names, the scopes and the schemas
- `platform/phairdj-plugins/src/mcp/stdio.rs` — the JSON-RPC transport over
  standard input/output
- `platform/phairdj-plugins/src/mcp/macro_arguments.rs`,
  `platform/phairdj-plugins/src/mcp/macro_documents.rs` and
  `platform/phairdj-plugins/src/mcp/macro_channels.rs` — the arguments of
  the macro tools, the document format of a macro and the door the bridge
  uses to the channels a macro may drive.  The **definitions** of the
  channels live in `core/phairdj-core/src/macro_channels.rs` — the bridge
  reads the names and the ranges of the values from there and refuses
  every step outside them
- `platform/phairdj-plugins/src/bin/phairdj-mcp.rs` — the standalone server
  that speaks the transport to an external agent
- `apps/desktop/src/mcp.rs` — the agent bridge of the shell: the access the
  user granted, the safe mode and the audit log
- `apps/desktop/src/mcp/backend.rs` — the actions of the agent tools
- `apps/desktop/src/panels/settings/mcp.rs` — the agent bridge in the
  settings panel
- `SECURITY.md` and `PRIVACY.md` — the trust boundary and what leaves the
  machine

**Mandatory steps**

1. Third-party plugin code is untrusted: it never gets raw internal pointers,
   and it runs with the narrowest possible permissions.
2. A new MCP tool is an action an external party can trigger; it needs a
   permission, an audit entry, and a negative test.
3. The documentation of the trust boundary is updated in the same change.
4. A placeholder module is never presented as a feature. Either it is filled
   with real code, or its state is named in the acceptance record and in the
   audit.

**Gates**

review by the Chief Architect and the Security Engineer · negative tests ·
`make ci-rust`

---

## I want to verify a behaviour on real hardware

**Where**

- `scripts/verify-hardware.sh` — the pre-flight and the protocol of the
  hardware acceptance: the offline gates first (the deterministic DSP
  suites of the engine and the smoke suite of the desktop shell), then the
  macOS bundle and its signature, then the devices of the machine, then
  the protocol itself
- `scripts/package-macos.sh` — the bundle `target/package/PhairDJ.app`
  that the operator starts
- `docs/acceptance/` — the record that carries the measured values
- `engines/phairdj-audio/native/tests/` — the native suites that run
  without a device

**Mandatory steps**

1. The offline gates run before the hardware: a hardware test on top of a
   broken offline gate proves nothing.
2. Every value of the protocol is read by a human on the real device and
   written into the acceptance record.  The script measures nothing on
   hardware and never reports a hardware pass.
3. A value that was not measured stays "not measured" — an empty record
   line is not a pass (`QUALITY.md`, section 1).

**Gates**

`bash scripts/verify-hardware.sh` followed by the acceptance record of the
milestone

---

## I want to prepare a release

**Where**

- `VERSION` — the single source of the version string
- `Cargo.toml` → `[workspace.package] version`
- the release notes and the change log
- `docs/acceptance/` — the acceptance record of the milestone
- `.github/workflows/ci.yml` — the jobs that must be green
- `THIRD_PARTY.md` — the final third-party inventory

**Mandatory steps**

1. `VERSION` and the workspace version must be identical; the structural
   gate checks it.
2. All CI jobs are green: Structure, Rust, Native engine, DSP gate, Licences,
   Security audit.
3. The milestone acceptance record exists, is signed by the roles of
   `QUALITY.md` section 12, and lists the known limitations.
4. No open S3 or S4 finding in the released scope.
5. The owner commits and tags the release.

**Gates**

the full CI pipeline on the release commit, plus the acceptance record

---

## I want to change the documentation

**Where**

- the root documents: `README.md`, `QUALITY.md`, `AGENTS.md`,
  `GLOSSARY.md`, `WHERE_TO_CHANGE.md`, `CONTRIBUTING.md`,
  `SECURITY.md`, `PRIVACY.md`, `THIRD_PARTY.md`
- `docs/` — the index lives in `docs/README.md`
- `docs/adr/`, `docs/cr/`, `docs/acceptance/`, `docs/design/`,
  `docs/project/`, `docs/audit/`
- `docs/archive/` — the place of a document that is superseded; the
  document is moved there, never silently deleted
- `docs/legacy/` — the archived documentation of the previous application;
  it is read-only history and is never edited

**Mandatory steps**

1. A behaviour change updates the documentation in the same commit.
2. A file is written in one place; a second copy is a second source of truth
   and is removed.
3. Historical documents are corrected by a new record, never by rewriting the
   old one.

**Gates**

`make structure` for the structural references · a review of the changed
documentation by the Docs Lead
