# Changelog

All notable changes to PhairDJ are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/spec/v2.0.0.html) with pre-releases
marked `-alpha`, `-beta` or `-rc`.

## [Unreleased]

### Added — Wave 52: the hermetic config loader and the cleanup of the orphan tracks

- `core/phairdj-core/src/config/paths.rs` — the paths of the user are
  resolved in one place and in two ways: `user_config_directory()` and
  `resolve_user_settings_path()` resolve the path without writing
  anything into the directory of the host, `user_settings_path()` keeps
  creating that directory.  The name of the settings file lives in the
  constant `SETTINGS_FILE_NAME`, so that the loader, the diagnostics and
  the shell always talk about the same file.
- `core/phairdj-core/src/config.rs` — `Config::load_with_user_file()`
  loads the settings from a user file the caller names.  A caller that
  must not read the configuration of the host — a test — points the
  loader at a file of its own.
- `core/phairdj-core/src/config/tests.rs` — the test
  `the_config_loader_still_provides_the_user_path` is **hermetic**:
  the user file is a file of the test, so the settings of the machine
  the test runs on are never read.  Before Wave 52 the loader read the
  file of the user of the host, and the test failed as soon as
  PhairDJ had been started on that machine (the host file overrode the
  value of the test).  Two tests were added: the user file of the test
  overrides the shipped defaults, and the path of the settings of the
  user is the one of the platform — resolved without touching the disk.
- `core/phairdj-library/src/cleanup.rs` — the cleanup of the library:
  `Library::remove_tracks_in_folder()` removes the tracks that live
  under a folder the DJ took out of the library, and
  `Library::remove_tracks_outside_roots()` removes the tracks that no
  folder of the library covers any more.  A track that another folder
  still covers stays, and a track that is loaded on a deck stays as
  well — the set of the DJ is never broken while it plays.  The answer
  is a `RemovalReport` that names the tracks that left the library and
  the tracks that stayed, with the reason.  **The audio files of the
  user are never touched**: only the rows of the library go, and with
  them the rows that belong to them (the beatgrid, the phrases, the
  waveform and the cue points leave with the track).
- `core/phairdj-library/src/lib.rs` — the module `cleanup` and the
  re-export of `RemovalReport`.
- `apps/desktop/src/app/io.rs` — `clean_orphan_tracks()` opens the
  database of the user and runs the cleanup with the folders of the
  library and the tracks that are protected.
- `apps/desktop/src/app/message.rs` — the new messages
  `CleanOrphanTracks` and `OrphanTracksCleaned(Result<RemovalReport, String>)`.
- `apps/desktop/src/app/update/library.rs` — the answers: the cleanup
  runs in a thread of its own (the window keeps painting), the folders
  of the library are the roots of the cleanup, the tracks on the decks
  and the track of the preview are protected, and the notice of the
  cleanup names the tracks that left the library and the tracks that
  stayed.  A library without a folder is not cleaned: the DJ is told
  that there is nothing to clean.
- `apps/desktop/src/app.rs` — the state carries the message of the last
  cleanup (`cleanup_notice`).
- `apps/desktop/src/panels/music_folders.rs` — the row of the folders
  carries the button **Clean orphans** next to the button that opens the
  dialog of the system.
- `apps/desktop/src/panels/library/actions.rs` — the report of the last
  cleanup stands below the report of the last scan.
- `core/phairdj-library/src/cleanup.rs` (tests),
  `apps/desktop/src/app/orphan_tests.rs` — the tests of the cleanup: an
  orphan leaves the library, a track of another folder stays, a track
  that a deck plays stays, a library without a folder keeps every
  track, and no dangling row is left behind.

### Added — Wave 51: the native folder dialog and more than one music folder

- `core/phairdj-core/src/config/sections.rs` — `LibrarySettings` holds the
  music folders of the library: the music root (`music_root`, the first
  folder, unchanged and backwards compatible) and the other folders
  (`music_roots`, a list of paths that is empty in a fresh installation).
  The helpers `all_music_roots()` (every folder, without duplicates),
  `add_music_root()` (a folder joins the list; it becomes the root when
  the DJ has no root yet) and `remove_music_root()` keep the list clean.
- `core/phairdj-core/src/config.rs` — `Settings::resolved_music_roots()`
  expands the home directory of every folder of the library, so that the
  scanner reads the real paths.
- `config/defaults.toml`, `config/schema.json` — the new key
  `library.music_roots` (a list of paths); the schema accepts it and the
  shipped defaults name it.
- `core/phairdj-core/src/config/tests/music_roots.rs` — the tests of the
  music folders: the list of the folders, the addition of a folder, the
  removal of a folder, the round trip through the file of the user and
  the validation against the shipped schema.
- `apps/desktop/src/app/folder_picker.rs` — the native dialog of the
  system that picks a music folder: `/usr/bin/osascript` on macOS,
  `zenity` or `kdialog` on Linux.  **No new dependency**: the shell stays
  free of a dialog library.  The dialog blocks until the DJ answers it,
  so it runs in a thread of its own and the window keeps painting.
- `apps/desktop/src/app/message.rs` — the new messages
  `ChooseMusicFolder`, `MusicFolderChosen(Result<Option<PathBuf>, String>)`
  and `RemoveMusicFolder(PathBuf)`.
- `apps/desktop/src/app/update/library.rs` — the answers of the dialog: a
  folder that was chosen joins the library, is written into the file of
  the user and is scanned right away, so that the DJ sees his tracks
  without a second click.  A folder that is already part of the library
  is not added twice, a closed dialog is not a failure, and a folder can
  be taken out again (its tracks stay in the database of the user).
  **Rescan** and the scan of the library now read **every** music folder
  of the library, not only the first one.
- `apps/desktop/src/app/io.rs` — `scan_music_folders()` scans every folder
  of the library and adds the results up into one report; a folder that
  does not exist is reported as a failure and does not stop the other
  folders.
- `apps/desktop/src/panels/music_folders.rs` — the pills of the music
  folders: the button **+ Add Folder** and one pill per folder, with the
  button that takes the folder out of the library again.
- `apps/desktop/src/panels/library.rs`,
  `apps/desktop/src/panels/library/actions.rs` — the library panel shows
  the pills of the folders and scans them with **Rescan**.
- `apps/desktop/src/panels/studio/quick_library/table.rs` — an empty
  library offers the one click that fills it: the button
  **+ Add Music Folder** stands beside the notice, so that a DJ who
  starts PhairDJ for the first time picks his folder in the studio.
- `apps/desktop/src/panels/settings.rs`,
  `apps/desktop/src/panels/settings/music_folders.rs` — the settings panel
  carries the button **Browse ...** next to the field of the music root
  and the list of the other folders with their remove buttons.
- `apps/desktop/src/app/folder_picker_tests.rs`,
  `apps/desktop/src/app/music_folder_tests.rs` — the tests of the dialog
  and of the folders of the library.

### Fixed — Wave 50: three visual regressions of the studio on macOS

- `apps/desktop/src/platter.rs` — the wheel of a deck is **one canvas**
  again: the disc of vinyl, its grooves, the bezel in the colour of the
  deck, the label of the spindle, the marker with its dot and the time of
  the track are drawn into the canvas itself
  (`PlatterProgram::draw`).  The stack of a canvas and a column of text is
  gone (`platter_view`): on macOS the stack lost the geometry of the
  canvas, and the DJ saw the floating time of a deck **without** its
  record.  The bezel of the wheel now burns at full brightness while the
  deck stands still, the grooves carry more light, and the rim of the
  vinyl has a bright edge, so the disc is read in every state.  The new
  helper `elapsed_label(loaded, elapsed)` names the time of the label.
- `apps/desktop/src/platter_tests.rs` — the tests of the read-out of the
  wheel: an empty deck claims no time, a loaded deck shows its time, the
  wheel carries the time of its deck, and the time keeps its contrast
  while the deck plays and while it stands still.
- `apps/desktop/src/panels/studio/decks_row.rs` — the row of the decks
  keeps the height of its content and scrolls **sideways only**.  The
  vertical clamp is gone: a deck is never cut, the mixer keeps its panic
  mute, and the tabs of the drawer of a deck (*CUES*, *FX*, *LOOPS*,
  *GRID*, *STEMS*) stay whole.  The scrollbar appears only when the row
  is wider than the window; the gap between the decks and the mixer is
  narrower (`STUDIO_COLUMN_SPACING`), so the row keeps its width tight
  (1258 px for the two decks and the mixer) and stands in the window of
  1360 pixels without a scrollbar.
- `apps/desktop/src/panels/studio/layout.rs` — the budget of the row of
  the decks is the taller of the card of a deck and the column of the
  mixer, plus the band of the scrollbar (`decks_row_height()`).
- `apps/desktop/src/panels/studio/deck/tempo.rs` — the tap of the tempo
  stands on a row of its own (`TAP`), the half and the double of the
  tempo share the row under it (*1/2x*, *2x*): the word of the tap is
  never broken into *TA* / *P*.  The tempo fader is shorter
  (`TEMPO_FADER_HEIGHT`), so the strip keeps the height of the column of
  the platter.  The separate row of the pitch range is gone: a tempo
  outside of the range wears the colour of a warning in the read-out of
  the tempo, and the range itself stands on the button at the top of the
  strip.
- `apps/desktop/src/panels/studio/mixer.rs` — the column of the mixer is
  lower: the gaps between its parts are narrower (`MIXER_SPACING`), the
  badge of the harmonic relation and the alert of a track that ends soon
  take no room while they have nothing to say, and the new estimate
  `MIXER_COLUMN_HEIGHT` guards the budget of the row of the decks.
- `apps/desktop/src/panels/studio/crossfader.rs` — the name of the curve
  stands beside the pills of the curve instead of above them, and the
  button that centres the crossfader stands next to the fader itself: the
  block of the crossfader keeps its height and the mixer stays low.
- `apps/desktop/src/panels/studio/harmonic_badge.rs`,
  `apps/desktop/src/panels/studio/ending_alert.rs` — the badge and the
  alert stand for nothing while they have nothing to say.
- `apps/desktop/src/panels/studio/deck/channel.rs` — the columns of the
  channel strip are two pixels narrower (`COLUMN_WIDTH`), so the row of
  the decks keeps its width tight.
- `apps/desktop/src/panels/studio/layout_tests.rs` — the tests of the row
  of the decks: it stands in the window without a scrollbar, its width
  stays tight, it is never cut away (the mixer fits into the card of a
  deck), and the words of the tempo strip keep their room.

### Added — Wave 49: the answers of the writes keep their order

- `apps/desktop/src/app/message.rs` — the answer of a write of the
  settings file carries the number of the write again: the payload of
  `Message::SettingsSaved` is now a `SavedSettings` (`sequence` and
  `settings`) instead of the bare settings.
- `apps/desktop/src/app/settings_writer.rs` — the task of a write
  answers with the number of the write it wrote and the settings it
  wrote (`SavedSettings`); the writer also tells how many writes were
  asked for (`asked_sequence`).
- `apps/desktop/src/app/update/settings.rs` — the answer of a write is
  checked before it is applied: an answer that is older than the write
  the window already took over, or older than a write that was asked
  for and brings its own answer, is dropped completely.  The panel
  keeps its values and the audio streams are **not** opened again with
  the settings of an old write.
- `apps/desktop/src/app.rs` — the window remembers the number of the
  newest write it took over (`latest_saved_sequence`).
- `apps/desktop/src/app/settings_writer_tests.rs` — the tests of the
  order of the answers: the newest answer opens the audio streams
  again, a late answer does not take the window back and does not open
  the streams again, and an answer that is older than the one the
  window holds is dropped.
- `apps/desktop/src/dj/reopen_tests.rs` — the tests of the saving of
  the settings carry the number of the write they answer.

### Added — Wave 48: one writer for the settings file

- `apps/desktop/src/app/settings_writer.rs` — the new module: the one
  writer of the settings file of the user.  It builds the **complete**
  snapshot of the window (`snapshot`) — the controls of the mixer, the
  drawers of the decks and of the studio, the quick library, the mode
  of the time readout, the zoom of the phase strip, the curve of the
  crossfader, together with the settings of the panels (audio, level
  meter, platter, auto gain, stems, library) — so that a write never
  drops a change that waits for its write.  The writes are **ordered**:
  every write carries the number of the moment it was asked for, the
  file is written by one writer at a time, and a write that a newer
  write has already replaced is dropped instead of overwriting the
  newer state.  The write itself stays the write of the core: the file
  is written as a whole into a temporary file and renamed afterwards,
  with the permissions SEC-004 demands.
- `apps/desktop/src/app/{quick_library,drawer_state,mixer_session,phase_zoom,crossfader,time_display}.rs`
  — the persistence of the window goes through the one writer
  (`settings_writer::request` and `settings_writer::write_task`); the
  helpers that build the settings of a change
  (`settings_with_quick_library`, `settings_with_drawer_state`,
  `settings_with_mixer`, `settings_with_zoom`, `settings_with_curve`,
  `settings_with_time_mode`) keep their names and their behaviour and
  now delegate to the writer.
- `apps/desktop/src/app/update/settings.rs` — the "Save" button and the
  answer to a written settings file go through the writer as well; the
  window takes over the settings that are in the file, and the values
  of the live session win over them, because they are newer.
- `apps/desktop/src/app/io.rs` — the write of the settings file is the
  one place that touches the disk; the writer calls it, so that the
  writes of the window keep their order.
- `apps/desktop/src/app.rs` — the end of the session writes the change
  that waits for its write, so that the file of the user carries the
  newest state of the session and not only the controls of the mixer.
- `apps/desktop/src/app/settings_writer_tests.rs` — the tests of the
  writer: the changes of the window survive together in the settings
  file (the quick library, the drawer of a deck, the drawer of the
  studio, the controls of the mixer and the mode of the time readout),
  the newest write wins the file when two writes arrive in the wrong
  order, two threads that write at the same time do not mix their
  writes, a change that waits is written at the end of the session, and
  the file of the user stays private (`0600`).

### Added — Wave 47: the drawers of the studio keep their state

- `core/phairdj-core/src/config/drawer_state.rs` — the new module: the
  state of the drawers of the studio as a setting of the user.  The
  drawer of a deck (`DeckDrawerState` — none, cues, fx, loops, grid,
  stems) and the drawer of the studio (`StudioDrawerState` — none,
  sampler, macros).  The names of the states are the names in the file
  of the user; a name that is not a drawer is refused by the schema
  before it reaches this module.
- `core/phairdj-core/src/config/sections.rs` — the new fields
  `deck_a_drawer`, `deck_b_drawer` and `studio_drawer` of `UiSettings`:
  the drawer of the deck A, the drawer of the deck B and the drawer of
  the studio that the application starts with.
- `config/defaults.toml` — the new keys `deck_a_drawer`, `deck_b_drawer`
  and `studio_drawer` of the section `[ui]` ("none"): the drawers start
  closed, so that the decks show what a DJ plays with.
- `config/schema.json` — the properties `ui.deck_a_drawer`,
  `ui.deck_b_drawer` and `ui.studio_drawer` (string with the allowed
  values of the drawers): a file that carries another name is refused
  when it is read.
- `apps/desktop/src/drawers.rs` — the mapping between a drawer of the
  session and a state of the file of the user (`DeckDrawer::state`,
  `DeckDrawer::from_state` and their counterparts of the studio).
- `apps/desktop/src/app/drawer_state.rs` — the new module: it writes the
  state of the drawers into the settings file of the user
  (`settings_with_drawer_state`, `persist_drawer_state`) and reads it
  back (`drawers_from_settings`).  The file is written as a whole, like
  every other save of the settings.
- `apps/desktop/src/app/boot.rs` — the start-up reads the state of the
  drawers from the settings of the user, so that the studio shows the
  drawers the way the DJ left them.
- `apps/desktop/src/app/update/studio.rs` — the answers to
  `Message::ToggleDeckDrawer` and `Message::ToggleStudioDrawer` write
  the new state into the settings file, so that the next start of
  PhairDJ shows the drawers the same way.
- `core/phairdj-core/src/config/tests/drawer_state.rs` — the tests of
  the setting: the default of the built-in settings, the default of the
  shipped file, the file of the user, the refusal of a name that is not
  a drawer, the round trip through the writer and the names the writer
  puts into the file.
- `apps/desktop/src/app/drawer_state_tests.rs` — the tests of the
  window: the state of the settings file is the state the session starts
  with, a drawer is opened and closed, and the state is written into the
  settings file.

### Added — Wave 46: window-level MIDI Learn targets

- `apps/desktop/src/midi/{target.rs, controls.rs, map.rs}`, `apps/desktop/src/app/midi.rs` — added `MidiTarget::QuickLibraryExpandToggle` (`view.toggle_quick_library`) and `MidiTarget::ShortcutsToggle` (`view.toggle_shortcuts`) so DJs can bind MIDI controller pads/buttons directly to expand/compact the Quick Library and open/close the Shortcuts Reference, with full MIDI Learn and mapping round-trip tests in `learn_targets_tests.rs` and `midi_tests.rs`.

### Added — Wave 45: the quick library keeps its state, and a key opens it

- `core/phairdj-core/src/config/sections.rs` — the new field
  `quick_library_expanded` of `UiSettings`: the state of the quick library
  of the studio.  The quick library stands compact by default, so that the
  decks, the mixer and the library fit into the window without a scroll.
- `config/defaults.toml` — the new key `quick_library_expanded` of the
  section `[ui]` (false): the quick library starts compact.
- `config/schema.json` — the property `ui.quick_library_expanded` (boolean):
  a file that carries a value of another type is refused when it is read.
- `apps/desktop/src/app/quick_library.rs` — the new module: it writes the
  state of the quick library into the settings file of the user
  (`settings_with_quick_library`, `persist_quick_library_expanded`).  The
  file is written as a whole, like every other save of the settings.
- `apps/desktop/src/app/boot.rs` — the start-up reads the state of the
  quick library from the settings of the user, so that the quick library
  is the way the DJ left it.
- `apps/desktop/src/app/update/studio.rs` — the answer to
  `Message::ToggleQuickLibraryExpanded` writes the new state into the
  settings file, so that the next start of PhairDJ shows the quick library
  the same way.
- `core/phairdj-core/src/config/keymap_intent.rs` — the new intent
  `ToggleQuickLibraryExpanded` with the intent string
  `view.toggle_quick_library`: the quick library of the studio belongs to
  the window and not to the engine.
- `config/keymap.toml` — the new shipped binding `Ctrl+B` for the intent
  `view.toggle_quick_library`.  The key was free; no other binding of the
  map uses it, and the modifiers of a binding have to match exactly.
- `apps/desktop/src/app/keymap.rs` — `intent_message` answers `None` for
  the intent the window answers itself: the quick library of the studio is
  a list of the window, and the engine knows nothing of it.
- `apps/desktop/src/app/hotkeys.rs` — the new `window_message`: the
  message of the window an intent stands for.  The intent of the quick
  library never travels through the studio.
- `apps/desktop/src/app/update/shortcuts.rs` — the intent of the quick
  library is answered by the window itself.
- `apps/desktop/src/panels/shortcuts.rs` — the line of the quick library
  in the reference of the shortcuts: the group **Mixer & View** and the
  name **Expand / Compact Quick Library**.
- `core/phairdj-core/src/config/tests/quick_library.rs` — the tests of the
  setting: the default of the built-in settings, the default of the
  shipped file, the file of the user, the refusal of a value of the wrong
  type and the round trip through the writer.
- `core/phairdj-core/src/config/tests/keymap.rs` — the tests of the new
  binding: the intent reads back as it is written, the key `Ctrl+B` is
  bound, and no two bindings of the shipped map share a key.
- `apps/desktop/src/app/quick_library_tests.rs` — the tests of the window:
  the state of the settings file is the state the session starts with, the
  shortcut expands and compacts the quick library, and the state is
  written into the settings file.
- `apps/desktop/src/app/keymap_tests.rs` — the tests of the shipped map:
  the key `Ctrl+B` opens the quick library, and no key of the map is bound
  twice.

### Added — Wave 44: the page of the keyboard follows the list, and the quick library expands

- `apps/desktop/src/app/library_scroll.rs` — the page of a list of tracks is
  no longer a fixed number of rows: the new `measured_page_rows` derives it
  from the height of the area that shows the rows and the shared height of a
  row (`LIBRARY_ROW_HEIGHT`), so a page holds as many rows as the DJ sees at
  once.  A list that was not measured yet, and an area that is lower than a
  whole row, have a page of one row (`MINIMUM_PAGE_ROWS`): the page keys
  still move the selection.  The fixed constant `PAGE_ROWS` is gone.  The new
  accessor `ListScroll::viewport_height` reads the height the list reported.
- `apps/desktop/src/app/library_selection.rs` — the page keys walk the page of
  the list of the panel: the new `page_rows` takes the height of the quick
  library of the studio or of the table of the library panel, whichever the
  panel shows.  The quick library and the library panel are of a different
  height, and their pages are of a different size as well.
- `apps/desktop/src/app/library_scroll_tests.rs` — the tests of the size of a
  page: a page is as tall as the area that shows the rows, it counts the rows
  that fit whole, and a list that was not measured yet has a page of one row.
- `apps/desktop/src/app/library_navigation_tests.rs` — the page keys are
  tested against a measured list now: the page follows the height the list
  reported, and a list that was not measured yet walks a single row.
- `apps/desktop/src/app.rs` — the new field `quick_library_expanded` of the
  window: it carries the state of the pill of the quick library.
- `apps/desktop/src/app/message.rs` — the new message
  `ToggleQuickLibraryExpanded`: the DJ expanded the quick library or closed it
  again.
- `apps/desktop/src/app/update/studio.rs` — the answer to that message: the
  flag of the window turns around.
- `apps/desktop/src/panels/studio/quick_library/table.rs` — the head row of
  the table carries the pill **EXPAND** / **COMPACT**
  (`EXPAND_PILL_WIDTH`): it expands the table of the tracks from
  `TABLE_HEIGHT` (150 px) to `EXPANDED_TABLE_HEIGHT` (340 px), so that the DJ
  browses the crates and the tracks without scrolling the table.  The new
  `table_height` reads the height of the table for the state of the window.
- `apps/desktop/src/panels/studio/quick_library.rs` — the height of the quick
  library is asked for with the flag of the window (`height(expanded)`): the
  library stands compact by default, so that the decks, the mixer and the
  library fit into the window of 1360 x 840 pixels without a scroll.
- `apps/desktop/src/panels/studio/quick_library/crates.rs` — the column of
  the crates follows the height of the table: an expanded quick library
  carries a taller column of the crates, and the crates scroll inside it.
- `apps/desktop/src/panels/studio/layout.rs` — the vertical budget of the
  studio is asked for with the flag of the window (`studio_height(expanded)`,
  `quick_library_height(expanded)`): the compact studio fits into the panel
  of the window, and the expanded quick library is taller than the panel on
  purpose — the studio scrolls then, and the decks stay at the top of it.
- `apps/desktop/src/panels/studio/layout_tests.rs` — the tests of the
  expansion: the quick library stands compact by default, the studio grows by
  the table of the tracks alone, the expanded table shows more rows at once,
  the parts above the quick library keep their room, and the expanded studio
  is taller than the panel of the window.
- `apps/desktop/src/panels/library_tests.rs` — the tests of the pill: the
  quick library starts compact, the pill expands it and closes it again, and
  the studio builds in both states.

### Fixed — Wave 43: the platter is a record again, and the studio fits into the window

- `apps/desktop/src/platter.rs` — the platter draws a real record, also
  when the deck stands still and carries no track: a dark disc of vinyl
  (`surface_pressed`), the grooves of the record in `border_focus`, the
  rim of the vinyl, the bezel of the wheel in the colour of the deck
  (cyan for deck A, amber for deck B) and the label of the spindle in
  the middle of the record.  The dot of the marker is the brightest
  point of the wheel, so the DJ reads the place of the record without
  looking at the time.  The new `platter_geometry` and the new
  `PlatterGeometry` hold the radii of the parts of the wheel; they are a
  pure function of the size of the wheel, and the tests read them.
- `apps/desktop/src/platter.rs` — the wheel keeps its own size
  (`Length::Fixed(PLATTER_SIZE)`), so the channel strip next to it
  never squishes the record.  The remaining time and the length of the
  track moved into the row of the readouts of the deck
  (`platter_times`), which frees the height of the column of the
  platter.
- `apps/desktop/src/panels/studio.rs` — the strip of the phase waveform
  is slim again (`PHASE_STRIP_HEIGHT`, 96 px to 64 px): it is a reading
  of the two playheads and not a second waveform.  The gaps between the
  parts of the studio are 6 px (`STUDIO_SPACING`).
- `apps/desktop/src/panels/studio/layout.rs` — the new module of the
  vertical budget of the studio: every part of the studio has its share
  of the height of the window of 840 pixels, and the sum of the shares
  stays inside the panel of the window.  The quick library therefore
  stands above the lower edge of the window, and the DJ never has to
  scroll to reach it.
- `apps/desktop/src/panels/studio/deck.rs` — the waveform of a deck is
  an overview: a slim bar of 34 px (`WAVEFORM_HEIGHT`) that shows the
  whole track with its playhead, its cue points and its loops.
- `apps/desktop/src/panels/studio/deck/tempo.rs` — the tempo strip is
  low: the sync button and the range of the pitch share a row, the
  tempo and its percentage stand next to each other, the tap stands
  next to the half and the double of the tempo, and the fader of the
  pitch is 60 px high (`TEMPO_FADER_HEIGHT`).
- `apps/desktop/src/panels/studio/deck/channel.rs` — the faders of the
  equaliser, of the filter and of the channel are as high as each other
  (`FADER_HEIGHT`), so that the labels **LOW**, **MID**, **HIGH**,
  **FLT** and **CH** stand on one line and never crowd the platter or
  the transport of the deck.  The strip aligns at the top of its row.
- `apps/desktop/src/panels/studio/mixer.rs` — the mixer moved into its
  own file.  The column is wider (`MIXER_BODY_WIDTH`, 240 px) and
  lower: the blend and the gain of the cue bus stand next to each
  other, and the curve of the crossfader stands next to the button that
  centres it.
- `apps/desktop/src/panels/studio/quick_library/table.rs` — the count
  of the tracks keeps its own room (`COUNT_WIDTH`) and stands on one
  line, so that it is never cut at the right edge of the window.
- `apps/desktop/src/panels/studio/quick_library/crates.rs` — the column
  of the crates never grows higher than the table of the tracks: the
  crates of the user scroll inside the column, so the quick library
  keeps its height.
- `apps/desktop/src/panels/studio/layout_tests.rs` — the tests of the
  vertical budget: the studio fits into the window of 840 pixels with a
  margin, the phase strip is slim, the waveform of a deck is an
  overview, the row of the decks stays low, the parts of the
  performance row fit into it, the labels of the channel strip stand on
  one line, and the count of the tracks keeps its room.
- `apps/desktop/src/platter_tests.rs` — the tests of the geometry of
  the wheel: the wheel always has a disc, the label of the record lies
  inside it, the bezel lies around the record, and the marker of the
  record lies between the label and the bezel.

### Added — Wave 42: the keyboard walks the list a page at a time, and the list follows the selection

- `apps/desktop/src/app/library_selection.rs` — the navigation of the list
  of the library: the home key takes the selection of the DJ to the first
  row, the end key to the last one and the page keys walk a page at a
  time.  The new `SelectionStep` names the six steps of the selection,
  the new `answers_the_list_key` names the keys that belong to the list,
  and the selection stays inside the list: a step beyond the first row
  keeps the first row, a step beyond the last one keeps the last one,
  and a page of a short list ends at the last row of the list.
- `apps/desktop/src/app/library_scroll.rs` — the new number
  `PAGE_ROWS` (10 rows): the page is a fact about the list of tracks
  and not about the keyboard, so it lives next to the other numbers of a
  list of tracks.
- `apps/desktop/src/app/library_scroll.rs` — the new accessor
  `ListScroll::offset`, which the tests of the navigation read to prove
  that the list really follows the selection.
- `apps/desktop/src/app/hotkeys.rs` — the new question
  `the_key_belongs_to_the_list`: the keys of the list of the library
  stand the other way round as the bindings of the studio — the list
  asks for its keys before the map of the window gets them.  The keys
  belong to the list only while the keyboard is not the DJ's, so that a
  text field that has the keyboard keeps them.
- `apps/desktop/src/app/update/shortcuts.rs` — the key press is offered
  to the list of the library before the map of the window, and the list
  answers with the task that scrolls it.
- `apps/desktop/src/app/library_selection.rs` — the resync of the
  selection answers with the task that scrolls the list: a filter that
  moved the selection brings its row onto the screen, and a filter that
  left the selection alone leaves the list where the DJ left it.
- `apps/desktop/src/app/library_filter.rs` and `apps/desktop/src/app.rs`
  — `recompute_visible`, `set_filter` and `set_sort` answer with the
  task that scrolls the list as well, so that a search, a new order, a
  crate or a new library brings the row of the DJ onto the screen.
- `apps/desktop/src/app/update/library.rs`,
  `apps/desktop/src/app/update/studio.rs`,
  `apps/desktop/src/app/manual_crates.rs`,
  `apps/desktop/src/app/smart_crates.rs`,
  `apps/desktop/src/app/analysis.rs` and
  `apps/desktop/src/app/boot.rs` — the answers carry the task that
  scrolls the list.  The analysis runs in the background and does not
  pull the list away from the DJ, and the window starts at the top of
  the list, where there is no scroll to follow yet.
- `apps/desktop/src/app/library_navigation_tests.rs` — the tests of the
  navigation: the home key, the end key, the page keys, the clamping on
  a short list, the keys of the list as a set, the guard of the typing
  and of a binding that waits for a new key, and the scroll task that a
  filter answers when it moves the selection.
- `apps/desktop/src/app/library_selection_tests.rs` — the helpers of the
  tests (`track`, `state_with`, `press`) are shared with the tests of
  the navigation.

### Changed — Wave 41: an exact row height for both lists and a selection that keeps its place

- `apps/desktop/src/app/library_scroll.rs` — the height of a row of a
  track is a fact of the layout and not an assumption: the constant
  `LIBRARY_ROW_HEIGHT` (40 px) replaces the old guess
  `ASSUMED_ROW_HEIGHT`, the height of a row no longer depends on the
  measurement of the list, and the offset that brings a row into view is
  exact even before the first redraw.  The offset is held back at the
  end of the content, so that the last row of a list stands at the
  bottom of the area that shows the rows and not below it.
- `apps/desktop/src/panels/studio/quick_library/table.rs` and
  `apps/desktop/src/panels/library/rows.rs` — every row of a track and
  the head of both tables carry the shared height of a row of a track,
  so that the arithmetic of the scroll matches the table on the screen
  pixel by pixel.
- `apps/desktop/src/app.rs` and `apps/desktop/src/app/boot.rs` — the
  window remembers the place of the selected track in the list
  (`selected_index`).
- `apps/desktop/src/app/library_selection.rs` — a filter that hides the
  selected track moves the selection to the row that took its place
  (clamped to the last row of the list), instead of throwing the
  selection back to the first row.  The list of the library is the list
  of the window and not the list of the panel that has the focus: the
  selection therefore survives the change of the panel, even when the
  quick library of the studio shows fewer tracks than the library panel.
- `apps/desktop/src/app/library_selection_tests.rs` and
  `apps/desktop/src/app/library_scroll_tests.rs` — the tests of the new
  behaviour: the selection that keeps its place when a filter narrows
  the list down, the selection that is clamped to the last row, the
  selection that survives the change of the panel, and the exact
  arithmetic of the scroll for an empty list, a selection at the top,
  in the middle and at the bottom of the list.

### Added — Wave 40: the list follows the selection, and the numbers of the shell live in the settings

- `core/phairdj-core/src/config/timing.rs` — two new numbers of the
  shell: the interval of the tick of the studio
  (`STUDIO_TICK_MS_DEFAULT` 33 ms, 16 … 200 ms) and the limit of the
  quick library (`QUICK_LIBRARY_LIMIT_DEFAULT` 60 tracks,
  10 … 500 tracks), with their clamps and the helper that turns the
  interval into a duration.
- `core/phairdj-core/src/config/sections.rs` — the two new fields
  `UiSettings::studio_tick_ms` and `UiSettings::quick_library_limit`,
  with their defaults and their ranges.
- `config/defaults.toml` and `config/schema.json` — the two new keys
  (`ui.studio_tick_ms`, `ui.quick_library_limit`) with their bounds.
- `core/phairdj-core/src/config/tests/shell.rs` — the tests of the two
  numbers: the default of the shipped file, the range the loader
  accepts, the round trip through the writer, the backward
  compatibility with the files of the older builds and the agreement
  between the ranges of the schema and of the core.
- `apps/desktop/src/dj.rs`, `apps/desktop/src/dj/constructors.rs`,
  `apps/desktop/src/dj/meters.rs` and `apps/desktop/src/app/boot.rs` —
  the tick of the studio works on the interval of the user: the decay
  of the peak hold and the latch of a clip are measured with the same
  pace the clock of the studio runs on.
- `apps/desktop/src/main.rs` — the clock of the window reads
  `ui.studio_tick_ms` instead of a constant of the shell.
- `apps/desktop/src/panels/studio/quick_library/table.rs` — the quick
  library shows as many tracks as `ui.quick_library_limit` names.
- `apps/desktop/src/app/library_scroll.rs` — the new module that owns
  the scroll of the two lists of tracks: the stable names of the
  scrollables, the measurements the lists report on every redraw, and
  the offset that brings the selected row into view.
- `apps/desktop/src/panels/library.rs` and
  `apps/desktop/src/panels/studio/quick_library/table.rs` — both lists
  carry a stable `scrollable::Id` and report their size, so that the
  keyboard can scroll them.
- `apps/desktop/src/app/library_selection.rs` — the selection follows
  the list: a filter that hides the selected track moves the selection
  to the first visible track (and away when the list is empty), and
  the arrow keys scroll the list, so that the selected row stays on
  the screen.
- `apps/desktop/src/app/library_filter.rs` — every filter of the list
  re-syncs the selection with the list it shows.
- `apps/desktop/src/app/library_selection_tests.rs` — the tests of the
  new behaviour: the fallback of the selection when the filter hides
  the track, the selection that stays when the filter keeps it, and
  the arithmetic of the scroll offset.

### Added — Wave 39: the timing thresholds of the shell in the settings, and a list the keyboard can walk

- `core/phairdj-core/src/config/timing.rs` — the new module that owns
  the two timing thresholds of the shell: the window of the double click
  (`DOUBLE_CLICK_MS_DEFAULT` 400 ms, 150 … 1000 ms) and the wait of the
  faders before the file of the user is written
  (`SAVE_DEBOUNCE_MS_DEFAULT` 500 ms, 100 … 5000 ms), with the clamps
  and the two helpers that turn a millisecond value into a duration.
  The values live in the core, so that the shell reads them from
  `phairdj_core::config` like every other value (AGENTS.md, rule 1.5).
- `core/phairdj-core/src/config/sections.rs` — the two new fields:
  `UiSettings::double_click_ms` and `MixerSettings::save_debounce_ms`,
  with their defaults and their ranges.
- `config/defaults.toml` and `config/schema.json` — the two new keys
  (`ui.double_click_ms`, `mixer.save_debounce_ms`) with their bounds.
  The schema refuses a value outside the range, the struct pulls a value
  that came from somewhere else back into it.
- `core/phairdj-core/src/config/tests/timing.rs` — the tests of the two
  thresholds: the default of the shipped file, the range the loader
  accepts, the round trip through the writer, the backward
  compatibility with the files of the older builds and the agreement
  between the ranges of the schema and of the core.
- `apps/desktop/src/app/double_click.rs` — the window of the double
  click is handed over with the click instead of being a constant of
  the shell: `DoubleClick::register` takes the window of the user.
- `apps/desktop/src/app/mixer_session.rs` — the wait of the faders
  comes from `mixer.save_debounce_ms`.  The wait is not a control of
  the mixer, so the write of the controls keeps the value the user set.
- `apps/desktop/src/app/library_selection.rs` — the new module that
  owns the track the DJ has selected: a click on a row selects it, the
  arrow keys move the selection through the tracks the panel shows (the
  selection stays inside the list), and the enter key loads the
  selected track onto the deck that has the focus.  The keyboard of the
  DJ comes first: while a text field has the keyboard, the keys belong
  to the field.
- `apps/desktop/src/app/update/shortcuts.rs` and
  `apps/desktop/src/app/hotkeys.rs` — the list of the library answers
  the arrow keys and the enter key before the map of the window, and
  only while no text field has the keyboard and no binding waits for a
  new key.
- `apps/desktop/src/theme.rs` — the row that carries the selection
  stands out: it is lifted onto the hovered surface and wears the
  accent of the interface as its border.  The colours come from the
  token set, like every other colour of the interface.
- `apps/desktop/src/panels/library/rows.rs` and
  `apps/desktop/src/panels/studio/quick_library/table.rs` — the row of
  the selected track wears that style in the library panel and in the
  quick library of the studio.
- `apps/desktop/src/app/library_selection_tests.rs` — the tests of the
  selection: the click selects, the arrow keys walk the list and stay
  inside it, the enter key loads the track onto the deck that has the
  focus, and the keys wait while the DJ types or while a binding waits
  for a new key.

### Changed — Wave 38: a mouse gesture the window can trust and a double click that loads a track

- `apps/desktop/src/app/typing.rs` — the window keeps the state of the
  mouse gesture (`MouseGesture`: `Idle`, `Pressed`,
  `ClickWaitingForPress`, `Released`) in its state.  A press of the
  mouse and the click it causes travel over two different paths of
  `iced` — the press over the subscription of the window, the click
  over the tree of the widgets — and the window cannot know which of
  the two arrives first.  The window therefore pairs the two voices
  with the gesture instead of guessing their order:
  - a press that answers the click of a text field belongs to that
    click and leaves the keyboard with the field;
  - a press on its own takes the keyboard back to the studio;
  - a release ends the gesture and never takes the keyboard away from
    a field on its own.
  The guard of the typing may not depend on the order of the messages:
  a DJ who clicks into the search field keeps the keyboard, whatever
  the runtime does with the two messages.
- `apps/desktop/src/app/message.rs`, `apps/desktop/src/app/update.rs`
  and `apps/desktop/src/app/update/studio.rs` — the new message
  `Message::MouseReleased` ends the gesture of the mouse, and the
  message of the click of a field (`Message::TextFieldClicked`) arms
  the guard through the gesture instead of overwriting it.
- `apps/desktop/src/app/typing_tests.rs` — the tests of the gesture:
  the press and the release in a field give the keyboard to the field,
  the press and the release outside a field give it back to the
  studio, the press that answers the click keeps the keyboard with the
  field, the click of a field waits for the press that belongs to it,
  and the keyboard belongs to the studio again when the DJ clicks
  somewhere else.
- `apps/desktop/src/app/double_click.rs` — the new module that
  recognises the double click of the DJ: `iced` 0.13 has no widget that
  reports a double click, so the window keeps the last click in its
  state and judges the next one against it (the same track, not longer
  ago than `DOUBLE_CLICK_WINDOW`).
- `apps/desktop/src/app/update/library.rs` — a double click on the row
  of a track loads the track onto the deck that has the focus, the way
  djay Pro does it.  A single click changes nothing.
- `apps/desktop/src/panels/library/rows.rs` and
  `apps/desktop/src/panels/studio/quick_library/table.rs` — the title
  and the artist of a track are the area the DJ clicks twice, in the
  library panel and in the quick library of the studio.  The buttons of
  the row (preview, deck A, deck B, the deck that has the focus, the
  pads and the crate) stay the way they are.
- `apps/desktop/src/model.rs` — the new `model::loaded_track`, the
  hand-over of a track of the library to the studio.  The buttons of a
  row and the double click use it, so that every way a track reaches a
  deck carries the same numbers.

### Changed — Wave 37: no file above 600 lines and a guard that stands from the click on

- `core/phairdj-core/src/config/keymap.rs` — the keyboard map of the core
  is split into four modules below
  `core/phairdj-core/src/config/keymap/`: `key_spec.rs` (the key of the
  keyboard: how it is read, how it is written, whether it may carry a
  binding), `binding.rs` (one binding and the outcomes of a rebinding, a
  swap and a revert), `map.rs` (the map itself and what the window does
  with it) and `persist.rs` (the file of the map: how it is read, how it
  is written and where the copy of the user lives).  Every public item
  keeps its path: `phairdj_core::config::keymap::{Binding, Deck, Intent,
  KeySpec, Keymap, RevertOutcome, SwapOutcome, EMBEDDED_KEYMAP,
  NAMED_KEYS, USER_KEYMAP_FILE_NAME}`.
- `apps/desktop/src/app/shortcuts_tests.rs` — the tests of the reference
  of the shortcuts are split into three files below
  `apps/desktop/src/app/shortcuts_tests/`: `rebind.rs` (the rebinding of a
  key and the file of the user), `search.rs` (the reference and the
  search in it) and `revert.rs` (the revert of one action).
- Both files were the last two files of the repository above the target
  of 600 lines: `bash scripts/validate-repo.sh` now reports no warning
  and no failure.
- `apps/desktop/src/app/typing.rs` — the constraint of `iced` 0.13 is
  written down: the focus of a text field lives in the state of the
  widget, `iced::application` hands the window no tree of widgets,
  `text_input` has no builder that takes a state from outside, and
  `iced` 0.13 has no task that reports the focus of a widget.  The
  window therefore cannot ask whether a field has the focus.
- `apps/desktop/src/app/typing.rs` — every text field of the shell
  carries a stable identity now (`TextField::name` and
  `typing::id_of`), so that the tree of `iced` knows one field from
  another.
- `apps/desktop/src/panels/field.rs` — the new helper that builds every
  text field of the shell (`field::text_field`).  It gives the field its
  identity and it reports the click of the DJ
  (`Message::TextFieldClicked`): the guard of the typing stands from the
  click into the field on and not only from the first character on.  A
  DJ who clicks into an empty search field and presses `F5` can no
  longer set the studio in motion.
- `apps/desktop/src/app/typing.rs`, `apps/desktop/src/app/message.rs` and
  `apps/desktop/src/app/update.rs` — the new message
  `Message::TextFieldClicked(TextField)` gives the keyboard to the field
  the DJ clicked into.  The click is read from the release of the mouse
  button and not from its press, because `iced` gives the press to the
  text field itself (the field takes the focus there) and does not let
  it pass to the area around it.
- `apps/desktop/src/app/typing_tests.rs` — the tests of the new guard:
  every field carries an identity of its own, the identity does not
  change, the click gives the keyboard to the field and the press of the
  mouse gives it back to the studio.

### Changed — Wave 36: a typing guard for every text field and a window that answers in parts

- `apps/desktop/src/app/typing.rs` — the guard that keeps the keyboard
  with the DJ while he types.  Every text field of the shell is named in
  the new `TextField` enum: the search field of the quick library, the
  search field of the library panel, the name of a manual crate, the
  name of a macro, the name of a hot cue, the lower and the upper bound
  of the tempo, the editor of the music folder and the search field of
  the reference of the shortcuts.  While the DJ types, the keys belong
  to his field: `F5`, `Escape`, `Ctrl+1` and every other key that the
  text field of `iced` does not swallow never reach the studio, so
  typing in a search field can no longer start a deck, place a hot cue,
  fire a pad of the sampler or silence the mixer.
- `apps/desktop/src/app/typing.rs` — the guard stands from the first
  character of the DJ and stands no more when he leaves the field: the
  escape key gives the keyboard back to the studio (without silencing
  the mixer), a field that is sent gives it back, a panel that is
  changed gives it back and the mouse gives it back.  The guard is a
  heuristic and not the focus of a widget, because `iced` keeps the
  focus of a text field inside the tree of its widgets and the window
  cannot ask it — the window knows the field from the message of the
  field itself.
- `apps/desktop/src/app/hotkeys.rs` — the module carries the rules of
  the keyboard now: a binding that waits for a new key takes the key
  first, a question that waits for the decision of the DJ stands in the
  way of the studio, and a text field that has the keyboard keeps it.
  The answer of a key press is the intent of the studio or nothing at
  all.
- `apps/desktop/src/app/shortcuts.rs` — the search field of the
  reference of the shortcuts no longer carries a flag of its own; it
  shares the guard of the typing with every other text field.  The
  field `shortcuts_search_focused` is gone from the state of the
  window.
- `apps/desktop/src/app/update.rs` and `apps/desktop/src/app/update/` —
  the answer to a message of the window is split into parts: the
  dispatcher in `update.rs` (220 lines) and the answers themselves in
  `update/shortcuts.rs` (the keyboard and the reference of the
  shortcuts), `update/library.rs` (the filters, the crates and the scan
  of the music folder), `update/settings.rs` (the settings of the user,
  the cache and the bridge of the agent) and `update/studio.rs` (the
  studio, the controller and the files that are dropped onto the
  window).  No file of the window stands above 600 lines any more.
- `apps/desktop/src/app/hotkeys_tests.rs` — the proof of the guard: the
  search field of the quick library, the search field of the library
  panel, the name of a manual crate, the name of a macro, the name of a
  hot cue, the bounds of the tempo and the music folder keep the
  keyboard, and the studio answers again as soon as the DJ leaves the
  field.
- `apps/desktop/src/main.rs` — the window listens for the mouse now: a
  DJ who takes the mouse does something else than typing, and the
  keyboard belongs to the studio again.

### Changed — Wave 35: a width-aware studio that fits a laptop and loses no edge

- `apps/desktop/src/main.rs` — the window opens at 1360 × 840 now, so the
  studio starts with room around it on a modern screen.  The smallest size
  of the window stays 1024 × 700: below the width of the studio the row of
  the decks scrolls sideways instead of being cut.
- `apps/desktop/src/panels/studio.rs` — the row of the decks (deck A, the
  mixer and deck B) keeps the width it needs and stands in a horizontal
  scroll area.  When the window is narrower than the studio, the tempo
  strip of the second deck stays reachable: nothing is clipped off the
  screen.  The row scrolls in both directions, so the wheel of the mouse
  still moves the studio up and down; the row moves sideways with a swipe
  of the trackpad, with the shift key and with the scrollbar under it.
  The scrollbar stands in its own band under the decks, so it never covers
  a control of a deck, and the deck itself keeps no scrollbar of its own.
- `apps/desktop/src/panels/studio/deck.rs` — the width of a deck
  (`DECK_WIDTH`) is now the sum of its parts: the tempo strip, the platter,
  the channel strip, the gaps between them and the padding of its card.
  The gaps and the padding of the card are narrower (6 px instead of 8 px),
  so a deck keeps its room without growing wider than it has to.
- `apps/desktop/src/panels/studio/deck/tempo.rs` — the outer tempo column
  is 72 px wide (78 px before) and still carries every label on one line:
  **TAP**, the half and the double of the tempo, **KEY LOCK** and the range
  of the pitch are never broken.
- `apps/desktop/src/panels/studio/deck/channel.rs` — the gaps between the
  columns of the channel strip are 3 px; the columns themselves keep their
  34 px, so **LOW**, **MID**, **HIGH**, **FLT** and **CH** stand on one
  line and never touch each other.
- `apps/desktop/src/panels/studio.rs` — the mixer is 174 px wide (190 px
  before) and its card has 10 px of padding (12 px before).
- `apps/desktop/src/panels/studio/crossfader.rs` — the pills of the curve
  of the crossfader (*POWER*, *LINEAR*, *CUT*) are 46 px wide and carry the
  narrow padding of a label, so the three of them stand inside the card of
  the mixer instead of reaching over its edge.
- `apps/desktop/src/panels/studio/layout_tests.rs` — the rule of the width
  is named: the studio fits into a window of 1280 px with room to spare,
  the window opens wide enough for the whole studio, and at the smallest
  window of the application the row of the decks is wider than the window,
  so the outer edge of a deck is reachable instead of cut away.

### Changed — Wave 34: a real jog wheel, no clipped labels and a quick library that clears both crates

- `apps/desktop/src/platter.rs` — the wheel of a deck is a real jog wheel
  now: the canvas of the platter grew from 132 px to 156 px, so the record
  covers the deck like the jog wheel of a turntable.  The wheel stands in
  the centre of the deck, and the time of the track still stands on the
  label of the record.
- `apps/desktop/src/panels/studio/deck.rs` — the platter of a deck stands
  in the centre of its column, between the title of the track and the
  transport.  The deck does not scroll: everything that belongs to the
  performance stands on one screen.
- `apps/desktop/src/panels/studio/deck/tempo.rs` — the outer tempo column
  is 78 px wide and carries every label on one line: **TAP** stands on a
  row of its own, the half and the double of the tempo stand next to each
  other, and **KEY LOCK** and the range of the pitch are never broken.
- `apps/desktop/src/panels/studio/deck/channel.rs` — the inner channel
  strip carries five columns of 34 px (the three bands of the equaliser,
  the filter with its resonance and the fader of the channel); the labels
  **LOW**, **MID**, **HIGH**, **FLT** and **CH** stand on one line and never
  touch each other.
- `apps/desktop/src/panels/studio/deck/level_meters.rs` — the meters of a
  channel stand under each other (the badge of the clip, the bars of the
  level and the peak that was held), so the column of the meters is as
  narrow as the meter itself and the strip of the channel keeps its room.
- `apps/desktop/src/panels/studio/deck/hot_cues.rs` — the buttons under a
  hot cue pad are wide enough for what they carry: **Rename** is 42 px
  wide, the button of the colour and the button that clears the pad are
  22 px wide, and none of them is an empty circle any more.
- `apps/desktop/src/panels/studio.rs` — the row of the recorder of the
  master mix only stands while the recorder has something to say: while a
  recording runs, or when the recorder has just reported.  The toolbar
  carries the button of the recorder, so the studio keeps the room for
  the decks while nothing runs.
- `apps/desktop/src/dj/recorder.rs` — the recorder owns the wording of its
  own messages, and `is_recorder_notice` tells the studio whether a
  message belongs to it.

### Added — the entry **All Tracks** takes every crate filter away

- `apps/desktop/src/app/message.rs` — the message `SelectAllTracks`: it
  stands for the entry **All Tracks** of the quick library.
- `apps/desktop/src/app/library_filter.rs` — `select_all_tracks` takes the
  smart crate and the manual crate away at the same time, so the table
  shows every track of the library again.  The search text and the
  harmonic filter stay where they are.
- `apps/desktop/src/panels/studio/quick_library/crates.rs` — the entry
  **All Tracks** sends the new message.

### Changed — the quick library is split in three files

- `apps/desktop/src/panels/studio/quick_library.rs` — the quick library
  stands in three files now: the module itself (the composition of the
  two halves), `apps/desktop/src/panels/studio/quick_library/crates.rs`
  (the crate column) and
  `apps/desktop/src/panels/studio/quick_library/table.rs` (the track
  table).  The behaviour of the library does not change: the messages of
  the crates and of the table keep their meaning.

### Known limitations

- The row of the decks is wider than the smallest window of the
  application (1024 px): the studio needs about 1250 px for two decks and
  the mixer.  Below that width the row scrolls sideways, so nothing is
  cut away, but the DJ has to scroll to reach the outer edge of the
  second deck.

### Changed — the hot cue pads of a deck stand in two banks of four

- `apps/desktop/src/panels/studio/deck/hot_cues.rs` — the eight pads of a
  deck stand in two banks of four, and every pad carries the number of the
  pad and the name the user gave it.  A pad without a name shows a dash, so
  the DJ sees that the pad is free.  Three small buttons stand under a pad:
  **Rename** opens the edit of the name, **●** switches the colour of the pad
  and **x** removes the cue point.  The field that takes the name appears
  only while a name is edited, so the panel never carries two fields at
  once; the messages of the pads (`HotCuePad`, `ClearHotCue`,
  `EditHotCueLabel`, `HotCueLabelChanged`, `SetHotCueLabel`,
  `CycleHotCueColor`) keep their meaning.
- `apps/desktop/src/panels/labels.rs` — the new helper of the labels: a
  label of a button stays on one line (`one_line`) and a small button gets
  the padding it needs (`tool_padding`, `label_padding`).  The word of a
  button is never broken in the middle any more.
- `apps/desktop/src/panels/studio/deck/beat_roll.rs`,
  `apps/desktop/src/panels/studio/deck/grid_edit.rs`,
  `apps/desktop/src/panels/studio/sampler.rs` — the buttons of the beat
  rolls, of the beatgrid editor and of the sampler carry their label on
  one line: *1/4B*, *DOWNBEAT* and *CHOKE* stand whole in their button.

### Changed — the lower half of the studio is split in a crate column and a track table

- `apps/desktop/src/panels/studio/quick_library.rs` — the quick library of
  the studio is split in two, the way a DJ table is: the left side is the
  crate column (**All Tracks**, the smart crates, the manual crates, the
  field that writes a new crate and the switch of the harmonic filter), the
  right side is the track table (the search field, the count of the tracks
  and the row of every track with its key, its preview on the cue bus, its
  load buttons for deck A, deck B and the focused deck, and the buttons of
  the sampler pads).  The messages of the library are unchanged:
  `SelectSmartCrate`, `SelectManualCrate`, `SaveSmartCrate`,
  `DeleteSmartCrate`, `CreateManualCrate`, `ManualCrateNameChanged`,
  `DeleteManualCrate`, `ToggleHarmonicFilter`, `FilterChanged`,
  `ClearSearch` and `PreviewTrack`.

### Added — the drawers of the studio and of a deck, and the reference of the shortcuts

- `apps/desktop/src/drawers.rs` — the drawers of the studio and of a deck:
  the hot cue pads, the effect rack, the loops, the beatgrid editor and the
  stems of a deck, and the performance sampler and the transition macros of
  the studio.  A drawer is closed when the application starts.
- `apps/desktop/src/panels/studio/deck/drawer.rs` — the tabs of the drawer
  of a deck and the body of the drawer that stands open.
- `apps/desktop/src/panels/shortcuts/summary.rs` — the summary bar of the
  reference of the shortcuts: the pills *All*, *Custom* and *Unbound* count
  the actions of the vocabulary and filter the reference, and the prompt
  that asks whether the two actions of a key shall exchange their keys,
  whether one of them loses its key, or whether the rebinding is called off.

### Added — the complete reference of the shortcuts: unbound actions and the way back per line

- `apps/desktop/src/panels/shortcuts.rs` — the reference lists every action
  of the vocabulary, not only the ones that carry a key: an action that
  lost its key (because another action took it) stands in the reference
  with the badge **UNBOUND** (`TOKENS.warning`) and the button **Rebind**.
  A line whose binding differs from the shipped map carries the quiet badge
  **CUSTOM** (`TOKENS.accent`, `theme::accent_badge_style()`) and the
  button **Revert**.  The search looks at the badges as well: the DJ finds
  the actions without a key by the word *unbound*.
- `apps/desktop/src/app/message.rs`, `apps/desktop/src/app/update.rs`,
  `apps/desktop/src/app/shortcuts.rs` — the message `RevertShortcut`
  brings one action back to the binding the application ships with.  The
  change of the user is released for that one line only; the other
  bindings of the user stay in place.  The copy of the user is written
  with it (atomic, `0600`), so that the revert survives the next start.
  The notice names the action that lost a key to the restored one.
- `apps/desktop/src/app/keymap.rs` — the map of the window answers the
  shipped map (`core_map()`, `shipped_map()`) and writes the revert of
  one action (`revert_and_save`).
- `core/phairdj-core/src/config/keymap.rs` — `Keymap::revert_intent`
  brings one action back to the shipped binding: the custom binding of
  the action is released, the shipped key comes back, and a shipped key
  that another action holds is taken away from it (the action that held
  it is reported in `RevertOutcome::displaced`).  The map also answers
  the questions of the reference: `keys_of`, `action_of_key` and
  `is_customized` (does this line differ from the shipped map?).
- `core/phairdj-core/src/config/keymap_intent.rs` — the vocabulary of the
  actions (the deck and the intent) moved out of `config/keymap.rs` into
  its own module, so that the map and the vocabulary stay readable.  The
  path of the type does not change: `phairdj_core::config::keymap::Intent`.

### Changed — the reference of the shortcuts shows the actions without a key

- The known limitation of the last release — “the reference shows the
  actions without a key nowhere” — is gone: the action stands in the
  reference with the badge **UNBOUND**, and the button **Revert** brings
  the shipped binding back for that one line.

### Added — the searchable reference of the shortcuts and the live rebinding of a key

- `apps/desktop/src/panels/shortcuts.rs` — the reference of the shortcuts
  carries a search field: the text narrows the reference down to the
  bindings that fit to it, looked at in the key combination, in the name
  of the action and in the intent string, read without regard to the
  case.  A group without a binding that fits is not shown, so the
  reference never carries an empty heading.  Every line carries the
  button **Rebind**, and the panel carries the buttons **Clear** and
  **Reset all**.
- `apps/desktop/src/app.rs`, `apps/desktop/src/app/message.rs`,
  `apps/desktop/src/app/update.rs` — the state of the window carries the
  text of the search (`shortcuts_search`), the action that waits for a
  new key (`shortcuts_rebind`) and the message of the last action on the
  map (`shortcuts_notice`); the messages are
  `ShortcutsSearchChanged`, `ClearShortcutsSearch`,
  `ShortcutsRebindRequested`, `ShortcutsRebindCancelled`, `ResetShortcuts`
  and `KeyPressed`.
- `apps/desktop/src/app/hotkeys.rs`, `apps/desktop/src/main.rs` — the key
  press comes into the window as a message instead of as an action: the
  window reads the map that is in force at the moment of the key press,
  so a key the DJ has just rebound is in force at once.  A binding that
  waits for a new key takes the key first, and the keys of the search
  field of the reference belong to the DJ: the shortcuts of the studio
  wait while he types in it.
- `apps/desktop/src/app/shortcuts.rs` — the logic of the reference: the
  search, the rebinding that waits for a key, the escape key that
  cancels it and the reset that brings the shipped bindings back.
- `apps/desktop/src/app/keymap.rs` — the map of the window is the live
  map: it holds the shipped bindings and the overrides of the user
  (`rebind_and_save`, `reset_and_save`).  The copy of the user lives
  next to the settings of the user, in `keymap.toml` (`user_keymap_path`).
- `core/phairdj-core/src/config/keymap.rs` — the rebinding of a key
  (`Keymap::rebind`): the key the action had before is released and the
  key it gets is taken away from the action that held it, so that two
  actions never fight for one key.  The module also holds the overrides
  of the user (`Keymap::overrides_of`), the writing of the file of the
  user (`Keymap::save_to` — atomic, with the permissions of a private
  file, 0600 on the platforms that have them) and the rule that a key
  that carries text needs a modifier (`KeySpec::may_bind`; the shift key
  alone does not count, because the DJ holds it while he types a capital
  letter).
- `core/phairdj-core/src/config/keymap.rs` — the file of the key map
  knows a list `released`: a key in that list loses its shipped
  binding, so that an action the DJ has moved to another key does not
  fire on the old one any more.  The shipped file
  (`config/keymap.toml`) does not need the list; the file of the user
  holds it.

### Known limitations

- The keyboard belongs to the search field of the reference from the
  first character the DJ types in it.  A key the DJ presses into the
  empty field before he typed anything — a modified key, for example —
  still reaches the studio.  `iced` does not tell the window which text
  field has the focus, so the window cannot ask.
- A rebinding may leave an action without a key: the action that held
  the key the DJ chose loses it, and the action that was moved keeps
  only its new key.  The reference shows such an action with the badge
  **UNBOUND**; the button **Revert** brings the shipped binding of that
  one line back, and the reset brings every shipped binding back.

### Added — the live reference of the keyboard shortcuts

- `apps/desktop/src/panels/shortcuts.rs` — a new panel that shows every
  binding of the map the window read: the key combination on the left, the
  name of the action on the right and the intent string of the binding
  behind it.  The bindings are grouped the way a DJ works — deck A, deck B,
  sampler, mixer & view — and a group without a binding is not shown, so
  the reference never carries an empty heading.  The panel scrolls
  (`theme::scrollable_style()`), so all 61 bindings of the shipped map fit
  into the smallest window of the shell (1024 × 700).
- `apps/desktop/src/app.rs`, `apps/desktop/src/app/boot.rs` — the state of
  the window carries the live key map (`AppState::keymap`): the shipped map
  with the copy of the user on top of it.  The reference therefore shows
  the bindings that are really in force and not a second copy of them.
- `apps/desktop/src/app/panel.rs`, `apps/desktop/src/app/shortcuts.rs`,
  `apps/desktop/src/app/message.rs`, `apps/desktop/src/app/update.rs` — the
  panel `Panel::Shortcuts`, the message `Message::ToggleShortcuts` and the
  logic that opens and closes the reference.  The panel the DJ came from is
  remembered, so the reference closes back to it.
- `apps/desktop/src/view.rs` — the `KEYS` button in the header of the
  window opens and closes the reference; it is lit while the reference is
  open.
- `core/phairdj-core/src/config/keymap.rs` — the intent
  `Intent::ToggleShortcutsHelp` (intent string `view.toggle_shortcuts`),
  its reading, its writing and its place in the vocabulary of the keymap.
  It is the one intent the window answers itself: it opens and closes the
  reference and never reaches the studio.
- `config/keymap.toml` — the binding `Ctrl+/` opens and closes the
  reference of the shortcuts.  The key carried no binding of the shipped
  map, so there is no collision; it is a character key and carries a
  modifier, like every other character key of the map.

### Added — the performance shortcuts of the studio: the loop of four beats and the pads of the sampler

- `core/phairdj-core/src/config/keymap.rs` — two new intents of the vocabulary
  of the keymap: `Intent::ToggleLoop4` (intent string `deck.A.loop_4`) and
  `Intent::TriggerSamplerPad` (intent string `sampler.pad.1` … `sampler.pad.4`),
  with their reading, their writing and their place in the vocabulary.
  `core/phairdj-core/src/types.rs` carries the new count `SAMPLER_PAD_COUNT`,
  so that the keyboard map names every pad of the performance sampler;
  `apps/desktop/src/dj/sampler.rs` proves at compile time that the count of the
  core and the count of the engine do not drift apart.
- `config/keymap.toml` — the performance layer of the studio: `Shift+F9` and
  `Shift+F10` place the auto loop of four beats on deck A and deck B,
  `Ctrl+Alt+1` … `Ctrl+Alt+4` trigger the pads of the performance sampler,
  `Ctrl+Alt+Q` / `Ctrl+Alt+E` switch the quantize of a deck and `Ctrl+Alt+S` /
  `Ctrl+Alt+D` switch the slip mode of a deck.  Every key is one the shipped
  map did not use, and every binding on a character key carries a modifier.
- `apps/desktop/src/app/keymap.rs` — the dispatch of the two new intents: the
  loop of four beats reaches the studio as `DjMessage::SetLoopBeats` with four
  beats (the loop is taken away again when it already runs in that size), the
  pad of the sampler as `DjMessage::TriggerSample`.  The hot cues, the slip
  mode and the quantize of both decks were already bound and dispatched
  (`Intent::HotCue`, `Intent::ToggleSlip`, `Intent::ToggleQuantize`); they
  carry an additional one-hand binding now.

### Changed — the library panel is split into its parts

- `apps/desktop/src/panels/library.rs` — the panel is a frame around its parts
  again: the table of the tracks moved to `apps/desktop/src/panels/library/rows.rs`
  and the tools above it (search field, actions of the library, filter of the
  keys, report of the last scan) to `apps/desktop/src/panels/library/actions.rs`.
  The panel itself fell from 596 lines to 80 lines (`CODE-001`); the behaviour
  of the panel is unchanged.

### Added — keyboard and MIDI control of the Instant Doubles, and the `CLR PLAYED` button

- `core/phairdj-core/src/config/keymap.rs` — the intent `Intent::CloneDeck`
  (intent string `deck.A.instant_double`), its reading and its writing and its
  place in the vocabulary of the keymap; `config/keymap.toml` binds it to
  `Ctrl+Shift+A` (deck A) and `Ctrl+Shift+B` (deck B), two keys no other
  binding of the shipped map uses; `apps/desktop/src/app/keymap.rs` dispatches
  it to `DjMessage::CloneDeckToOther`, the message the **CLONE** button of the
  deck already carried.
- `apps/desktop/src/midi/target.rs`, `midi/controls.rs` and `midi.rs` — the
  target `MidiTarget::CloneDeck` (a trigger of the group of the deck it
  belongs to) and its message; the target is offered to the MIDI learn and
  the table of the settings panel (`midi/learn_targets_tests.rs` proves the
  103 targets of the studio).
- `apps/desktop/src/panels/library.rs` — the history of the session can be
  forgotten from the library panel: the compact `CLR PLAYED` button only
  exists when the session played something and carries the message
  `DjMessage::ResetPlayedHistory`.
- `apps/desktop/src/dj/decks.rs` — the accessors of the decks of the studio
  moved out of `apps/desktop/src/dj.rs`, so that the studio stays below the
  limit of 600 lines (`CODE-001`); the behaviour of the studio is unchanged.

### Added — session `PLAYED` track marker & Instant Doubles (`CLONE`)

- `apps/desktop/src/dj/session.rs`, `panels/library.rs` (`library_tests.rs`), and `panels/studio/quick_library.rs` track `played_tracks` across the current session and display a `PLAYED` badge on already-played tracks (`1142` desktop tests passing).
- `apps/desktop/src/dj/clone_deck.rs` (`clone_deck_tests.rs`) and `panels/studio/deck/header.rs` add one-click Instant Doubles (`CLONE`) to load the active deck's track onto the opposite deck at matching `tempo_ratio`, `key_lock`, and playhead position.

### Added — the offline DSP acceptance of the split cue (MIXER-010)

- `engines/phairdj-audio/tests/dsp_acceptance/split_cue.rs` (registered in
  `engines/phairdj-audio/tests/dsp_acceptance/main.rs`) — the offline
  measurement of the two channels of the cue bus of the engine: a cued deck
  with a closed fader (0.25 in the left and 0.125 in the right channel of its
  file) and a second deck on the master bus (0.5 in both channels) are
  rendered through `Engine::render_cue_block()` on blocks in which both decks
  delivered every frame.  With the split engaged the left channel measures
  **0.187498** (the mono sum of the cue bus, expected 0.187500) and the right
  channel **0.499987** (the mono sum of the master bus, expected 0.500000);
  the leakage of the master bus into the left channel measures **−106.17 dB**
  and the leakage of the cue bus into the right channel **−83.11 dB**.
  Releasing the split brings the normal stereo blend back (left 0.374990,
  right 0.312490).  The measured values are written down in
  `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §12.8; the split cue heard
  by ear stays *pending hardware verification*.

### Added — explicit `WindowClosed` session flush

- `apps/desktop/src/main.rs`, `app/message.rs`, `app/update.rs`, and `app/mixer_session_tests.rs` subscribe to `iced::window::close_requests()` / `Message::WindowClosed` and flush any pending debounced mixer session edit deterministically when the window closes (keeping `impl Drop for AppState` as fallback).

### Added — the Split Cue shortcut and the mixer session that survives the restart

- `core/phairdj-core/src/config/keymap.rs` — the intent `Intent::ToggleCueSplit`
  (intent string `mixer.toggle_cue_split`), the reading and the writing of it and
  its place in the vocabulary of the keymap; `config/keymap.toml` binds it to
  `Ctrl+Shift+M`, a key no other binding of the shipped map uses;
  `apps/desktop/src/app/keymap.rs` dispatches it to `DjMessage::ToggleCueSplit`,
  the message the studio already carried for the **SPLIT** button.
- `config/defaults.toml` → `[mixer]`, `config/schema.json` →
  `"mixer"` and `core/phairdj-core/src/config/sections.rs` →
  `MixerSettings` — the four controls of the mixer the studio remembers:
  `cue_split_enabled` (default `false`), `cue_mix` (default `0.0`, range
  `0.0 … 1.0`), `cue_gain` (default `0.8`, range `0.0 … 1.5`) and
  `master_gain` (default `1.0`, range `0.0 … 1.0`).  The gain of the cue bus
  starts below unity because the headphones must not be louder than the room,
  and its upper bound is the one of the engine, so that a value the mixer can
  reach is never refused by the schema.
- `core/phairdj-core/src/config/mixer.rs` — the defaults and the bounds of the
  four controls, plus `setting_value()`; the studio
  (`apps/desktop/src/dj/mixer_state.rs`) reads its defaults from there, so that
  a value exists in exactly one place.  The settings file carries the values
  as decimals with three places, so that a file the user reads shows `0.4`.
- `apps/desktop/src/dj/mixer_session.rs` — `MixerSession` and
  `DjState::apply_mixer_session()`; the start-up
  (`apps/desktop/src/app/boot.rs`) puts the mixer into the state the settings
  of the user describe, and `DjState::set_cue_split_enabled()` restores the
  split of the cue bus.
- `apps/desktop/src/app/mixer_session.rs` — the persistence of the four
  controls, written into the settings file like the curve of the crossfader
  and the zoom of the phase strip; `apps/desktop/src/app/update.rs` writes them
  when they change, both for a message of the studio and for a shortcut.
  (The wait of the faders before that write is described in the *Changed*
  section below.)
- Tests: `core/phairdj-core/src/config/mixer/tests.rs` (the bounds),
  `core/phairdj-core/src/config/tests/mixer.rs` (the defaults, the shipped
  file, the user override, the round trip through TOML),
  `apps/desktop/src/app/mixer_session_tests.rs` (the restore at the start and
  the write into the settings file) and `apps/desktop/src/app/keymap_tests.rs`
  (the shortcut of the split cue).

### Changed — the mixer session waits before the file of the user is written

- `apps/desktop/src/app/mixer_session.rs` — the four controls of the mixer
  are no longer written for every step of a fader.  A fader that moves
  (`SetCueMix`, `SetCueGain`, `SetMasterGain`) marks the session as dirty
  (`AppState::mixer_session_dirty_at`) and the panel follows right away; the
  tick of the studio (33 ms) writes the file of the user once the fader has
  rested for `MIXER_SAVE_DEBOUNCE` (500 ms) — a burst of steps becomes a
  single write.  A switch that is thrown (`ToggleCueSplit`) is a decision
  and is written right away; the write carries the faders that waited.
- `apps/desktop/src/app/update.rs` — the message of the studio is classified
  (`classify_edit()`), and the tick writes the fader that rested
  (`flush_due()`); a shortcut of the studio goes the same way.
- `apps/desktop/src/app.rs`, `apps/desktop/src/app/boot.rs` — the state of
  the window carries the moment of the last change
  (`mixer_session_dirty_at`) and the number of writes of the mixer
  (`mixer_session_writes`); the diagnostic report names that number.
- Tests: `apps/desktop/src/app/mixer_session_tests.rs` (the steps of a fader
  are written once after the window, a tick before the window writes
  nothing, the tick of the studio writes the fader that waited, the switch
  of the split cue is written right away and it writes the fader that
  waited).

### Changed — the mixer session is written at the end of the session

- `apps/desktop/src/app/mixer_session.rs` — `flush_if_dirty()` writes the four
  controls of the mixer that still wait into the settings file of the user
  **without** waiting for the window of the studio; the write is the write of
  the "Save" button — the file is written as a whole and atomically — and it
  happens in the thread that ends the application, so it is finished before
  the process goes away.
- `apps/desktop/src/app.rs` — `impl Drop for AppState` calls that write when
  the state of the window goes away.  A fader that moved in the last 500 ms
  before the application ended is never lost; a session that waits for
  nothing writes nothing (MIXER-011).
- `apps/desktop/src/app/cache_tests.rs` — the notice of the cache is read
  with a clone: the state of the window carries a `Drop` and may not be
  taken apart.
- Tests: `apps/desktop/src/app/mixer_session_tests.rs` (the fader that waits
  is written when the application ends, the session that waits for nothing
  writes nothing at its end, the flush of the session writes the file once
  and ends the wait).

### Documentation — the requirements `MIXER-010` and `MIXER-011`

- `REQUIREMENTS.md` — two requirements for behaviour that is implemented but
  had no identifier: `MIXER-010` (the headphone split cue — the cue bus on
  the left channel, the master bus on the right channel, the switch in the
  studio, on a MIDI controller and on the keyboard `Ctrl+Shift+M`, the
  read-back from the engine) and `MIXER-011` (the persistence of the session
  of the mixer — the section `[mixer]`, the debounced write, the write at the
  end of the session and the restore at the next start).  The index of the
  requirements was corrected as well (141 identifiers).
- `docs/acceptance/REQUIREMENT-COVERAGE.md` — the two new rows, the counts of
  §2.1 … §2.4 **recomputed from the table** (they were stale: they named 137
  requirements while the table held 139) and a row in the change log of the
  table.
- `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` — the entries of §2.7 and
  the evidence rows of §11.6 name the two requirements; the split cue heard
  by ear stays **pending hardware verification** (§9.1).

### Added — RT-safe headphone Split Cue in `phairdj-audio` (`Mixer::process_cue_block`)

- `engines/phairdj-audio/native/src/mixer.{hpp,cpp}`, `engine_dsp.cpp`, `phairdj_engine.h`, and `src/cue.rs` add `phairdj_engine_set_cue_split` / `phairdj_engine_is_cue_split` (`Engine::set_cue_split` / `Engine::is_cue_split`), routing mono Cue Bus (incl. preview) to the left headphone channel and mono Master Bus to the right channel without allocations or locks (`218/218` C++ tests + `tests/cue_split.rs` passing).

### Added — the Split Cue in the desktop shell

- `apps/desktop/src/dj/mixer_state.rs` — `MixerState::cue_split_enabled` (off at the start); `apps/desktop/src/dj/messages.rs` — `DjMessage::ToggleCueSplit`; `apps/desktop/src/dj/commands.rs` — `EngineCommand::SetCueSplit { enabled }`; `apps/desktop/src/dj/handles.rs` — the switch reaches `Engine::set_cue_split` and the state of the studio follows it.
- `apps/desktop/src/dj/readback.rs` — `EngineSnapshot::cue_split_enabled` reads `Engine::is_cue_split()` back, so the button cannot show a split the mixer does not have; `apps/desktop/src/dj/reopen.rs` restores the split of the session when the audio streams reopen.
- `apps/desktop/src/panels/studio.rs` — the **SPLIT** button next to *CUE MIX* and *CUE GAIN*; the style of the button is built in `apps/desktop/src/theme.rs` (`theme::cue_split_button_style`), every colour comes from `apps/desktop/src/theme/tokens.rs`.
- `apps/desktop/src/midi/target.rs`, `apps/desktop/src/midi/controls.rs`, `apps/desktop/src/midi.rs` — `MidiTarget::CueSplitToggle`, a trigger of the group *Mixer* that toggles the split of the cue bus.
- Tests: `apps/desktop/src/dj/cue_split_tests.rs` (toggle, the forwarding to the engine, the read-back and the restore after the reopening) and `apps/desktop/src/midi/cue_split_tests.rs` (the dispatch, the learn from a note and the missing soft takeover).

### Changed — the acceptance record carries the counts of the full workspace run

- `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §11.2.4 (new) — the run of
  every gate of the software repository on **25 December 2026**, one after
  another: the native suite **213 of 213** tests, the Rust workspace
  **2 064 passed, 0 failed, 0 ignored** over **52** test targets,
  `make dsp-verify` **9/9** and **5/5**, and the lint
  (`cargo clippy --workspace --all-targets -- -D warnings`), the format
  (`cargo fmt --all -- --check`), the licences
  (`cargo deny check licenses`), `scripts/check-rt-safety.sh` (27 realtime
  functions audited), `scripts/check-file-size.sh` and
  `scripts/validate-repo.sh` without a warning and without a diff.  The
  **audio hardware, the MIDI controller and the latency of the output path
  stay NOT MEASURED** and pending hardware verification: the runs above are
  offline renders and software runs, not a measurement of a device.
- `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §11.6 — the evidence rows
  of the blend of two decks (`dsp_acceptance/crossfader_blend.rs`), of the
  deterministic priming (`dsp_acceptance/priming.rs`), of the jog bend and
  the vinyl brake, of the preview on the cue bus, of the modulated effects
  and of the harmonic badge between the two decks.
- `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §11.1 and §11.5.1 — the
  native count of the run and the pointer from the first run of that day to
  the run of §11.2.4.
- `WHERE_TO_CHANGE.md` — the entries of `apps/desktop/src/dj/harmonic.rs`,
  `apps/desktop/src/panels/studio/harmonic_badge.rs` and
  `engines/phairdj-audio/tests/dsp_acceptance/priming.rs`.

### Added — interactive Studio harmonic match filter & `dsp-verify` in `make ci`

- Clicking the Studio harmonic badge (`apps/desktop/src/panels/studio/harmonic_badge.rs`) toggles harmonic key filtering to the focused deck's Camelot code across both the Studio quick-library (`quick_library.rs`) and Library panel (`library_filter.rs`), verified by `1104` desktop tests.
- `Makefile` `ci` target now runs `dsp-verify` sequentially alongside `ci-rust` and `structure`.

### Added — the DSP gate of the pipeline and the audible blend of two decks

The crossfader curves were measured with one deck at a time, so the gain of
a deck was proven in isolation.  The new offline acceptance module
`engines/phairdj-audio/tests/dsp_acceptance/crossfader_blend.rs` measures the
**blend**: two decks play at the same time, both faders are open at 1.0 and
the crossfader sits at the quarter point of the travel.  Deck A carries a
constant level and Deck B a tone of another frequency, so the two
contributions are told apart in the render, and the render must carry the
analytic sum of the two decks for every curve (constant power, linear,
scratch cut).  The measured values (largest deviation of a single block from
the analytic sum **0.00001764**; the three curves stay **0.01903** (deck A),
**0.03317** (deck B) and **0.04803** (RMS) apart, which is **4.02 dB**
between the quietest and the loudest curve) are written down in
`docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §12.7.

- `Makefile` — the new target `dsp-verify` runs the offline acceptance
  suite (`dsp_acceptance`) and the test of the crossfader curves
  (`m5_xfader_curve`) one after the other with a single test thread, against
  the native library in `PHAIRDJ_AUDIO_LIB_DIR` / `DYLD_LIBRARY_PATH`;
- `.github/workflows/ci.yml` — the new job `dsp` runs `make native` and then
  `make dsp-verify`.  It runs on `runs-on: self-hosted` like every other job,
  and the pipeline still has no schedule;
- `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §13.5 — **finding 5 of
  §13 is closed**: all five findings of §13 are closed.  Three consecutive
  runs of `make dsp-verify` ended with **9/9** and **5/5** tests, with no
  test skipped, ignored or filtered.

### Added — live harmonic compatibility badge & unified self-hosted CI gates

- `apps/desktop/src/dj/harmonic.rs` (`dj/harmonic_tests.rs`) and `apps/desktop/src/panels/studio/harmonic_badge.rs` (`panels/studio.rs`) display the live Camelot harmonic relationship between Deck A and Deck B (`MATCH`, `HARMONIC`, `CLASH`) right in the Studio center strip using `phairdj_library::camelot` and `theme/tokens.rs` colours (`1100` desktop tests passing).
- `.github/workflows/ci.yml` (`runs-on: self-hosted`) and `Makefile` are unified so CI invokes `make ci-rust`, `make structure`, and `make licenses` directly without duplicated gate lists.

### Added — the zoom of the phase waveform strip is remembered and has a shortcut

The zoom of the phase strip is now a setting of the user: the strip starts
in the level the DJ chose last, and the two new shortcuts **`Ctrl+=`**
(zoom in) and **`Ctrl+-`** (zoom out) do what the buttons beside the strip
do.  The levels, their bounds (0.5 … 4.0) and the clamping of a factor
live in one place, `phairdj_core::config::phase_zoom`, so that the setting,
the strip and the studio cannot disagree about the zoom.

- `core/phairdj-core/src/config/phase_zoom.rs` — the levels
  (`PHASE_ZOOM_LEVELS`), the bounds (`PHASE_ZOOM_MIN`, `PHASE_ZOOM_MAX`),
  the default (`PHASE_ZOOM_DEFAULT`), the clamping (`clamp_zoom_factor()`),
  the steps (`zoom_in()`, `zoom_out()`), the readout (`zoom_label()`) and
  the width of the window (`zoom_window_seconds()`);
- `core/phairdj-core/src/config/sections.rs` — the zoom of the user as a
  setting: `UiSettings::phase_zoom_factor`;
- `config/defaults.toml` and `config/schema.json` — the shipped zoom
  (`[ui] phase_zoom_factor = 1.0`) and its bounds;
- `apps/desktop/src/phase_waveform/zoom.rs` — the re-export of the core
  module, so that the shell names the same levels as the core;
- `apps/desktop/src/dj/phase_zoom.rs` — `DjState::set_phase_zoom_factor()`,
  the way the start-up takes the level of the user over;
- `apps/desktop/src/app/phase_zoom.rs` — the persistence of the zoom in the
  settings file of the user;
- `apps/desktop/src/app/boot.rs` and `apps/desktop/src/app/update.rs` — the
  start-up reads the zoom, a zoom that changed is written back;
- `core/phairdj-core/src/config/keymap.rs` and `config/keymap.toml` — the
  intents `view.zoom_phase_in` and `view.zoom_phase_out` with their
  bindings;
- `apps/desktop/src/app/keymap.rs` — the message of the studio every new
  intent stands for.

The zoom was **not** measured on hardware: the window, the ticks, the
clamping and the persistence are covered by unit tests of the core and of
the desktop crate.

### Fixed — the licence inventory names the allow list of `deny.toml` exactly

`THIRD_PARTY.md` §8 still named three allowances that the trim of the
allow list removed — `AGPL-3.0-or-later`, `Unicode-DFS-2016` and
`CC0-1.0` — and it did not name `BSL-1.0`, which the allow list carries.
The section now names exactly the eleven licences of `deny.toml`, so that
the inventory and the machine gate cannot drift apart.

### Added — the licence gate belongs to the Rust-only gate

`make ci-rust` now runs `cargo deny check licenses` as well, so that the
short path to a release cannot skip the licence review that the full gate
and the CI job "Licences" perform.  Both gates run their steps one after
the other, because two cargo processes in the same workspace wait for the
package-cache lock of each other.

### Added — the phase waveform strip can be zoomed

The strip that shows the two decks around their playhead had a fixed
window of six seconds on each side.  Now the user can zoom it: the
two buttons beside the strip step through the levels **0.5x**
(overview), **1x** (the default), **2x** (tight) and **4x** (transient
close-up), and the label between them names the level that is shown.

- `apps/desktop/src/phase_waveform/zoom.rs` — the zoom levels, the
  clamping of a factor and the width of the window that follows it
  (`zoom_window_seconds()`, `zoom_in()`, `zoom_out()`);
- `apps/desktop/src/phase_waveform.rs` — the program of the strip carries
  the factor and draws the window of the level; the playhead stays in
  the middle of the strip and the ticks of the beatgrid stay inside the
  window that is drawn;
- `apps/desktop/src/dj/phase_zoom.rs` — the factor in the state of the
  studio (`DjState::phase_zoom_factor()`, `zoom_phase_waveform_in()`,
  `zoom_phase_waveform_out()`);
- `apps/desktop/src/dj/messages.rs` / `apps/desktop/src/dj/update.rs` —
  `DjMessage::ZoomPhaseWaveformIn` and `DjMessage::ZoomPhaseWaveformOut`;
- `apps/desktop/src/panels/studio.rs` — the buttons that zoom the strip.

The zoom of the strip was **not** measured on hardware: the window, the
ticks and the clamping are covered by unit tests of the desktop crate.

### Fixed — the licence allow list holds no unused allowance (§13 finding 4 closed)

`cargo deny check licenses` reported three allowances that no dependency of
the workspace uses: `AGPL-3.0-or-later`, `CC0-1.0` and `Unicode-DFS-2016`.
An allowance that nobody needs is a hole in the review and not a
permission, so the three entries are removed from `deny.toml`.  The gate now
passes without a single `license-not-encountered` warning.

### Added — the curve of the crossfader is read back from the engine

The engine already knew which curve the crossfader follows
(`Engine::crossfader_curve()`), but the studio never asked: the curve of
the session was the only truth the interface had.  Now

- `apps/desktop/src/dj/readback.rs` — `EngineSnapshot` carries the curve as
  `crossfader_curve: Option<CrossfaderCurve>`; the snapshot of the engine
  reads it, and the one place that applies the truth of the engine writes
  it into the mixer;
- `apps/desktop/src/dj/mixer_state.rs` — the mixer owns the curve of its
  crossfader (`MixerState::crossfader_curve`), because the mixer owns the
  crossfader; the field moved out of the studio state, so the curve has
  exactly one place;
- `apps/desktop/src/dj/readback_studio_tests.rs` — three tests: the curve
  of a snapshot reaches the mixer, a studio without a curve keeps the one it
  holds, and the curve of an engine that is driven directly reaches the
  studio.

The audible difference between the three curves still needs a capture
against a reference signal; it stays *pending hardware verification*.

### Added — the script that verifies the behaviour on real hardware

`scripts/verify-hardware.sh` runs the offline gates first (the
deterministic DSP suites of the engine and the smoke suite of the desktop
shell), then checks the bundle `target/package/PhairDJ.app` and its
signature, then lists the audio devices and the USB MIDI controllers of the
machine, and finally prints the protocol of the acceptance: the 38
continuous controls of the DDJ-FLX4 with their soft takeover, the loopback
latency, the vinyl brake and the cue bus.

The script measures nothing on hardware and never reports a hardware pass:
every value of the protocol has to be read by a human and written into the
acceptance record, where it stays *not measured* until then.

### Fixed — deterministic offline DSP priming and settled ramp pre-roll (§13 findings 1 & 2 closed)

- `engines/phairdj-audio/tests/dsp_acceptance/priming.rs` adds playhead-verified deck delivery (`settled_peak`, `render_full_blocks`, `render_window`) and 6-time-constant settling (`settle_blocks(smoothing_ms)` = 600 ms at 100 ms smoothing, 60 ms at 10 ms) for `MIXER-003`, `MIXER-005`, and `MIXER-006` (`engines/phairdj-audio/tests/dsp_acceptance/{main.rs,helpers.rs}`), closing §13 findings 1 & 2 in `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` across 3 consecutive `dsp_acceptance` runs (`8/8` passed per run).

### Added — the soft takeover is proved for every continuous control

The soft takeover of the continuous controls (MIDI-007) was asserted for
three controls only.  The new test module
`apps/desktop/src/midi/takeover_tests.rs` enumerates the continuous
controls of the reference profile — the **DDJ-FLX4 Style (Ch 1/2)** preset
binds **38** of them: eighteen per deck plus the crossfader and the cue mix
of the mixer — and proves, for every one of them, that the movement of the
software arms the takeover of exactly that control, that a hardware value
away from the value of the software is refused, and that the takeover ends
when the hardware crosses the value of the software.  The takeover of one
control does not free another one.

The takeover on a **physical** fader still needs the reference host and a
real controller; it stays *pending hardware verification*.

### Changed — the sections of the settings document have their own module

The typed settings model (`Settings`, `AudioSettings`, `LibrarySettings`,
`PlatterSettings`, `StemsSettings`, `LyricsSettings`, `UiSettings`,
`NetworkSettings` and the default of every section) moved from
`core/phairdj-core/src/config.rs` into
`core/phairdj-core/src/config/sections.rs`.  The module is re-exported with
`pub use sections::*;`, so the public API is unchanged: every name is found
under `phairdj_core::config` and at the root of the crate as before.
`config.rs` keeps the loader — the merge of the user overrides, the version
check and the atomic write — and is well below the limit of 600 lines.

### Added — the DDJ-FLX4 style preset reaches the platter and the effect rack

The **DDJ-FLX4 Style (Ch 1/2)** preset of the Settings panel binds the
hand of the DJ and the rack of the effects now.

On the channel of its deck, every deck carries two buttons and eleven
knobs that were unbound before:

- the **vinyl brake** (the key 57) brings the deck to a stop over the
  ramp of the settings;
- the **cycle of the slot of the effect rack** (the key 58) walks through
  the echo, the reverb, the flanger and the phaser;
- the **jog bend** (the continuous control 10) bends the deck, the
  middle of the knob being the normal speed;
- the values of the rack follow on the controls 11 to 21: the wet mix,
  the rate, the depth and the feedback of the flanger and of the phaser,
  the feedback of the echo and the decay of the reverb.

The controls 8 and 9 of the first channel belong to the mixer of the
studio, so the controls of the platter and of the rack start behind them:
no control of the preset drives two targets, and the mixer, the
equaliser, the hot cue pads and the transport keep the controls they
had.  A controller that numbers its keys differently is bound with the
MIDI learn.

### Changed — the ranges of the jog bend live in the core

The three ranges of the jog bend the Settings panel offers — **±25 %**,
**±50 %** and **±75 %** — are a setting of the product, so they live in
the core now: `phairdj_core::config::JogBendPreset`, next to the limits
of the bend in `config/platter.rs`.  The panel and the core share one
source of truth; the table is no longer a module of the interface.

The limits the ranges may not cross are unchanged, and a test in the core
proves that every range lies inside them.

### Changed — the MIDI targets have their own module

The table of the targets a MIDI control can drive (`MidiTarget`) and the
groups of the interface (`TargetGroup`) moved into
`apps/desktop/src/midi/target.rs`; `apps/desktop/src/midi/controls.rs`
keeps the behaviour of a target — its label, its range, the kind of the
binding it expects — and re-exports the types, so that every caller
looks for them in the same place as before.

The split keeps the files of the MIDI hub within the limit of 600 lines
of the project.

### Added — the ranges of the jog bend are chosen in the Settings panel

The *Platter & Vinyl Brake* section of the Settings panel carries a chip row
with the three ranges a DJ bends a deck with: **±25 %** (0.75 … 1.25),
**±50 %** (0.50 … 1.50) and **±75 %** (0.25 … 1.75).  The chip of the range
the studio works with is marked, and the panel shows the limits of the range
as they are in use, so that a hand-edited settings file stays readable.

A click on a chip takes the new range over at once: the studio bends the
next deck within it, without a restart of the shell.  Save writes the range
into the `[platter]` section of the user settings file, like every other
setting of the user.

The ranges are a choice of the interface, not a threshold of the engine: the
limits they may not cross live in `phairdj_core::config` (`PlatterSettings`),
and every range lies inside them.  The table of the ranges moved into the
core as well; it is `JogBendPreset` there now.

### Added — the effect rack of a deck is a MIDI target

The rack of a deck is reachable from the controller now.

**FX slot** is a trigger: the button walks through the four effects of the
rack — the echo, the reverb, the flanger and the phaser — and the effect in
front of the deck follows.

The values of the rack are continuous targets, for every deck: **FX flanger
rate**, **FX flanger depth**, **FX flanger feedback**, **FX phaser rate**,
**FX phaser depth**, **FX phaser feedback**, **FX echo feedback** and **FX
reverb decay**.  A knob of the controller moves them, each on the range the
engine accepts for that value, and each of them needs the soft takeover like
every other knob, so that a fader of the controller does not fight with the
hand on the knob of the interface.

All of them are part of the mapping table of the Settings panel and can be
learned like every other target.

### Changed — the parameters of the modulated effects need a takeover

The rate, the depth and the feedback of the flanger and of the phaser had no
takeover, because no control of a controller could move them.  With the new
targets they are continuous controls, and the software arms their takeover
like it does for every other knob.

### Changed — ADR-0008 knows the `[platter]` section

The decision on the configuration named six sections of
`config/defaults.toml`; the `[platter]` section, which was added later, is
in the list now and follows the same rule — a field in the struct, a value
in the defaults file and a property in the schema.

### Added — the settings of the platter and the vinyl brake

The two controls of the hand are settings of the product now, not
constants of a module.  The new `[platter]` section of
`config/defaults.toml` names the length of the ramp of the vinyl brake
(600 ms as it is shipped, 50 … 4000 ms accepted) and the range of the jog
bend (`jog_bend_min` 0.5 and `jog_bend_max` 1.5 as they are shipped, 0.25
… 0.95 and 1.05 … 2.0 accepted).  The normal speed always lies between
the two limits of the bend, so that the bend can be pushed in both
directions.

The Settings panel carries a new section, **Platter & Vinyl Brake**, with
the three lengths a DJ chooses a brake with: 300 ms, 600 ms and 1200 ms.
The chosen ramp is applied at once — the next brake of a deck uses it —
and Save writes it into the user settings file.

The values are read through `phairdj_core::config` (`PlatterSettings`); the
studio, the MIDI map and the panel never name a second copy of them.  The
engine is still the truth about what a deck does: the studio clamps the
bend to the range of the settings before it sends it, so the engine never
receives a value it would refuse.

### Added — the jog bend and the vinyl brake are MIDI targets

A controller can now drive the hand of the DJ.  **Jog bend** is a
continuous target: a knob that stands from zero to one bends the deck, and
the middle of the knob is the normal speed — the range it reaches is the
one the DJ chose in the settings.  **Vinyl brake** is a trigger: the
button brings the deck to a stop over the ramp of the settings.

Both targets are part of the mapping table of the Settings panel and can
be learned like every other target.  The bend needs the soft takeover
like every other knob, so that a fader of the controller does not fight
with the hand on the platter.

### Added — the vinyl brake is bound to the keyboard

The keyboard map carries a new intent, `deck.A.vinyl_brake` and
`deck.B.vinyl_brake`; they are bound to `Ctrl+Alt+A` and `Ctrl+Alt+B` in
the shipped map.  The intent is part of the vocabulary of the core, so a
binding that names it is never dead.

### Added — the jog bend and the vinyl brake of a deck

The hand that turns the platter of a deck has two controls in the engine
now.  The **jog bend** multiplies the effective speed of a deck without
touching its tempo ratio: the tempo slider of the user keeps its value
while the platter is bent, and the deck plays at the exact speed of the
slider again when the hand leaves the platter.  The **vinyl brake** is a
deceleration ramp: the deck slows down from its current speed to a stop
over a given time (50 … 4000 ms) and pauses itself when the ramp ends.
The signal fades out at the end of the ramp, so the pause does not click;
the ramp is reset afterwards, so the next play starts at the normal speed
again.

Both controls live in the realtime path: the bend is an atomic that the
audio callback reads, and the ramp is advanced by the audio callback frame
by frame.  Neither of them allocates, takes a lock or calls the system.

The controls reach the engine through the usual façade:
`Engine::set_jog_bend()` and `Engine::vinyl_brake()`; `Engine::jog_bend()`
and `Engine::is_vinyl_braking()` read their state back.

- `engines/phairdj-audio/native/src/deck_platter.hpp` and
  `engines/phairdj-audio/native/src/deck_platter.cpp` — the jog bend and
  the ramp of the vinyl brake.
- `engines/phairdj-audio/native/src/deck.cpp` — the place where the two
  controls change the effective speed of a deck.
- `engines/phairdj-audio/native/src/engine_platter.cpp` and
  `engines/phairdj-audio/native/include/phairdj_engine_platter.h` — the C
  ABI of the two controls.
- `engines/phairdj-audio/src/platter.rs` — the Rust façade.
- `engines/phairdj-audio/native/tests/platter_test.cpp` and
  `engines/phairdj-audio/tests/platter.rs` — the tests of the engine and
  of the façade.

### Added — the platter of a deck bends the tempo and brakes the record

The jog wheel of a deck is more than a button now.  Turning the wheel
bends the deck: the hand that turns it sets the speed of the deck
between 0.5 and 1.5 times the speed of its tempo slider, without
touching the slider itself.  Letting go of the wheel puts the deck back
at the speed of the slider at once; a click that does not turn the wheel
still toggles the transport, as it always did.  The wheel shows the
bend as an arc on its rim, in the colour of the deck's warning or of
its information.

The transport row of a deck carries a **BRAKE** button next to the cue
buttons: it starts the vinyl brake of the engine, the ramp that brings
the deck to a stop over 600 ms and pauses it cleanly.  The button
latches while the ramp runs, and the rim of the wheel burns while it
runs.

Both controls are read back from the engine like every other value of a
deck: the bend and the brake of the deck are the truth of the engine,
not the truth of the interface about the engine.

### Changed — the messages of the studio are split over more files

`apps/desktop/src/dj/messages.rs` held more than the 600 lines that the
repository allows for a source file.  The answers of the work that runs
in the background — the waveform, the analysis, the lyrics, the
separation of the stems and the load of a sample — now live in their own
enum, `BackgroundMessage`, in `dj/background_messages.rs`; the messages
of the studio reach them through `DjMessage::Background()`.  The tests of
the read-back were split the same way: the truth of the decks lives in
`dj/readback_tests.rs`, the truth of the studio in
`dj/readback_studio_tests.rs`, and the helpers they share in
`dj/readback_support.rs`.

### Changed — the C interface of the engine is split over more headers

`phairdj_engine.h` was longer than the 600 lines that the repository
allows for a source file.  The DJ effects of a deck now live in
`phairdj_engine_fx.h` and the platter controls in
`phairdj_engine_platter.h`; `phairdj_engine.h` includes both, so including
it exports exactly the same declarations as before.  The C interface of the
engine is therefore unchanged for every caller.

### Added — the effect rack of a deck: the flanger and the phaser

The effect rack of a deck now carries four effects instead of two: the
stereo echo, the stereo reverb, the stereo flanger and the stereo phaser.
The rack is compact, like the rack of djay Pro: a row of four pills names
the effects, the pill of the effect in front is latched, and the controls
below belong to that effect.  The echo keeps its feedback and its beat
division, the reverb its decay, the flanger and the phaser their rate,
their depth and their feedback.  The mix of the rack scales the wet share
of every effect, and the button "RST" clears the rack without losing the
settings of the effects.

The flanger and the phaser reach the engine through the existing façade:
`Engine::set_fx_flanger()` and `Engine::set_fx_phaser()` carry the wet
mix, the rate of the modulation, the depth of the modulation and the
feedback.  The engine reports the wet share of the two effects as well, so
the sliders of the studio follow the engine like the sliders of the echo
and of the reverb do.

The flanger and the phaser are sent to the engine again when the streams
are opened again — after a change of the sample rate, for example — so that
the deck does not lose them.

The wet mix of the flanger and of the phaser are MIDI targets as well:
they are continuous controls with the soft takeover, like every other knob
of the controller.  The same two channels belong to the curated set of the
macros — `deck.0.fx.flanger.wet` and `deck.0.fx.phaser.wet` — so that a
macro an agent writes can drive them (PLUG-007, MACRO-008).

- `apps/desktop/src/dj/fx.rs` — the slots of the rack and the switch
  between them.
- `apps/desktop/src/dj/fx_modulation.rs` — the parameters of the flanger
  and of the phaser and their path to the engine.
- `apps/desktop/src/panels/studio/deck/fx.rs` — the pills and the controls
  of the effect in front.
- `core/phairdj-core/src/macro_channels.rs` — the two new channels of the
  curated set.

### Added — the library preview and the drag into a crate (LIB-010)

The track list of the library carries a new button: it auditions the track
on the cue bus of the engine, so that the DJ hears it in the headphones
without loading it onto a deck.  The button of the track that runs wears
the accent of the interface and stops the preview again; the preview also
ends when a track is loaded onto a deck, when the window leaves the panel
of the library and when the engine says that the preview ended by itself
— the button then wears no accent any more.

Every row of the list carries a grip as well: the DJ takes a track in his
hand with it and drops it onto a manual crate.  The manual crates are the
targets of the drag and they wear the accent while the track is in the
hand.  A mouse button that is let go of anywhere else cancels the drag
and writes nothing.

The requirement of the behaviour is `LIB-010`: the identifier `LIB-007`
was already taken by the backup and the integrity check of the library and
was not renumbered.

### Added — the library preview: a track of the library is auditioned on the cue bus

The engine can now audition a track of the library without loading it onto
a deck.  The preview plays on the cue bus — the headphones — and on
nothing else: the house output never carries the audition, and neither deck
is disturbed by it.

The decoding happens on the control thread, so the audio callback stays
free of allocation, of locks and of system calls; the mixing function of
the player joined the audited list of the realtime check.  Only the
beginning of the track is decoded (30 seconds): a preview is an audition,
not a playback, and a whole track would cost far more memory than the
audition needs.  A preview that is already running is replaced by a new
one, and a stop silences the cue bus at once.

The C interface carries `phairdj_engine_start_preview()`,
`phairdj_engine_stop_preview()` and `phairdj_engine_is_previewing()`; the
façade of the bridge carries `Engine::start_preview()`,
`Engine::stop_preview()` and `Engine::is_previewing()`.

Known limitation: the preview follows the fate of the cue bus — it is heard
through the cue output stream, the second output device of the engine.  An
engine that opens no cue device carries the cue bus in the offline cue
render only, so the preview is silent there in realtime.

- `engines/phairdj-audio/native/src/preview.cpp` — the player: the decode,
  the publication of the decoded audio and the mixing into the cue bus.
- `engines/phairdj-audio/native/src/preview.hpp` — the thread model and
  the handoff between the control thread and the audio callback.
- `engines/phairdj-audio/native/src/mixer.cpp` — the place where the
  preview joins the cue bus.
- `engines/phairdj-audio/native/include/phairdj_engine_preview.h` — the C
  interface of the preview.
- `engines/phairdj-audio/src/preview.rs` — the façade of the preview.
- `engines/phairdj-audio/native/tests/preview_test.cpp` — the tests of the
  player and of the C interface.
- `engines/phairdj-audio/tests/preview.rs` — the tests of the façade.
- `scripts/check-rt-safety.sh` — `PreviewPlayer::mix_into` is audited as a
  realtime function.

### Added — the keyboard map of the studio is read from `config/keymap.toml`

The shipped key map is read at the start of the application now.  The
bindings live in `config/keymap.toml` and the intent vocabulary lives in
the code, so a binding that names an action the build does not know is
refused when the file is read — no dead binding can reach the studio.

The map covers the transport, the cue point, the sync, the auto loop, the
slip mode, the quantize mode, the eight hot cue pads and the four beat
jumps of both decks, plus the panic mute, the centre of the crossfader
and the switch of the focus from one deck to the other.  A binding on a
character key always carries a modifier, so the search field of the
library keeps every character the DJ types.

The user copy of the map lives next to the settings; its bindings win over
the shipped ones key by key.

- `core/phairdj-core/src/config/keymap.rs` — the intent vocabulary
  (`Intent`), the key of a binding (`KeySpec`), the reading of the file
  (`Keymap`) and the embedded default of the map.
- `apps/desktop/src/app/keymap.rs` — the map of the window: the load of
  the shipped file and of the copy of the user, the resolution of a key
  press and the message of the studio every intent stands for.
- `apps/desktop/src/app/hotkeys.rs` — the adapter of the keyboard
  subscription; it no longer carries a binding of its own.
- `config/keymap.toml` — the shipped bindings, written anew.

### Changed — the ranges of the tempo fader follow DECK-006

The ranges of the tempo fader of a deck are ±8 %, ±16 % and ±100 % now, as
DECK-006 asks for.  They lived in two places before: the requirement and a
constant of the desktop shell, and the shell carried two ranges the
requirement does not name.  The list lives in `phairdj-core::config` now, and
the shell reads it from there; the range a deck starts with is read from the
settings of the user as before.

- `core/phairdj-core/src/config/pitch_range.rs` — the ranges and the
  helpers of the cycle.
- `apps/desktop/src/dj/types.rs` — the hard-coded ranges are gone.
- `apps/desktop/src/dj/pitch.rs` — the cycle uses the ranges of the
  settings.

### Changed — the studio follows the mixer state of the engine

The read-back of the mixer chain of a deck and of the crossfader reached the
desktop shell now.  The tick of the studio reads them in the same pass as the
rest of the truth of the engine, and the mixer strip of a deck follows the
values the engine really plays with: the equaliser, the channel trim, the
channel fader, the sweep of the filter, its resonance and the wet share of the
effects.  The position of the crossfader follows the engine as well.

The corner frequency of the filter is no longer a second copy of the curve of
the engine: the readout formats the frequency that the engine reports, so the
interface and the mixer cannot disagree about it.

A studio without an engine keeps the values it holds — there is nothing to
read back, so nothing is invented.

- `apps/desktop/src/dj/readback.rs` — `DeckTelemetry` carries the mixer strip
  of a deck (`Option<DeckMixerState>`), `EngineSnapshot` carries the position
  of the crossfader (`Option<f32>`), and `sync_from_engine_snapshot()` applies
  both to the state of the studio.
- `apps/desktop/src/dj/types.rs` — `DeckState::filter_cutoff_hz`: the corner
  frequency of the filter, as the engine reports it.
- `apps/desktop/src/dj/filter_readout.rs` — the readout of the filter formats
  the frequency of the engine; the constants and the curve of the filter are
  gone.
- `apps/desktop/src/panels/studio/deck/filter.rs` — the row of the filter
  shows the frequency of the engine.
- `apps/desktop/src/dj/reopen.rs` — the corner frequency is cleared when the
  audio streams are opened again; the new engine reports it with the next
  read-back.
- `apps/desktop/src/dj/filter_readout_tests.rs` and
  `apps/desktop/src/dj/readback_tests.rs` — the tests of the readout and of
  the read-back of the mixer strip, among them the engine that is driven
  directly: the deck follows it, the equaliser reads `+10.0 dB` and the
  filter reads the corner frequency of the engine.

### Added — the read-back of the mixer state of a deck

The equaliser, the filter, the resonance, the channel trim, the channel
fader and the DJ effects of a deck could be set, but not read back: a value
that another part of the program changed stayed invisible to the
interface.  The C ABI reports the state of the mixer chain of a deck now,
and the crossfader reports its effective position.  Both calls read the
parameters the engine holds; they take no lock, allocate nothing and are
safe to call while the audio runs.

- `engines/phairdj-audio/native/include/phairdj_engine.h` — the struct
  `PhairdjDeckMixerState` (equaliser, trim, fader, filter, resonance,
  cutoff and the two effects) and the getters
  `phairdj_engine_get_deck_mixer_state()` and
  `phairdj_engine_get_crossfader()`.
- `engines/phairdj-audio/native/src/mixer.cpp` — the implementation of the
  read-back; it reads the atomics of the deck chain and the position of the
  master crossfader.
- `engines/phairdj-audio/native/src/deck.hpp` — the chain of a deck is
  handed out as a constant reference.
- `engines/phairdj-audio/src/ffi.rs` — the bindings of the two getters.
- `engines/phairdj-audio/src/mixer.rs` — `Engine::deck_mixer_state()` and
  `Engine::crossfader()`, and the type `DeckMixerState`.
- `engines/phairdj-audio/native/tests/mixer_state_test.cpp` and
  `engines/phairdj-audio/tests/mixer_state.rs` — the tests of the read-back:
  the neutral state, both decks apart, the equaliser up to +10 dB, the
  killed band, the cutoff of the active filter, the resonance, the
  effects, the crossfader and the refused calls.

### Fixed — the studio and the decks scroll at the smallest window

At the smallest size of the window (1024 x 700) the controls at the
bottom of a deck — the equaliser, the filter, the resonance and the
fader — were clipped away and could not be reached.  The column of a
deck scrolls inside its own frame now, and the body of the studio
panel scrolls as well, so that the decks, the macro strip, the sampler
and the quick library stay reachable at every size of the window.

- `apps/desktop/src/panels/studio/deck.rs` — the column of a deck is
  wrapped in a `scrollable` with the style of the theme; the height of
  the column is the constant `DECK_COLUMN_HEIGHT`.
- `apps/desktop/src/panels/studio.rs` — the body of the panel is
  wrapped in a `scrollable` with the style of the theme.
- `apps/desktop/src/panels/studio/layout_tests.rs` — the tests of the
  layout: the panel and both decks build, and the column of a deck is
  shorter than the smallest window.

### Changed — the security document tells the truth about the plugin hosts

`SECURITY.md` claimed the isolation of the plugin and script hosts as a
property the project maintains.  `platform/phairdj-plugins/src/js/` and
`platform/phairdj-plugins/src/clap/` are placeholders of Phase 2: they
carry no host, no sandbox and no scanner, and the application loads
neither a JavaScript nor a CLAP plugin at runtime.  The document says
so now, and names the MCP bridge as the live extensibility surface —
permission-gated, rate-limited, safe-mode-aware and audited.

- `SECURITY.md` — section 5 states which part of the extensibility
  surface is real today and which part is planned.

### Changed — the hygiene of the repository

- `.gitignore` — the self-hosted CI runner (`actions-runner/`) is
  ignored; the macOS metadata files (`.DS_Store`) were ignored already.
- `scripts/check-file-size.sh` — the script excludes the vendored
  bindings (`vendor/`) and the runner (`actions-runner/`), and points
  at `AGENTS.md` instead of the file that does not exist.
- `.github/pull_request_template.md` — the checklist points at
  `AGENTS.md` as well.

### Added — the downbeat and the fine shift of the beatgrid

The grid of a track was corrected by nudging it ten milliseconds at a
time, but the DJ could not say where the beat really is.  Two actions
edit the grid of a deck by hand now: the downbeat is put under the
playhead, and the grid is shifted by a number of milliseconds (BPM-003).

Both actions write the first beat of the grid onto the deck and store it
in the library as a manual override: the tempo and the hash of the file
stay as they are, only the place of the first beat moves.  The ticks of
the waveform, the counter of the bars and the phase of the deck follow
the new grid at once.

- `apps/desktop/src/dj/beatgrid_edit.rs` — the manual editing of the
  beatgrid: `set_downbeat()` puts the first beat under the playhead,
  `shift_beatgrid()` moves it by milliseconds, and both store the grid
  with `Library::set_beatgrid()`.
- `apps/desktop/src/dj/messages.rs` — the messages `SetDownbeat` and
  `ShiftBeatgrid`; the message `NudgeBeatgrid` is gone, the shift of the
  grid has one name now.
- `apps/desktop/src/panels/studio/deck/grid_edit.rs` — the row with the
  buttons `GRID` `<` `DOWNBEAT` `>` of a deck.

### Changed — the last copy of the channel names is gone

The built-in transitions of the macro crate still wrote the names of the
channels themselves: `crossfader`, `deck.N.eq.low` and
`deck.N.fx.echo.wet` were hardcoded in
`core/phairdj-macros/src/transition.rs`.  The names now come from the
curated set of `core/phairdj-core/src/macro_channels.rs`, so that a
transition, a recorded macro and a macro an agent writes cannot disagree
about a channel name (MACRO-008, PLUG-007).

- `core/phairdj-core/src/macro_channels.rs` — the places of the bands of
  the equaliser are constants of the vocabulary now
  (`EQ_BAND_LOW`, `EQ_BAND_MID`, `EQ_BAND_HIGH`), and `eq_low()` names the
  low band of a deck the way the transition *EQ Bass Swap* drives it.
- `core/phairdj-macros/src/transition.rs` — `CHANNEL_CROSSFADER`,
  `eq_low_channel()` and `echo_wet_channel()` keep their names and their
  behaviour, but read the vocabulary of the core crate.
- `core/phairdj-core/src/macro_channels_tests.rs` — the tests of the
  vocabulary moved into their own file, so that the module stays below the
  limit of 600 lines (CODE-001).

### Changed — the channels of the macros have one home

The names of the channels a transition macro may drive lived in two
places: the plugin crate carried the curated set of the bridge, the
desktop shell carried the same names again — and the studio had already
added a channel the bridge did not know (`deck.N.filter_resonance`), so
an agent could not write a macro that drives the resonance of the filter
of a deck (PLUG-007).

The vocabulary of the macros now lives in one place,
`core/phairdj-core/src/macro_channels.rs`:

- **The table of the curated channels**
  - `core/phairdj-core/src/macro_channels.rs` — the new module.  It holds
    the name of every channel, the control it drives, whether the channel
    belongs to the mixer or to a deck, and the range of the values it
    accepts.  The ranges mirror the defaults of the engine: the fader and
    the crossfader 0 … 1, the trim 0.25 … 2, the sweep of the filter
    −1 … 1, the resonance of the filter 0.5 … 10, a band of the
    equaliser 0 … 2, the wet mix of the echo 0 … 1.
  - `core/phairdj-core/src/lib.rs` — the module is part of the crate.
- **The bridge of the agents**
  - `platform/phairdj-plugins/src/mcp/macro_channels.rs` — the door to
    the table of the core crate; it carries no definition of its own.
  - `platform/phairdj-plugins/src/mcp/macro_arguments.rs` — a step is
    refused when its value lies outside the range of **its own channel**,
    instead of the single range 0 … 1 that fitted no control.  The
    resonance of the filter (0.5 … 10), the trim (0.25 … 2), the bipolar
    sweep of the filter (−1 … 1) and a band of the equaliser (0 … 2) are
    therefore writable by an agent now.
  - `platform/phairdj-plugins/src/mcp/tools.rs` — the schema of
    `create_macro` lists the channels of the table and tells the agent the
    range of each of them.
- **The studio**
  - `apps/desktop/src/dj/macro_controls.rs` — the module reads the names
    of the channels from the core crate and turns the name of an event
    into a control with the vocabulary of the core crate.
  - `apps/desktop/src/dj/filter.rs`, `dj/trim.rs`, `dj/handles.rs` and
    `dj/fx.rs` — the ranges of the controls and the clamps of the studio
    read the constants of the core crate, so that the studio and the
    bridge accept the same values.

### Fixed — an agent may drive the resonance of the filter

The channel `deck.0.filter_resonance` and `deck.1.filter_resonance`
belongs to the curated set of the bridge now, so the tools `create_macro`
and `apply_macro` accept it with a value between 0.5 and 10.0 — the
range of the engine.  A value outside the range is refused with a message
that names the range of the channel (PLUG-007, MIXER-002, MACRO-008).

### Added — the resonance of the filter of a deck

The engine could set the resonance (Q) of the filter of a deck, but the
studio could not reach it: the control was there, but no way to move it.
The resonance now has its own control, its own readout and its own
bindings (MIXER-002).

- **The state and the handlers**
  - `apps/desktop/src/dj/filter.rs` — the new module.  It holds the
    range of the resonance (0.5 … 10.0), the default of a deck (the
    Butterworth value `1 / √2`, the default of the engine), the clamp, the
    readout (`Q 0.71`) and the handlers `set_filter_resonance()` and
    `reset_filter_resonance()`.  The sweep of the filter and its reset
    moved here as well, so that the two controls of the filter live in one
    place.
  - `apps/desktop/src/dj/types.rs` — the deck carries the resonance
    (`filter_resonance`).
  - `apps/desktop/src/dj/messages.rs` — the new messages
    `SetFilterResonance` and `ResetFilterResonance`.
  - `apps/desktop/src/dj/commands.rs` — the trace of the session names the
    new command `SetFilterResonance`.
  - `apps/desktop/src/dj/macro_controls.rs` — the channel of the resonance
    is `deck.N.filter_resonance`; a macro that drives it moves the
    resonance of the deck.  The curated set of the bridge knows the
    channel as well (see *the channels of the macros have one home*
    below), so an agent can write such a macro (PLUG-007).
- **The interface**
  - `apps/desktop/src/panels/studio/deck/filter.rs` — the new module.  It
    holds the row of the sweep of the filter and the new `RES` row: the
    slider of the resonance (0.5 … 10.0), the readout `Q 0.71` and a
    compact `RST` that puts the resonance back to its default without
    touching the sweep.
  - The `RST` of the filter row now bypasses the filter **and** puts the
    resonance back to its default: one click gives the neutral filter.
- **MIDI**
  - `apps/desktop/src/midi/controls.rs` — the new target
    `FilterResonance`: a continuous control, so it needs the soft takeover
    (MIDI-007).  It is offered for both decks in the mapping table.
  - `apps/desktop/src/midi.rs` and `apps/desktop/src/app/midi.rs` — the
    target drives `SetFilterResonance`, and the takeover of the resonance
    is armed when the software moves it.

### Added — the deck filter and the equaliser read in the unit of the booth

The filter of a deck showed a raw bipolar number (`-0.25`) that means
nothing at the booth, and the equaliser showed a linear gain (`1.41`).
Both controls now speak the unit the DJ knows:

- **The filter**
  - `apps/desktop/src/dj/filter_readout.rs` — the new module.  It
    repeats the mapping of the engine: a sweep to the left is a low-pass
    that runs from 20 kHz down to 50 Hz, a sweep to the right is a
    high-pass that runs from 20 Hz up to 20 kHz, and the middle of the
    knob is bypassed.  The readout says `FLAT`, `LPF 1.0kHz` or
    `HPF 632 Hz`.  The engine has no tilt filter, so the readout names
    no tilt.
  - `apps/desktop/src/panels/studio/deck.rs` — the row of the filter
    shows the readout and a compact `RST` button that bypasses the
    filter with one click.
- **The equaliser**
  - `apps/desktop/src/dj/eq_readout.rs` — the new module.  It turns the
    linear gain of a band into the decibels the engine builds the band
    with; the readout says `+0.0 dB` or `-∞ dB`.
  - `apps/desktop/src/panels/studio/deck/mixer.rs` — the value under
    every band reads in decibels.

### Changed — the tests of the diagnostic report live in their own file

`apps/desktop/src/app/tests.rs` grew past the limit of 600 lines
(`CODE-001`).  The tests of the report, of the exported dump and of the
live telemetry moved to `apps/desktop/src/app/report_tests.rs`, which
`apps/desktop/src/app.rs` registers under `#[cfg(test)]`.  Every file of
the workspace stays within the limit again.

### Added — the live telemetry of the engine in the diagnostics and in the bug report

A bug report that names only the configuration cannot explain why the deck
did not move.  The studio now keeps the truth of the engine that the tick
read last (`EngineSnapshot` on `DjState`, `dj/readback.rs`) and shows it
in a new section *Live Audio Telemetry* of the diagnostics panel and in the
exported diagnostic report:

- **The telemetry**
  - `apps/desktop/src/dj/telemetry.rs` — the new module.  The rows name
    the status of the engine and its sample rate, the underruns it
    counted, the peak of the master and the clips the meter latched, the
    transport, the playhead, the loop, the slip mode, the peak and the
    clips of every deck, the recorder of the master mix and the pads of
    the sampler that sound.
  - `apps/desktop/src/panels/diagnostics.rs` — the new section of the
    panel.
  - `apps/desktop/src/app/report.rs` — the exported report carries the
    same rows in its own section *live audio telemetry*.

### Added — the offline acceptance of the beat-roll and of the slip mode

- **The acceptance module**
  - `engines/phairdj-audio/tests/dsp_acceptance/slip_and_roll.rs` — the
    new module.  The region of the roll holds the deck inside its
    boundary and keeps the output continuous (9 wraps, largest jump
    0.00000, longest silence 0 samples, 100 % of the render carried the
    signal, 0 underruns), the hidden playhead runs over the region while
    the deck stays inside it (96128 frames advanced, 114400 frames in
    front of the deck), and the release of the slip mode snaps the
    playhead forward to the track (2224 → 36864, the region released, the
    signal back after one block).
  - The measured values are written down in
    `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §14.  The playback on
    speakers stays **unverified on hardware**.

### Changed — the read-back of the engine is one pass and one place

The tick of the studio read the engine in five places: the playhead and
the transport of the decks in `dj/live.rs`, the loop of a deck in
`dj/loops.rs`, the hidden playhead of the slip mode in `dj/slip.rs`, the
timer of the recorder in `dj/recorder.rs` and the pads of the performance
sampler in `dj/sampler.rs`.  Every one of them asked the engine on its
own, so the interface could show a playhead of one moment next to a
level of another moment.

The read-back is now one pass over the engine and one place that applies
the answer:

- **The unified read-back**
  - `apps/desktop/src/dj/readback.rs` — the new module.  `DeckTelemetry`
    is the truth of one deck, `EngineSnapshot` is the whole truth of the
    engine at one moment, and `EngineTelemetrySource` is the narrow door
    the studio reads the engine through.  `sync_from_engine_snapshot()`
    applies the snapshot to the studio: the playhead, the transport, the
    loop that runs on a deck, the hidden playhead of the slip mode, the
    level meters and their clip latches, the pads of the sampler, the
    underruns and the timer of the master mix recorder — all at once.
  - `apps/desktop/src/dj/live.rs` — `refresh()` is the entry point of the
    tick and nothing else; it delegates to the read-back.
  - `apps/desktop/src/dj/loops.rs`, `dj/slip.rs`, `dj/recorder.rs` and
    `dj/sampler.rs` — the four read-backs that lived here are gone; the
    modules keep the writes they do.
  - `apps/desktop/src/dj/readback_tests.rs` — the new tests: the truth of
    the engine reaches every deck at once, the decks keep their truth
    apart, a loop that the engine dropped is gone, the slip mode follows
    the engine, the clip latch counts the clips of the engine, the timer
    of the recorder counts the frames of the engine, a studio without an
    engine invents nothing, and a stopped engine shows stopped decks.
  - `WHERE_TO_CHANGE.md` — the read-back is named in the sections of the
    behaviour of a deck and of the recording of the master mix.

The behaviour of the studio does not change: a studio without an engine
still keeps the state it holds, the master still falls back to silence
and the pads of the sampler are still quiet.

### Added — the read-back of the loop of a deck from the engine

The engine is the one that knows whether a loop runs: the end of a
beat-roll and the release of the slip mode clear the loop in the engine.
The tick of the studio reads the loop of every deck back from the engine,
so the region that the interface shows is the region that really plays
(DECK-001).  A deck whose loop the engine drops runs no loop: the region
is gone, the flag of the loop is down, and the beat-roll on it is over as
well — a beat-roll runs on a loop of the engine.

- **The read-back of the loop in the tick of the studio**
  - `apps/desktop/src/dj/readback.rs` — the read-back of the loop of every
    deck, together with the rest of the truth of the engine: it asks the
    engine for the region of every deck and moves the state of the deck
    with the answer.  A deck whose region the engine holds runs that
    loop; a deck without a region runs no loop and no beat-roll.
  - `apps/desktop/src/dj/live.rs` — `refresh()` reads the loop of every
    deck back from the engine with every tick of the studio (every 33 ms).
  - `apps/desktop/src/dj/loop_tests.rs` — the new tests of the read-back:
    the loop of the engine reaches the deck, the decks keep their loop
    apart, the deck follows the engine when the engine drops the loop,
    the beat-roll is over when the engine holds no loop, and a studio
    without an engine keeps the loop it was given.
  - `WHERE_TO_CHANGE.md` — the read-back is named in the section of the
    behaviour of a deck, with the façade call it stands on
    (`Engine::loop_region()`).

### Added — the discovery of the realtime functions in the RT-safety gate

The audit of the realtime paths only knew the functions that stood in its
list, so a new function of the audio callback could have been added
without being checked.  The sources are now read the other way round:
every `noexcept` function whose name looks like the name of a realtime
function (`process`, `mix`, `render`, `push`, `pop` and the names that
end in `_into`) is found, and it has to be audited as realtime or to be
named in a new list of the functions that do not run in the callback, with
the reason why.  A function that is in neither list fails the gate.

- **The discovery of the realtime functions**
  - `scripts/check-rt-safety.sh` — the new list
    `rt_non_rt_allowlist` (the functions of the control thread, with
    their reason) and the new discovery step, which reads every source of
    the native engine and checks every function it finds against the
    audited list and the list of the functions that are not realtime.
    The name of a setter or a getter (`set_cue_mix`) is not the name of
    work, so it is not a realtime function.
  - `scripts/check-rt-safety.sh` — `TimeStretch::push` and
    `TimeStretch::process` are audited as realtime functions: they run in
    the callback, behind `Deck::mix_into_key_locked`.  The gate audits 20
    realtime functions now.
  - `WHERE_TO_CHANGE.md` — the audit gate and its two lists are named in
    the section of the audio latency, with the step that keeps them
    honest.

### Added — the per-channel clip latches of the decks and the shared badge wording

The clip latch of a deck now counts the left and the right channel apart,
exactly like the master output: a peak that reaches the full scale in the
left channel latches the left side of the badge of that deck and never the
right one.  The badge of the master and the badge of a deck are written by
one helper, so they read the same way: `CLIP L×3 R×2`.

- **The clip latch of a deck counts its two channels apart**
  - `apps/desktop/src/dj/mixer_state.rs` — `channel_clip_latch`,
    `channel_clip_events` and `channel_clip_active` now carry one entry
    per deck *and* one per channel: the left channel and the right
    channel of a deck hold their clip apart.
  - `apps/desktop/src/dj/meters.rs` — `refresh_channel_clip_latch()` calls
    the same helper (`clip_latch_next()`) for each side of a deck, so the
    decks and the master output can never disagree about what a clip is;
    `reset_deck_clip_latch()` clears both sides of a deck at once and
    leaves the other deck alone.
  - `apps/desktop/src/dj/live.rs` — the tick of the studio moves the
    latch of both channels of every deck with the levels of the engine.
  - `apps/desktop/src/panels/studio/deck/level_meters.rs` — the badge of
    the clip of a deck names the side that reached the full scale
    (`CLIP L×3 R×2`) with the shared helper of the studio.
  - `apps/desktop/src/panels/studio/master_meter.rs` — the badge of the
    master uses the same helper, so the two badges cannot drift apart.
  - `apps/desktop/src/dj/channel_meter_tests.rs` — the tests prove that a
    clip of the left channel of deck A latches the left side of deck A
    only: never the right side, never deck B, and a reset of deck A
    clears both of its sides.
  - `apps/desktop/src/dj/meters_tests.rs` — the tests of the wording of
    the badge: `CLIP`, `CLIP L×3`, `CLIP R×2` and `CLIP L×3 R×2`.

### Added — the verification of the stereo metering of the engine

A new acceptance target proves that the meters of the engine separate the
two channels of the output: a file with a signal of −0.1 dBFS in the left
channel and silence in the right one is rendered offline, and the meters of
the deck and of the master must report the signal on the left side and
silence on the right side.

- **The stereo metering of the engine**
  - `engines/phairdj-audio/tests/dsp_acceptance/stereo_metering.rs` — the
    new target `the_meters_separate_the_two_channels_of_the_output`: it
    drives the real native library through the public `phairdj_audio::Engine`
    API, so the numbers come from the real DSP and not from a mock.  The
    measured values are **deck A left 0.98853 / right 0.00000** and
    **master left 0.91994 / right 0.00000**; they were reproduced in three
    consecutive runs.  The values are written down in
    `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md` §12.5.
  - `WHERE_TO_CHANGE.md` — the target is listed next to the other files of
    the engine, so the measurement can be found and repeated.

### Added — the true L/R stereo peak holds and the shaded loop region of the waveform

The peak hold is now a true stereo peak hold on the master output and on
every deck: the left channel and the right channel hold their peak apart,
so a peak in one channel never lifts the marker of the other one.  While
a loop or a beat roll runs, the region it plays is shaded on the waveform
of the deck.

- **The true L/R stereo peak holds on the decks and on the master**
  - `apps/desktop/src/dj/mixer_state.rs` — the held peaks of the master
    output are now a pair: `master_peak_hold` and `master_peak_hold_age`
    carry one entry for the left channel and one for the right channel,
    exactly like `channel_peak_hold` does for the decks.
  - `apps/desktop/src/dj/meters.rs` — `refresh_master_peak_hold()` moves
    the two channels of the master apart with the same helper, the same
    decay and the same time of the peak hold that
    `refresh_channel_peak_hold()` uses for the decks, so a channel of the
    master and a channel of a deck can never disagree about how long a
    peak stays visible.
  - `apps/desktop/src/dj/live.rs` — the tick of the studio refreshes the
    two held peaks of the master with the levels of the engine.
  - `apps/desktop/src/panels/studio/master_meter.rs` — the two bars of
    the master carry the peak hold of their own channel; the `PK` readout
    names the louder of the two held peaks, for that is the peak the DJ
    has to react to.
  - `apps/desktop/src/panels/studio/deck/level_meters.rs` — the stereo
    bars of a deck carry the peak hold of the left and of the right
    channel, with the `PK` readout of the louder of the two.
  - `apps/desktop/src/dj/meters_tests.rs` — the tests of the master prove
    that the two channels hold their peak apart: a peak of 0.85 in the
    left channel never lifts the marker of the right channel, and a quiet
    left channel never lets the peak of the right channel fall.

- **The shaded loop and beat-roll region of the waveform**
  - `apps/desktop/src/waveform/loop_overlay.rs` — the bounds of the
    shaded region of a running loop and its drawing: a translucent field
    over the frames the loop plays, with the in point and the out point
    marked by two brackets.  The region never leaves the waveform.
  - `apps/desktop/src/waveform.rs` — the waveform of a deck draws the
    shaded region while a loop runs; a beat roll wears another colour
    than an auto loop.

### Added — the metering settings, the CLIP LED of a channel and the stereo level bars of a deck

The four numbers of the meter are now settings the DJ can change, every
channel of the studio has a CLIP LED of its own, and every deck shows
the level of its channel in stereo, with the peak that was held.

- **The metering and clip latch settings in the interface**
  - `apps/desktop/src/panels/settings/meters.rs` — the new section of
    the settings panel: the floor of the scale, the threshold of the
    limiter, the time of the peak hold and the time of the clip latch.
    A click on a chip changes the value at once, the studio takes it
    over without a restart of the shell.
  - `apps/desktop/src/app/message.rs` — the four messages of the
    section: `MeterFloorSelected`, `LimiterThresholdSelected`,
    `PeakHoldSelected` and `ClipLatchSelected`.
  - `apps/desktop/src/app/settings_apply.rs` — the change reaches the
    meter of the studio and the clip latches of the channels without a
    restart; `Save` writes it into the settings file of the user.

- **The CLIP LED of a channel**
  - `apps/desktop/src/dj/mixer_state.rs` — the state of the latch of
    every channel: `channel_clip_latch`, `channel_clip_events` and
    `channel_clip_active`, one entry per deck and one per channel (the
    left channel and the right channel of a deck).
  - `apps/desktop/src/dj/meters.rs` — `refresh_channel_clip_latch()`
    counts a clip of a channel once per passage over full scale and
    keeps it visible for the time the user configured;
    `reset_deck_clip_latch()` acknowledges the clip of a deck — both of
    its channels — and leaves the other deck alone.
  - `apps/desktop/src/dj/live.rs` — the tick of the studio moves the
    latch of every channel with the levels of the engine.
  - `apps/desktop/src/dj/messages.rs` — the message
    `ResetDeckClipLatch(usize)`.

- **The stereo level bars of a deck**
  - `apps/desktop/src/dj/mixer_state.rs` — the state of the held peak
    of every channel: `channel_peak_hold` and `channel_peak_hold_age`,
    one entry per deck.
  - `apps/desktop/src/dj/meters.rs` — `refresh_channel_peak_hold()`
    moves the held peak of every channel with the same helper and the
    same time of the peak hold as the master output
    (`peak_hold_next()`, `MeterSettings::peak_hold_seconds`), so a
    channel and the master can never disagree about how long a peak
    stays visible.
  - `apps/desktop/src/dj/live.rs` — the tick of the studio moves the
    held peak of every channel with the levels of the engine.
  - `apps/desktop/src/panels/studio/level_bars.rs` — the new shared
    helper that draws a level bar: the part of the scale a level fills,
    the colours of the zones it crosses (`TOKENS.success`,
    `TOKENS.warning`, `TOKENS.danger`) and the marker of the peak that
    was held.  The meter of the master and the meter of a channel are
    drawn by it, so the two cannot drift apart.
  - `apps/desktop/src/panels/studio/master_meter.rs` — the meter of the
    master uses the shared helper; the bars, the scale and the peak
    hold look as before.
  - `apps/desktop/src/panels/studio/deck/level_meters.rs` — the new
    module of a deck: the two bars of the channel (left and right),
    the peak that was held and its readout in dBFS.  They stand next to
    the channel fader of the deck, next to the CLIP LED of the channel,
    because that is where the DJ looks when a channel gets too loud.
  - `apps/desktop/src/panels/studio/deck.rs` — the row of the fader
    carries the meter of the channel and the LED of its clip.
  - `apps/desktop/src/panels/studio/deck/mixer.rs` — the LED of the
    clip moved from the mixer strip to the row of the fader, where the
    meter of the channel stands.
  - `apps/desktop/src/waveform.rs` — the plain stereo meter of the
    deck is gone: the channel meter of the studio replaces it and
    shows the peak hold and the zones of the scale as well.

- **The tests**
  - `apps/desktop/src/dj/channel_meter_tests.rs` — the tests of the
    meters of the channel strips: the clip latch of every channel and
    the held peak of every channel, which holds and falls on its own
    deck and uses the time of the peak hold of the user.

### Added — the level meter of the master: the scale, the peak hold and the clip latch

The meter of the master output now names its scale, latches a clip that
was over full scale and takes its numbers from the settings of the user.

- **The settings of the meter are centralised**
  - `core/phairdj-core/src/config/meters.rs` — the new module with
    `MeterSettings`: the floor of the scale (`meter_floor_dbfs`,
    −90 … −30 dBFS), the threshold of the limiter
    (`limiter_threshold_dbfs`, −6 … 0 dBFS), the time of the peak hold
    (`peak_hold_seconds`, 0.2 … 5 s) and the time of the clip latch
    (`clip_latch_seconds`, 1 … 30 s).  The module also holds the points
    of the scale the meter names (`METER_SCALE_LABELS`), the levels of
    the zones (`METER_AMBER_DBFS`, `METER_RED_DBFS`) and the level at
    which the output clips (`CLIP_THRESHOLD_DBFS`).
  - `config/defaults.toml` → `[audio]` — the four shipped defaults
    (`-60.0` dBFS, `-0.7` dBFS, `1.0` s, `10.0` s) with their ranges in
    the comment.
  - `config/schema.json` — the bounds of the four keys; a value outside
    them is refused and named, not silently used.
  - Every field has a serde default, so a settings file that was written
    before the meter had settings still loads and works with the shipped
    defaults.

- **The meter works with the settings of the user**
  - `apps/desktop/src/dj/mixer_state.rs` — the mixer carries the
    `MeterSettings` of the user; the studio keeps no second copy of the
    numbers.
  - `apps/desktop/src/dj/meters.rs` — the arithmetic of the meter reads
    the floor, the threshold of the limiter and the time of the peak
    hold from the settings instead of from local constants.
  - `apps/desktop/src/app/boot.rs` — the start-up hands the settings of
    the user to the studio (`set_meter_settings()`).
  - `apps/desktop/src/app/settings_apply.rs` — a saved settings file
    reaches the meter without a restart of the shell.

- **The clip latch**
  - `apps/desktop/src/dj/mixer_state.rs` — the state of the latch:
    `clip_latch_remaining` (the seconds the clip stays visible) and
    `clip_events` (the number of clips since the last reset).
  - `apps/desktop/src/dj/meters.rs` — `refresh_clip_latch()` counts a
    clip once per passage over full scale — a peak that lasts ten ticks
    is one clip — and keeps it visible for the time the user configured;
    `reset_clip_latch()` takes the latch and the counter back to zero.
  - `apps/desktop/src/dj/live.rs` — the tick of the studio moves the
    latch with the levels of the engine.
  - `apps/desktop/src/dj/messages.rs` — the new message
    `ResetClipLatch`.

- **The meter in the interface**
  - `apps/desktop/src/panels/studio/master_meter.rs` — the scale is
    named: a tick and a number (`0`, `-6`, `-12`, `-24`) stand at every
    point of it.  The badge of the clip shows `CLIP ×N` while a clip is
    latched, and a click on it acknowledges the clip.
  - `apps/desktop/src/theme/studio.rs` — the style of the badge; every
    colour still comes from the token set.

### Added — the readouts of a deck: the beat counter, the time and the track-ending alert

- **The four-beat LED counter**
  - `apps/desktop/src/dj/beat_counter.rs` — the bar and beat counter of a
    deck: the place of the playhead in the beatgrid of the track.
  - `apps/desktop/src/panels/studio/deck/header.rs` — the four LEDs above
    the platter of a deck.  The LED of the downbeat wears the colour of
    the deck, the LEDs of the other beats the info colour of the token
    set; a deck without a beatgrid shows four quiet dots and no bar
    number, because a guessed bar number is worse than none.

- **The Remaining/Elapsed time toggle**
  - `apps/desktop/src/dj/time_display.rs` — the time of a deck: the time
    that is left, the time that ran and the switch between them.  The
    mode belongs to the deck, so the two decks can show different numbers
    at the same time.
  - `config/defaults.toml` → `[ui] time_remaining_mode` — the mode the
    decks start with.  The mode the DJ chooses in the session is written
    into the settings file, so the next start of PhairDJ begins in the
    mode the DJ mixed by.
  - `apps/desktop/src/app/time_display.rs` — the persistence of that
    mode, like the curve of the crossfader.

- **The track-ending alert below 30 seconds**
  - `core/phairdj-core/src/config/time_display.rs` — the threshold of the
    warning about the end of a track.  It is a setting of the user
    (`config/defaults.toml` → `[ui] ending_soon_seconds`, 5 … 120
    seconds), and the studio carries no second copy of it.
  - `apps/desktop/src/panels/studio/ending_alert.rs` — the alert of the
    mixer: "DECK A ENDS IN 14s".  It stands in the mixer between the two
    decks, so the DJ sees the track that ends first whichever deck it is
    on, and it wears the danger colour of the token set.
  - `apps/desktop/src/dj/time_display.rs` — the text of the alert and the
    decision that a deck ends soon.

### Added — the actionable track-ending alert (the rescue blend)

The alert that names the deck whose track ends soon now carries the gesture
that rescues the set: one click starts the other deck and sweeps the
crossfader over to it.

- `apps/desktop/src/dj/macro_transition.rs` — the **rescue blend**
  (`rescue_blend()`): the deck that ends is the deck that leaves, the other
  deck starts when it waits, and the blend is anchored to the playhead of the
  deck that ends.  A deck that waits without a track is refused with a
  notice — the studio does not pretend that a blend into an empty deck is a
  blend.
- `apps/desktop/src/panels/studio/ending_alert.rs` — the badge of the deck
  whose track ends soon now stands above the gesture: "BLEND → B" when the
  other deck waits with a track, "LOAD B — NO TRACK ON B" when it does not.
  The gesture is never offered when it cannot run.
- `apps/desktop/src/dj/messages.rs` — the message `RescueBlend`.
- `apps/desktop/src/dj/focus_tests.rs` — the tests of the rescue.

### Added — the focused deck of the studio

The studio has two decks and one pair of hands: the deck that has the focus
is the deck the DJ works with.  The focus is a property of the session, not
a setting of the user, and it starts on deck A.

- `apps/desktop/src/dj/focus.rs` — the focused deck (`focused_deck()`,
  `focused_deck_label()`, `set_focused_deck()`, `toggle_focused_deck()`).  A
  deck the studio does not have is refused, so a wrong message cannot move
  the focus onto a deck that is not there.
- `apps/desktop/src/app/hotkeys.rs` — the key `Tab` moves the focus to the
  other deck.  `Tab` carries no text, so it never steals a character of the
  search field.
- `apps/desktop/src/midi/controls.rs` — the new target `FocusDeckToggle` of
  the controller.
- `apps/desktop/src/panels/studio/deck/header.rs` — the pill in the header
  of a deck names the deck with the focus.
- `apps/desktop/src/panels/library.rs` and
  `apps/desktop/src/panels/studio/quick_library.rs` — the load button of a
  track loads onto the deck that has the focus.
- `apps/desktop/src/dj/focus_tests.rs` and `apps/desktop/src/midi/focus_tests.rs`
  — the tests of the focus.

### Added — the quantize mode of a deck and the offline DSP acceptance suite

- **The quantize mode per deck (DECK-009)**
  - `apps/desktop/src/dj/quantize.rs` — the quantize mode of a deck: a hot
    cue, a loop or a beat-roll that is triggered while the mode is active is
    placed on the next boundary of the beatgrid of the deck instead of at
    the position of the press.
  - `apps/desktop/src/dj/quantize_tests.rs` and
    `apps/desktop/src/midi/quantize_tests.rs` — the tests of the placement
    and of the switch of the controller.
  - `apps/desktop/src/panels/studio/deck.rs` — the switch of the mode in the
    deck of the studio.
  - `apps/desktop/src/midi/controls.rs` — the new target `QuantizeToggle` of
    the controller.

### Added — the offline DSP acceptance suite

The audio engine is now measured offline: the real native library is
rendered and the result is analysed, so the DSP behaviour is proven by
numbers instead of by ear.

- `engines/phairdj-audio/tests/dsp_acceptance.rs` — the render-and-analyse
  suite of the engine:
  - the parameter ramps of the fader, the trim and the equaliser are
    measured against the discontinuity of an unsmoothed step (MIXER-006);
  - the sum in front of the master limiter is measured and the render at
    full master gain is written into a WAV file that must stay inside full
    scale (MIXER-005);
  - the three curves of the crossfader are measured at the quarter point of
    the travel (MIXER-003);
  - the wrap of a loop region is rendered over 40 wraps and must produce
    neither a click nor a dropout (DECK-004).
  - The suite runs with `--nocapture`, so every measured value is printed.


### Added — M2 to M7: the DJ application

The engine, the studio and the analysis chain that turned the shell of M1
into a working DJ application. Every entry names the module that carries
the behaviour; the acceptance evidence for these milestones is still
missing (see `docs/acceptance/REQUIREMENT-COVERAGE.md`).

- **Audio engine and output (M2)**
  - `engines/phairdj-audio/native/` — the native C++20 engine: two decks,
    the per-deck chain (deck → trim → equaliser → filter → effects →
    fader), the mixer with the crossfader, the master chain with the
    peak limiter, the output device selection, the pre-fader headphone
    cue bus on a second PortAudio stream, the WSOLA key lock (master
    tempo), and the stereo echo and Schroeder reverb of the DJ effect
    rack.
  - `engines/phairdj-audio/src/` — the safe Rust façade (`lib.rs`,
    `ffi.rs`, `mixer.rs`, `devices.rs`, `tempo.rs`, `fx.rs`, `cue.rs`).
  - `apps/desktop/src/dj/` — the studio that drives the real engine:
    transport, cue points, hot cue pads, auto loops, phase-synced sync
    lock, beat jumps, beatgrid nudge, TAP tempo, pitch ranges, key lock,
    macro recording and beat-anchored replay.

- **Beatgrid, key and analysis (M4)**
  - `engines/phairdj-audio/native/` — the tempo detector, the beatgrid and
    the Krumhansl-Schmuckler key detection.
  - `core/phairdj-library/src/` — the persistence of the detected musical
    key and the loudness measurement; the schema moved to version 4 with
    the columns `loudness_lufs`, `peak_dbfs` and `true_peak_dbfs`.
  - `apps/desktop/src/camelot.rs` — the Camelot wheel and the harmonic
    fit of the two decks.

- **Loudness and auto gain (M5 of the mixer chain)**
  - `engines/phairdj-audio/` — the BS.1770-4 meter (integrated loudness,
    sample peak, true peak) and `recommended_trim_linear_with_headroom()`.
  - `core/phairdj-core/src/config/auto_gain.rs` — the settings of the auto
    gain: the switch, the target loudness, the headroom and the three
    presets (−14 LUFS Club, −16 LUFS Stream, −11 LUFS Loud).
  - `apps/desktop/src/dj/auto_gain.rs`, `apps/desktop/src/dj/loudness.rs`
    and `apps/desktop/src/dj/trim.rs` — the channel trim of a deck, the
    matching of a measured track to the target, and the AUTO button of
    the mixer strip. A track that was never measured keeps its trim.

- **Stem separation (M5)**
  - `engines/phairdj-stems/` — the four-stem separation behind the
    `StemBackend` trait, the ONNX backend for every platform and the MLX
    backend for Apple Silicon behind the optional `mlx` feature, the job
    queue, the stem cache, the progress events and the model download.
  - `apps/desktop/src/dj/stems.rs` — the stems in the studio. The
    separation is optional for the playback; a track without stems plays
    normally.

- **Transition macros (M6)**
  - `core/phairdj-macros/` — the recorder, the beat-anchored replay, the
    JSON document of a macro and the store in the application-support
    directory.
  - `apps/desktop/src/dj/macros.rs`, `apps/desktop/src/dj/macro_controls.rs`
    and `apps/desktop/src/panels/studio/macros.rs` — the recording, the
    replay and the live override of the user.

- **Lyrics (M7)**
  - `formats/phairdj-lyrics/` — the LRC parser, the resolver of the local
    sidecar and of the cache, and the exporter.
  - `apps/desktop/src/dj/lyrics.rs` and `apps/desktop/src/panels/lyrics/` —
    the *now* and the *next* line in the studio. The network lookup stays
    opt-in and carries no audio.

- **Agent bridge (M7)**
  - `platform/phairdj-plugins/src/mcp/` — the curated tool set, the
    permission scopes, the rate limiter (10 calls per second and client)
    and the audit log. The default policy is empty, so an unconfigured
    bridge refuses every call.
  - `apps/desktop/src/mcp.rs` and `apps/desktop/src/mcp/backend.rs` — the
    access the user granted, the safe mode, the diagnostic view and the
    export of the audit log.

- **MIDI**
  - `apps/desktop/src/midi/profile.rs` — three built-in controller presets
    (PhairDJ Default, 2-Deck Controller, DDJ-FLX4 Style) and the profile
    file of the user.
  - `apps/desktop/src/midi/map.rs` and `apps/desktop/src/panels/settings/midi.rs`
    — the interactive MIDI learn.
  - `apps/desktop/src/midi/takeover.rs` — the soft takeover of the
    continuous controls.
  - New learn targets: hot cue, beat jump, beat loop, key lock and the
    mix of the effect rack.

- **Packaging (PLATFORM-002)**
  - `scripts/package-macos.sh` — the standalone `PhairDJ.app` bundle that
    starts from the Finder without `DYLD_LIBRARY_PATH`.

### Added — the performance pads, the crates and the agent transport

The features that the interface of the studio grew after the first
milestones. Every entry names the module that carries the behaviour.

- **Eight hot cue pads (DECK-003)**
  - `apps/desktop/src/dj/hot_cues.rs` and
    `apps/desktop/src/panels/studio/deck/hot_cues.rs` — the eight pads of a
    deck in two banks of four; every pad has its own colour, and the pad
    of the second bank is cleared like the pad of the first one.
  - `apps/desktop/src/dj/types.rs` — the constant `HOT_CUE_SLOTS`, the
    single source of the number of the pads.

- **The slip mode and the beat-roll pads**
  - `apps/desktop/src/dj/slip.rs` — the slip mode with its hidden
    playhead: the loop keeps running under the playhead, and the playhead
    returns to the loop as soon as the loop is released.
  - The same module carries the four beat-roll pads: a quarter beat, a
    half beat, a beat and two beats.
  - `apps/desktop/src/midi/beat_roll.rs` — the sizes of the pads of a
    controller, counted in quarter beats.

- **The crates of the library (LIB-006)**
  - `core/phairdj-library/src/smart_crates.rs` and
    `core/phairdj-library/src/smart_crates_store.rs` — the smart crates: a
    saved filter that the library evaluates (schema version 5).
  - `core/phairdj-library/src/manual_crates.rs` and
    `core/phairdj-library/src/manual_crates_store.rs` — the manual crates:
    a named, ordered membership that the user fills by hand (schema
    version 6). A track that leaves the library leaves every crate.

- **The transport of the agent bridge (PLUG-007)**
  - `platform/phairdj-plugins/src/mcp/stdio.rs` — the JSON-RPC transport
    over standard input/output; a malformed message is answered with an
    error and does not stop the bridge.
  - `platform/phairdj-plugins/src/bin/phairdj-mcp.rs` — the standalone
    server that speaks the transport to an external agent.

- **The macro tools of the agent bridge (PLUG-007, criterion 3)**
  - `platform/phairdj-plugins/src/mcp/macro_arguments.rs`,
    `platform/phairdj-plugins/src/mcp/macro_documents.rs` and
    `platform/phairdj-plugins/src/mcp/macro_channels.rs` — the arguments of
    `create_macro` and `apply_macro`, the document format of a macro and
    the channels a macro may drive.
  - `apps/desktop/src/dj/macro_studio.rs` — the studio that replays the
    macro the agent fired.

### Added — the phrases, the waveform cache and the management of the cache

The features that give the DJ the phrases of a track, the cached waveform
of a file and the numbers of the cache the application keeps.

- **The phrases and the section markers (BPM-004, schema version 7)**
  - `core/phairdj-library/src/phrases.rs` — the table of the phrases: every
    section keeps its start, its end, its kind and the certainty of its
    naming. The phrases of a track are replaced as a whole, so a track
    never carries the phrases of two measurements at the same time.

- **The cached waveform of a file (schema version 8)**
  - `core/phairdj-library/src/waveforms.rs` — the table of the cached
    waveforms. The cache carries the hash of the content it was computed
    from, so a file that changed invalidates its waveform on its own.
  - `apps/desktop/src/dj/waveform_store.rs` — the studio asks the library
    for the waveform of the hash it has and gets nothing back when the
    cached one belongs to another version of the file.

- **The armed macro waits for a phrase (MACRO-003)**
  - `apps/desktop/src/dj/macro_arm.rs` — a macro that is armed on a deck
    fires at the next boundary of the track: the start of the next phrase,
    or the next downbeat of the beatgrid when the track has no phrases.
    The arming can be taken back at any time.

- **The management of the cache (Library & Waveform Cache)**
  - `core/phairdj-library/src/cache.rs` — `LibraryCacheStats` and
    `Library::cache_stats()`: the number of the tracks, of the cached
    waveforms with their exact size in bytes, of the phrases and of the
    beatgrids. `Library::clear_waveform_cache()` deletes the rows of the
    waveforms and nothing else; it answers how many rows it removed.
  - `apps/desktop/src/app/cache.rs` and
    `apps/desktop/src/panels/settings/cache.rs` — the new section "Cache &
    Analysis" of the settings panel: the numbers of the cache, the size of
    the stem cache, the button "Refresh Stats", the analysis of the tracks
    that still miss a tempo, a key or a loudness, and the clear of the
    waveform cache. The clear asks twice — the warning names what stays —
    so the data of the user is never wiped by accident.

### Added — the performance sampler and the kit of the user

The four pads of the performance sampler and the persistence of the kit
the user leaves behind: the pads of the studio survive a restart, and the
files of the user are never touched.

- **The four pads of the performance sampler (SAMPLER-001)**
  - `engines/phairdj-audio/native/src/sampler.cpp` and `sampler.hpp` — the
    four slots of the sampler in the real-time path: the handoff between
    the thread of the interface and the thread of the engine is
    lock-free, and the pads are mixed into the master bus before the peak
    limiter.
  - `engines/phairdj-audio/src/sampler.rs` — the façade of the sampler:
    the load of a sample, the trigger, the stop, the gain and the loop.
  - `apps/desktop/src/dj/sampler.rs` — the studio: the four pads, the
    choke group that lives in the studio and not in the engine, and the
    pads that hold no file and therefore make no sound.
  - `apps/desktop/src/panels/studio/sampler.rs` and
    `apps/desktop/src/panels/sampler_pads.rs` — the four pads of the
    interface and the load of a sample from the library.

- **The kit of the user survives a restart (SAMPLER-001)**
  - `apps/desktop/src/dj/sampler_kit.rs` — the file `sampler_kit.json` in
    the configuration directory of the platform: the file of every pad,
    its gain, its loop and its choke. The file is written with the
    permissions of a private file, it is replaced in one step so that a
    half written kit can never be read, and a symbolic link in its place
    is refused. A kit that is damaged is reported and never guessed — and
    it is not overwritten, so the file of the user stays as it is.
  - `apps/desktop/src/app/boot.rs` — the start of the application restores
    the gain, the loop and the choke of every pad right away and decodes
    the samples of the pads whose file is on the disk in the background.
    A pad whose file is missing is reported by name and file; the other
    pads of the kit are restored unchanged.

- **The waveform of a file is bound to its path**
  - `engines/phairdj-audio/native/src/waveform.hpp` and `engine_dsp.cpp`
    — `phairdj_engine_compute_waveform_file` measures the waveform of a
    *file*, not of a deck, so the worker can measure a track that is not
    on a deck.
  - `engines/phairdj-audio/src/waveform.rs` — the façade of the
    path-bound measurement.
  - `apps/desktop/src/dj/waveform.rs` — the deck paths are read under a
    mutex: the waveform that arrives belongs to the file it was measured
    for.

- **The background worker of the waveform and the two-step clear of the stem cache**
  - `apps/desktop/src/dj/waveform.rs` and `apps/desktop/src/app/io.rs` —
    the extraction of the waveform runs on its own thread, so the window
    keeps drawing while a track is measured.
  - `apps/desktop/src/app/cache.rs` and
    `apps/desktop/src/panels/settings/cache.rs` — the clear of the stem
    cache asks twice as well: the warning names what stays, so the data
    of the user is never wiped by accident.

### Added — the recording of the master mix

The REC button of the studio writes the master output of the engine into a
WAV file of the user. The file belongs to the user, carries the moment of
the recording in its name and is never changed by the application again.

- **The recording of the master mix (RECORD-001)**
  - `engines/phairdj-audio/native/src/recorder.cpp` and `recorder.hpp` —
    the capture in the real-time path: the audio callback copies the
    master frames into a ring buffer without a lock, and a writer thread
    writes the 24-bit WAV file through libsndfile. Frames the writer
    could not keep up with are counted, never hidden.
  - `engines/phairdj-audio/src/recorder.rs` — the façade of the capture:
    the start, the stop, the number of captured frames and the statistics
    of a recording.
  - `apps/desktop/src/dj/recorder.rs` — the studio: the REC button, the
    timer that counts the captured frames of the engine, the name of the
    file (`PhairDJ-Mix-YYYYMMDD-HHMMSS.wav`, never the same twice in the
    same second) and the notice that names the file and the duration of
    the last recording.
  - `apps/desktop/src/dj/live.rs` — the tick of the studio reads the
    running time of the recording from the engine.
  - `apps/desktop/src/dj/reopen.rs` — a running recording is closed
    before the audio streams are opened again, so that a change of the
    device never truncates a file of the user.
  - `apps/desktop/src/panels/studio.rs` and `apps/desktop/src/view.rs` —
    the REC button of the studio and the badge of the recorder in the
    header of the window.
  - `core/phairdj-core/src/config/paths.rs` — the recordings folder of
    the user: the music folder of the platform, or the data folder of the
    application when the machine has no music folder. The folder appears
    when the first recording starts.

### Added — the curves of the crossfader

The crossfader of the mixer no longer blends the two decks in one fixed way:
the DJ chooses the curve of the blend and the choice is remembered.

- **The curves of the crossfader (MIXER-003)**
  - `core/phairdj-core/src/config/crossfader_curve.rs` — the curve of the
    crossfader as a setting of the user: the constant-power curve, the
    linear blend and the scratch cut.  The name of the curve lives in
    `config/defaults.toml` and in `config/schema.json`; a settings file
    of an older build does not name it and is read with the constant-power
    curve.
  - `apps/desktop/src/dj/crossfader.rs` — the curve of the session: it is
    given to the engine when the application starts and again whenever
    the audio streams are opened anew, so a new engine mixes the same
    way the old one did.
  - `apps/desktop/src/panels/studio/crossfader.rs` — the three pills
    POWER, LINEAR and CUT under the crossfader of the mixer; the pill of
    the curve that is active carries the accent of the interface.
  - `apps/desktop/src/panels/settings.rs` — the curve of the crossfader
    in the section "Audio" of the settings, next to the sample rate and
    the buffer size.  The curve applies live and is written into the
    settings file right away.

### Added — the curve of the crossfader for the agent and for the controller

The curve of the crossfader is reachable the way the other controls of the
studio are: an agent may name it, and a controller may cycle through it.

- **The agent sets the curve of the crossfader (PLUG-007, MIXER-003)**
  - `platform/phairdj-plugins/src/mcp/tools.rs` — the new tool
    `set_crossfader_curve` of the curated set. It needs the permission
    `transport_control`, so the safe mode of the bridge and a read-only
    grant refuse it; the refusal lands in the audit log.
  - `platform/phairdj-plugins/src/mcp/arguments.rs` — the argument `curve`
    with the three curves of the studio: `constant_power`, `linear` and
    `scratch_cut`. A name that is not one of them is refused.
  - `apps/desktop/src/mcp/backend.rs` — the tool sets the curve of the mixer
    of the running studio and writes it into the settings file, so that the
    curve of the agent survives the next start of PhairDJ.
  - `platform/phairdj-plugins/src/mcp/headless.rs` — the standalone server
    has no studio and refuses the tool honestly.
- **The controller cycles through the curves (MIDI-007, MIXER-003)**
  - `apps/desktop/src/midi/controls.rs` — the new target
    `CrossfaderCurveCycle`: a trigger of the group *Mixer* that walks
    through the equal-power curve, the linear blend and the scratch cut.
  - `apps/desktop/src/dj/crossfader.rs` — `next_curve()` names the curve
    that follows a curve in the cycle.
  - `apps/desktop/src/midi.rs` — the target of the controller sends
    `DjMessage::SetCrossfaderCurve` with the curve that follows the curve
    of the moment.
- **The agent writes a macro of the echo of a deck (MACRO-008)**
  - `platform/phairdj-plugins/src/mcp/macro_channels.rs` — the wet mix of
    the echo of a deck (`deck.0.fx.echo.wet`, `deck.1.fx.echo.wet`) joins
    the curated controls, so an agent can write the macro of an *Echo Out*
    transition. The names are the names the built-in transition uses.

### Changed — the hot cues of the agent and of the controller

- **The agent bridge reaches the eight hot cues (PLUG-007)**
  - `platform/phairdj-plugins/src/mcp/arguments.rs` — the cues of the
    `trigger_cue` tool are `play` and `hot_cue_1` to `hot_cue_8`; the name
    of a pad that does not exist is refused.
  - `platform/phairdj-plugins/src/mcp/tools.rs` — the schema of the tool
    names the eight pads, so an agent sees them.
  - `apps/desktop/src/mcp/backend.rs` — the pad of the agent drives the
    slot of the studio.
- **The DDJ-FLX4 style preset binds the second bank of the pads (MIDI-006)**
  - `apps/desktop/src/midi/profile.rs` — the pads five to eight are bound
    on the notes 53 to 56 of the channel of their deck; no other control
    of the preset shares one of these notes.
- **A track without a loudness is not finished (MIXER-008)**
  - `apps/desktop/src/app/analysis.rs` — the rule of the pending analysis
    now covers the loudness as well: a track is finished when it carries a
    tempo, a key *and* a loudness measurement. The auto gain needs the
    loudness, so a track without one is analysed again. The rule lives in
    one place, so the button of the library panel and the count of the
    section "Cache & Analysis" cannot drift apart.

### Security — the separation model and the soft takeover

The findings of the audit of 24 December 2026 that touch the security and
the quality of the release.

- **The separation model is verified (STEM-003)**
  - `engines/phairdj-stems/src/model_integrity.rs` — the SHA-256 digest of
    the weights, the digest that upstream records in the Git LFS pointer of
    the file, and the check that every model file has to pass before it is
    used for an inference. A file that does not match is refused.
  - `engines/phairdj-stems/src/model_download.rs` — the download is written
    to a temporary file and is only moved into place when its digest
    matches; a file that fails the check is deleted and the model that was
    there before stays untouched.
  - `engines/phairdj-stems/src/worker.rs` and `src/onnx.rs` — the digest is
    checked before the weights are loaded.

- **The download of the weights needs the consent of the user (SEC-002)**
  - A separation never fetches the weights any more. Without a model — or
    with a model whose digest does not match — the separation stops with a
    message that names the reason and where the model comes from.
  - `apps/desktop/src/app/stems_model.rs` and
    `apps/desktop/src/panels/settings/stems.rs` — the button "Download
    Stems Model" in the settings starts the download of the about 290 MB and
    reports its progress. It is the only way the weights reach the
    machine.

- **The soft takeover is visible (MIDI-007, criterion 3)**
  - `apps/desktop/src/app/midi.rs` — the controls that wait for their
    takeover are reported with their name and the value the software shows.
  - `apps/desktop/src/panels/takeover.rs` — the badge that names them in
    the studio and in the MIDI section of the settings. It disappears as
    soon as the hardware has crossed the value of the software.

- **The library does not declare an unused dependency**
  - `core/phairdj-library/Cargo.toml` — `serde_json` was declared and
    never used; it is removed.

### Changed — the repository becomes PhairDJ

The repository was renamed from **PhraseDJ** to **PhairDJ** and restructured.
The application is now an independent, clean-room implementation of a
professional DJ application; see [ADR-0001](docs/adr/ADR-0001-clean-room-reimplementation-of-a-dj-professional-clone.md).

- **Licence:** MPL-2.0 → **AGPL-3.0-or-later** for the whole workspace
  ([ADR-0003](docs/adr/ADR-0003-licence-change-mpl-2-0-to-agpl-3-0-or-later.md)).
- **Topology:** the flat `crates/` directory was replaced by the layered
  workspace `core/`, `engines/`, `formats/`, `platform/`, `apps/`
  ([ADR-0002](docs/adr/ADR-0002-workspace-topology-and-dependency-direction.md)).
- **Crate names:** `pdj-*` → `phairdj-*`, including the native C++ audio
  library `phairdj_audio` and its public header `phairdj_engine.h`.
- **User interface:** the Tauri shell with a TypeScript/React frontend was
  removed. The desktop application is plain Rust with the iced framework
  ([ADR-0005](docs/adr/ADR-0005-pure-rust-user-interface-with-iced-instead-of-tauri-and-typescript.md)).
- **Platform order:** macOS first, Linux second, Windows later
  ([ADR-0006](docs/adr/ADR-0006-platform-order-macos-then-linux-then-windows.md)).
- **Documentation:** the requirements baseline, the acceptance protocol, the
  architecture, the ADRs, the roadmap and the quality model replace the former
  specification set, which is preserved under `docs/legacy/`.
- **Gates:** `scripts/validate-repo.sh` enforces the topology, the dependency
  direction, the licence headers, the absence of the retired identifiers, the
  file length limits and the version consistency; CI runs it together with
  formatting, lint, tests, the native engine tests, the licence audit and the
  security audit.

### Removed

- The Tauri desktop shell, the TypeScript/React frontend, the Vite and pnpm
  build configuration, and the application icons of the retired shell.
- 2,654 build artefacts of `apps/desktop/src-tauri/target/` that had been
  committed to the repository by mistake.

### Added

- **Loudness based auto gain** — the studio now matches a track to a
  target loudness instead of leaving the level to the ear of the DJ:
  - `config/defaults.toml` and `phairdj-core::config` — the settings
    `audio.auto_gain_enabled`, `audio.auto_gain_target_lufs` and
    `audio.auto_gain_headroom_dbfs` with the shipped defaults (on,
    −14 LUFS, −1 dBFS) and the presets −14 LUFS Club, −16 LUFS Stream
    and −11 LUFS Loud.  A user file that was written before the auto
    gain existed keeps loading with the shipped defaults.
  - `engines/phairdj-audio` — `recommended_trim_linear_with_headroom()`,
    the auto gain with the headroom of the user; a test keeps the
    constants of the engine and the ones of the configuration aligned.
  - `apps/desktop` — the loudness the engine measured is stored in the
    library of the user and shown in the track list; a track that is
    loaded onto a deck is matched to the target loudness, and the AUTO
    button of the mixer strip matches it with one click.

- `REQUIREMENTS.md` — 135 requirements across 17 areas, each with acceptance
  criteria and a verification method. `MIXER-008` (channel trim and loudness
  based auto gain) and `MIXER-009` (per-deck DJ effect rack) were added on
  24 December 2026 for behaviour that was implemented but had no identifier.
- `ROADMAP.md`, `project/project.yaml`, `docs/project/` — the milestone
  plan, the machine-readable project plan, the risk register and the decision
  log.
- `ARCHITECTURE.md`, `docs/adr/`, `docs/design/BUILD-CONTRACT.md` — the
  architecture, eight decision records and the binding contract for every crate.
- `QUALITY.md`, `AGENTS.md`, `GLOSSARY.md`, `WHERE_TO_CHANGE.md` — the
  acceptance model, the working rules, the vocabulary and the change map.
- `apps/desktop` — the desktop shell in plain Rust.

### Added — M1: shell and library

- `core/phairdj-core/src/config/` — the settings loader, the schema
  validator (schema ↔ defaults ↔ Rust, both directions), the platform
  location provider and the diagnostic report.
- `core/phairdj-library/` — the SQLite library with the idempotent,
  content-hash based import, the search API, the versioned schema with its
  migration chain, the backup and integrity path and the analysis state.
- `apps/desktop/` — the iced shell with the library browser, the settings
  panel and the diagnostics panel, including the diagnostic dump export.
- `core/phairdj-library/benches/search_latency.rs` — the PERF-006 latency
  benchmark. It prints the query plan SQLite uses and fails when the p99
  exceeds the budget.
- `docs/acceptance/` — the acceptance records of M0 and M1, the index and
  the requirement coverage table.

### Fixed

- The structural gate rejects `.js` sources in addition to `.ts`, `.tsx`
  and `.jsx`.
- A data file that is a symbolic link is refused instead of being written
  through (SEC-004).
- The settings carry a `schema_version`; an unknown version is reported by
  name instead of being guessed.
