# PhairDJ Glossary

The terms PhairDJ uses for DJ practice, audio engineering, and its own
architecture. Every entry gives the definition, the usual synonyms, and the
distinction that keeps two similar terms apart.

The DJ terms describe what a DJ does; the software terms describe how the
application implements it; the project terms describe how the repository is
organised.

---

## 1. DJ practice

**Beatgrid** — the time-aligned grid of beats inside a track, used for syncing,
for loops, and as the anchor of a transition.
*Synonyms:* beat marker grid, beat map.
*Distinction:* the grid is the time reference. The **tempo** is the speed of
that grid, the **phase** is where the grid currently sits relative to the
playhead. A grid can be correct while the tempo is wrong (or the other way
round).

**BPM (beats per minute)** — the speed of the beat.
*Synonyms:* tempo.
*Distinction:* tempo as heard (the musical speed) and tempo as stored (the
value in the library) can differ after a manual pitch change; the stored value
describes the *track*, the pitch fader describes the *playback*.

**Sync** — automatically matching the tempo of one deck to the other and
aligning the phase, so that the beats run together.
*Synonyms:* beat sync, tempo sync.
*Distinction:* sync matches *time*. It says nothing about the key; that is the
job of key lock.

**Key lock** — changing the playback speed without changing the musical key.
*Synonyms:* keylock, pitch bend with key protection, master tempo.
*Distinction:* key lock keeps the key fixed while the tempo changes. The
opposite — keeping the tempo fixed while the key changes — is key change /
transpose. A "pitch fader with key lock" is the vinyl-style behaviour in
which the pitch range can be limited to preserve the key.

**Hot cue** — a cue point the DJ can trigger from the hardware, without
touching the computer.
*Synonyms:* hot cue point, performance cue.
*Distinction:* a **cue point** is a stored marker in the track; a **hot cue**
is a cue point that is assigned to a physical button or key. The repository
uses "hot cue" for the assignable kind. A deck holds eight hot cues in two
banks of four pads, and the agent bridge names them `hot_cue_1` to
`hot_cue_8`.

**Cue point** — a stored marker in a track that the player can jump to
instantly.
*Synonyms:* marker, bookmark, hot cue (colloquially).
*Distinction:* a cue point is data in the library and in the engine; a hot cue
is the binding of that data to a control.

**Performance sampler** — the set of short samples that a DJ triggers with
the hand or with a pad of the controller, to put a sound effect, a loop of a
phrase or a vocal chop over the mix.
*Synonyms:* sampler, sample pads, performance pads.
*Distinction:* the performance sampler is *not* a deck. A deck plays a track
from its beginning and can be pitched, beat-synced and cued; a pad plays one
short file, once or in a loop, and belongs to the studio as a whole. PhairDJ
has four pads, and they are mixed into the master bus before the peak
limiter.

**Sampler kit** — the four pads of the performance sampler as the user left
them: the file of every pad, its gain, its loop and its choke.
*Synonyms:* sampler state, pad set.
*Distinction:* the kit is the *persistence* of the performance sampler — the
file `sampler_kit.json` in the configuration directory of the user. It holds
no audio of its own: the files it names belong to the user and are never
copied, moved or rewritten by PhairDJ.

**Choke group** — the group of pads of the performance sampler that take
the sample away from each other: a pad that chokes stops the other choking
pads before it is triggered.
*Synonyms:* choke, exclusive group, cut group.
*Distinction:* the choke group lives in the *studio*, not in the engine: the
engine knows pads and nothing else. Two pads choke each other only when
both of them have the choke switched on.

**Phrase** — a musical section of a track: intro, verse, build-up, drop,
breakdown, outro.
*Synonyms:* song section, structural segment.
*Distinction:* a phrase is a *musical* unit of several bars. A **beat** is one
quarter note. A **bar** is a group of beats. Phrase analysis is what makes an
automatic transition possible; a beatgrid alone is not enough.

**Loop** — a section of audio that repeats.
*Synonyms:* beat loop, repeat, hot loop.
*Distinction:* the loop is defined by an in-point and an out-point in the
timeline; a **macro** is a recorded sequence of control moves. A loop repeats
audio, a macro repeats gestures.

**Slip mode** — the mode in which a loop keeps running under the playhead
while the deck plays freely over it; the playhead returns to the loop as
soon as the loop is released.
*Synonyms:* slip, slip loop.
*Distinction:* slip mode is not a pause and not a mute. The audio keeps
playing; only the relation between the playhead and the loop changes. A
**loop** that is switched off in slip mode does not stop the audio either.

**Ghost playhead** — the second playhead that shows where the deck will
return to when the slip mode is released.
*Synonyms:* hidden playhead, shadow playhead, slip marker.
*Distinction:* the ghost playhead is the position of the *loop*, the normal
playhead is the position of the *audio*. The ghost playhead is hidden while
the slip mode is off.

**Beat-roll** — a temporary loop of a fraction of a beat that runs while
its pad is held; the deck returns to the position it had when the pad is
released.
*Synonyms:* beat-roll loop, fractional loop.
*Distinction:* a **beat jump** moves the deck by a whole number of beats, a
beat-roll plays a fraction of a beat over the current position. A beat-roll
is therefore a performance effect and not a way to navigate a track.

**Auto-gain** — the function that moves the trim of a deck so that a
measured track reaches the configured target loudness.
*Synonyms:* gain matching, level matching, auto trim.
*Distinction:* the auto gain uses the loudness measured from the track
itself; a **trim** moved by hand is the same control under the hand of the
user. A track that was never measured keeps its trim.

**LUFS** — the unit of the integrated loudness of a programme, defined by
ITU-R BS.1770-4; the target of the club preset is −14 LUFS.
*Synonyms:* loudness units, LU.
*Distinction:* LUFS measures the perceived loudness of the programme, dBFS
measures the level of the samples. The **true peak** is a third value: the
highest inter-sample peak of the signal.

**Master mix recording** — the file that carries the master output of the
studio, the signal behind the peak limiter, from the moment the user
presses REC until the user stops it.
*Synonyms:* mix recording, set recording, REC.
*Distinction:* the master mix recording is the *output* of the whole studio —
both decks, the mixer, the master gain and the effects. It is not the
**transition macro** (MACRO-001), which records the *control movements* of
the user and replays them on a deck.

**Recording of the user** — the WAV file of a master mix recording, written
into the recordings folder of the user and named after the moment of the
recording (`PhairDJ-Mix-YYYYMMDD-HHMMSS.wav`).
*Synonyms:* mix file, recording file.
*Distinction:* the file belongs to the user: the application writes it once
and never changes it again. The name carries the moment in UTC, so the
recordings of a set sort chronologically on every machine.

**Crossfader** — the horizontal fader that blends the output of the two decks
into the master.
*Synonyms:* mixing fader, channel fader (when talking about the mixing curve).
*Distinction:* the crossfader blends the two **decks**; a **channel fader** (the
vertical fader of a deck) controls the level of one deck. The crossfader curve
defines how the two channels interact across its travel.

**Pitch** — the playback rate of a deck, expressed as a percentage deviation
from the recorded tempo.
*Synonyms:* pitch fader, tempo fader, speed.
*Distinction:* pitch changes speed *and* key, unless key lock is active. The
pitch fader also defines the maximum range (±8 % by default in the shipped
settings).

**EQ (equaliser)** — the per-deck tone control with separate low, mid and
high bands.
*Synonyms:* three-band EQ, tone control.
*Distinction:* the EQ shapes the frequency content of a deck. A **filter**
sweeps one band out; a **stem fader** controls a separated stem of the same
deck.

**Filter** — a swept band of the spectrum, usually high-pass or low-pass, used
for build-ups and transitions.
*Synonyms:* sweep, filter knob.
*Distinction:* the filter removes a range rather than balancing fixed bands.
In a stem workflow the filter can also be applied to a single stem.

**Stem** — one separated component of a track: vocals, drums, bass, other.
*Synonyms:* stem layer, separated channel.
*Distinction:* a stem is *separated material* (a file, a fader group), not a
channel of the mixer and not a mixer bus.

**Transient** — the short attack of a sound: a kick, a snare, a hi-hat.
*Synonyms:* attack, percussive event.
*Distinction:* transients carry the rhythmic grid. Transient detection is
used for beat detection and for phase alignment; it is not the same as
loudness (RMS) or spectral content.

**Warp / stretch** — changing the duration of audio without changing its
pitch, and the opposite, changing the pitch without changing the duration.
*Synonyms:* time-stretch, pitch-shift, tempo sync algorithm.
*Distinction:* *warp* is the general term for a time-scale modification.
*Stretch* is the time-stretch part of it. A pitch-shifting algorithm that
keeps the duration is a resampler. PhairDJ needs time-stretching when a deck
plays at a different tempo than the recorded one.

**Sample-accurate** — an event is placed at an exact sample position, not at
a rounded buffer or millisecond position.
*Synonyms:* sample-exact, bit-exact timing.
*Distinction:* millisecond-accurate is enough for a visible waveform marker.
Sample-accurate is required for a loop that must not click, for a hot cue
that must land on the transient, and for beat-locked macro replay.

**Transition** — the audible move from one track to the next.
*Synonyms:* mix, DJ transition.
*Distinction:* a transition is a musical act. A **macro** is the recording or
the automation of the gestures that produce it.

**Master deck / slave deck** — the deck that defines the tempo and phase, and
the deck that follows it.
*Synonyms:* reference deck, follower.
*Distinction:* the roles are a runtime relation between the two decks, not a
fixed property of deck A or deck B.

**Macro** — a recorded, editable and replayable sequence of control moves,
anchored on the beat grid so that it can be repeated exactly or adapted.
*Synonyms:* transition macro, automation, supermacro.
*Distinction:* a macro is data in the macro store, replayed by the engine. A
**preset** is a starting configuration of the application. A macro is not a
playlist and not a script.

**Mashup** — the combination of elements of two tracks, for example the vocals
of one track over the instrumental of another.
*Synonyms:* blend, stem mashup.
*Distinction:* a mashup is a musical arrangement; the *stem* feature of the
application is the technical means to build one.

**Drop** — the high-energy section of a track, often the natural target of a
transition.
*Synonyms:* climax, main section.
*Distinction:* "drop" is a phrase-level position, and it is a musical role,
not a technical trigger.

**Scratch** — moving the audio back and forth by hand for a percussive
effect.
*Synonyms:* scratch gesture, vinyl effect.
*Distinction:* scratching needs a jog control with sub-frame timing. Phrase
and beat analysis are not involved.

**CUE / headphone monitor** — the signal the DJ hears in the headphones, used
to prepare the next track.
*Synonyms:* cue mix, preview, headphone output.
*Distinction:* the cue channel is a separate output path from the master
output; it can have its own level and its own device.

**Focused deck** — the deck of the studio that the DJ works with; it is the
deck the next action belongs to.
*Synonyms:* active deck, selected deck, focused channel.
*Distinction:* the focus is a property of the *session* and not a setting of
the user: it starts on deck A and follows the DJ during the set. The focused
deck is not the deck that plays — both decks play at the same time. The focus
moves with the `Tab` key and with the `FocusDeckToggle` target of a MIDI
controller, and it decides where the button of the library loads a track. A
place that names a deck the studio does not have is refused, so a wrong
message cannot move the focus onto a deck that is not there.

---

## 2. Audio and software engineering

**Audio callback** — the function the operating system calls repeatedly to
fill the output buffer.
*Synonyms:* render callback, device callback.
*Distinction:* it runs on the realtime thread. It must not allocate, take a
lock, or perform a system call.

**Round-trip latency** — the time between an input action and the moment the
result is audible.
*Synonyms:* input-to-output latency, control latency.
*Distinction:* **output latency** is engine → speaker. Round-trip latency is
controller → speaker and is always the larger number.

**Realtime-safe** — code that can run inside the audio callback without
allocation, blocking or unbounded work.
*Synonyms:* lock-free, wait-free, allocation-free.
*Distinction:* lock-free and wait-free are different guarantees. For a DJ
engine, allocation-free in the callback is the requirement.

**Ring buffer / SPSC** — a fixed-size FIFO used to hand data between the
realtime thread and the worker threads without locking.
*Synonyms:* circular buffer, lock-free queue.
*Distinction:* SPSC means single-producer/single-consumer. The audio path
uses it to move control events into the engine and samples out of it.

**Capture of the master mix** — the path from the master bus of the engine
into the WAV file of a recording: the audio callback copies the frames
into a ring buffer, a writer thread writes them into the file.
*Synonyms:* recorder, capture path.
*Distinction:* the capture is *lock-free*: the realtime thread never waits
for the writer. Frames the writer could not keep up with are **dropped
frames**, and the studio says so when a recording ends.

**PCM** — uncompressed, quantised audio samples.
*Synonyms:* raw audio, linear PCM.
*Distinction:* PCM is the working format inside the engine. The library and
the stem cache store compressed formats (FLAC) to save space.

**FLAC** — a lossless compressed audio container.
*Synonyms:* lossless container.
*Distinction:* the stem cache uses FLAC because it is lossless and much
smaller than PCM. It is not a streaming format and not a lossy codec.

**Sample rate** — the number of samples per second of audio.
*Synonyms:* sampling frequency.
*Distinction:* the shipped default is 44 100 Hz. The rate is a property of
the *device*, not of the file.

**Buffer size** — the number of frames the engine processes per callback.
*Synonyms:* callback size, period size.
*Distinction:* a smaller buffer means lower latency and more CPU load. It is
the main lever for the latency budget.

**Time-stretch algorithm** — the method that changes the duration of audio
while preserving pitch.
*Synonyms:* tempo-sync algorithm, phase vocoder, WSOLA.
*Distinction:* a naive resampling changes pitch as well; a proper algorithm
does not. The choice defines the quality of a sync transition.

**Onset detection** — the detection of the start of a percussive event.
*Synonyms:* transient detection, note onset.
*Distinction:* onsets are the events; **beats** are the metrical interpretation
of the onsets. Onset detection is the raw material of beat tracking.

**Beat tracking** — the estimation of the beat grid of a track.
*Synonyms:* tempo estimation, beat detection.
*Distinction:* beat tracking produces the grid; **phrase detection**
produces the sections. PhairDJ needs both: the grid for timing, the phrases
for musical decisions.

**MLX** — the machine-learning framework of Apple for Apple Silicon.
*Synonyms:* Apple's ML framework.
*Distinction:* MLX is the macOS/Apple-Silicon acceleration path of the stem
separation. It is not used on Linux.

**ONNX Runtime** — the portable inference runtime used for the model
execution on platforms without MLX.
*Synonyms:* ORT.
*Distinction:* ONNX Runtime runs the *same model file* that MLX accelerates on
Apple Silicon. The model format is ONNX; the runtime is a choice.

**HTDemucs** — the source-separation model that produces the four stems
(vocals, drums, bass, other).
*Synonyms:* Demucs model.
*Distinction:* the model is the *recipe*. The **backend** (MLX or ONNX
Runtime) is the *runner*. The model is not shipped with the application; it is
downloaded separately.

**MIDI** — the protocol for musical controller messages.
*Synonyms:* Musical Instrument Digital Interface.
*Distinction:* MIDI carries *events* (note, control change), never audio.

**MIDI learn** — the interactive assignment of a hardware control to a
parameter of the application.
*Synonyms:* MIDI mapping.
*Distinction:* **MIDI learn** is the assignment action; the resulting binding
is a **mapping** and lives in the keymap.

**Keymap** — the table that binds keys and controller controls to application
actions.
*Synonyms:* mapping table, shortcut map, binding table.
*Distinction:* the keymap is a user-visible artefact with an editable copy in
the user settings; the *intent strings* it contains are the stable names of
the actions.

**CLAP** — the plugin standard hosted by PhairDJ.
*Synonyms:* Clever Audio Plug-in API.
*Distinction:* CLAP is a plugin *format*. The **plugin host** is the part of
PhairDJ that loads it, and a plugin loaded from the user's disk is
third-party code.

**JavaScript sandbox** — the isolated runtime in which user scripts run.
*Synonyms:* scripting host.
*Distinction:* the sandbox is the isolation mechanism. A script is what runs
inside it. Both are untrusted input.

**MCP (Model Context Protocol)** — the protocol through which an external AI
agent can call tools of the application.
*Synonyms:* agent bridge, tool bridge.
*Distinction:* MCP is the *interface to the outside world*. It is the one
place where a remote party can ask the application to act, and therefore it
is a security boundary.

**LRC** — the text format of time-stamped lyrics, one line per phrase,
with a timestamp of the form \`[mm:ss.xx]\` in front of it.
*Synonyms:* LRC file, synced lyrics.
*Distinction:* LRC gives the text and its time, but not the word-level timing.
The word-level alignment comes from the local speech recognition, and is a
different, finer result.

**Whisper** — the local speech recognition model used to align the words of a
lyric to the vocal stem.
*Synonyms:* ASR, speech-to-text.
*Distinction:* the recognition produces text with timestamps; the alignment
turns that into the timed lines of the lyrics view.

**FFI (Foreign Function Interface)** — the mechanism that lets Rust call the
native C++ engine.
*Synonyms:* native bridge.
*Distinction:* the FFI declarations live in `engines/phairdj-audio/src/ffi.rs`
and mirror the C header. Everything above them is safe Rust.

**Realtime path** — the code that executes inside the audio callback.
*Synonyms:* realtime thread code, hot path.
*Distinction:* the realtime path is strictly bounded — no allocation, no locks,
no blocking system calls. The rest of the engine may use all of them; this
part may not.

**crate** — a compilation unit in the Rust workspace.
*Synonyms:* package, library.
*Distinction:* a crate is a technical unit. A **layer** (`core`, `engines`,
…) is an architectural unit that contains crates.

**workspace layer** — one of the five top-level directories that define the
dependency direction of the repository.
*Synonyms:* tier, topology.
*Distinction:* the layers are `core`, `formats`, `engines`, `platform`,
`apps`. A crate in a layer may only depend on the layers below it.

---

## 3. Project terms

**Deck** — one of the two playback units of the application.
*Synonyms:* player, channel.
*Distinction:* a deck is addressed as A or B and is the unit that loads a
track, holds a tempo, and owns a fader, a pitch fader, and an EQ. The word
"channel" is reserved for the mixer output of a deck.

**Analysis state** — the state of the background analysis of a track in the
library: pending, running, or complete.
*Synonyms:* analysis status, analysis gate.
*Distinction:* the analysis state says whether the *data* (BPM, beat grid,
phrases, stems) is available. It is not the same as the **stems state**,
which describes only the separation.

**Stems state** — the state of the stem separation of a track: absent,
pending, running, or ready.
*Synonyms:* separation state.
*Distinction:* the stems state is one part of the analysis state; a track can
be fully analysed and still have no stems.

**Gate** — a check that must pass before work may continue: a CI job, a
structural check, a review, or a measurement.
*Synonyms:* checkpoint, blocker.
*Distinction:* a gate is a *condition*, not a document. Its result is
evidence. The acceptance gates are listed in `QUALITY.md`, section 12.

**Milestone** — a dated, scoped unit of delivery with its own acceptance
record.
*Synonyms:* release candidate, stage.
*Distinction:* a milestone has an entry condition, a scope, an acceptance
record in `docs/acceptance/`, and an exit condition. A **task** inside a
milestone has neither.

**Analysis** — the background work that derives data from a track: tempo and
beat grid, phrases, and (separately) stem separation.
*Synonyms:* background processing.
*Distinction:* analysis happens on import or on demand, outside the audio
path, and must never interrupt playback.

**Library** — the local collection of tracks, stored in a SQLite database in
the user data directory.
*Synonyms:* collection, music library.
*Distinction:* the library is the index; the audio files stay where the user
keeps them. PhairDJ never copies the music.

**Manual crate** — a named, ordered collection of tracks that the user fills
by hand; the order of the tracks is the order the user gave them.
*Synonyms:* user crate, playlist crate.
*Distinction:* a manual crate holds the tracks the user put into it. It is
not a **smart crate**, whose members follow the content of the library.

**Smart crate** — a saved filter that the library evaluates; its members
are the tracks that fit the filter at the moment it is evaluated.
*Synonyms:* saved query, dynamic crate.
*Distinction:* a smart crate stores the *rule*, not the tracks. Its members
change with the content of the library; the members of a **manual crate**
only change when the user changes them.

**Import** — the scan that adds tracks of a folder to the library and starts
the analysis.
*Synonyms:* scan, indexing.
*Distinction:* import is a *read* operation with a written index entry. It
never moves or modifies the user's audio files.

**Stem cache** — the local directory that holds the separated stems of a
track.
*Synonyms:* stem store.
*Distinction:* the cache is derived data and may be deleted at any time; the
original track is never modified.

**Macro store** — the local persistence of recorded macros.
*Synonyms:* macro library.
*Distinction:* the macro store holds user-created automation. It is precious
user data: it is backed up and it is never overwritten silently.

**Preset** — the default behaviour that a normal user gets without
configuring anything.
*Synonyms:* default configuration.
*Distinction:* a preset is part of the product; a **setting** is what the user
changes; an **optional** capability is available but not prominent.

**Change Request (CR)** — the record of a material change to a requirement, a
milestone scope, or an acceptance criterion.
*Synonyms:* change record, product decision.
*Distinction:* a CR changes the *rules*. An **ADR** changes the
*architecture*. Both live under `docs/`.

**ADR (Architecture Decision Record)** — the record of a structural decision
and its reasons.
*Synonyms:* architecture note, decision log.
*Distinction:* an ADR explains *how* the project is built; a CR explains
*what* the project does.

**Acceptance record** — the evidence document of a feature or a milestone.
*Synonyms:* acceptance package, test report.
*Distinction:* the acceptance record collects the evidence; `QUALITY.md`
defines what the evidence must show.

**Hard maximum (CODE-001)** — 900 lines per hand-written source file, with a
target of 600.
*Synonyms:* file length limit.
*Distinction:* the target is what an agent aims for; the hard maximum is the
value at which the structural gate reports a failure.
---

## 4. Requirement and acceptance vocabulary

These terms are defined by the requirement baseline (`REQUIREMENTS.md`) and
are repeated here so that the vocabulary of the project lives in one place.

**Baseline** — a frozen, versioned set of requirements.
*Synonyms:* specification baseline, requirement baseline.
*Distinction:* a baseline is frozen. A change to it is a new baseline with a
change request, not an edit of the old one.

**Requirement identifier** — the stable identifier of a requirement, for
example `AUDIO-005`; it is the anchor that an acceptance record, a test and
a change request all refer to.
*Synonyms:* requirement ID, requirement number.
*Distinction:* the identifier is stable for the lifetime of a requirement. A
number that disappears from the requirement list is retired, not reused.

**Acceptance record** — a signed-off file under `docs/acceptance/` that proves
the acceptance criteria of the named requirements are met.
*Synonyms:* acceptance package, acceptance evidence.
*Distinction:* the record holds the evidence; the *acceptance protocol* in
`docs/acceptance/README.md` holds the form and the rules. A record is written
after the verification, never before.

**Preset** — a behaviour that is enabled and expected by every user.
*Synonyms:* default behaviour, out-of-the-box behaviour.
*Distinction:* a preset is what the user gets without configuring anything.
An **optional** capability is available but not enabled by default, and a
**later** capability is deliberately deferred beyond the current baseline.

**Core workflow** — import, playback, mixing, analysis, macro replay, and
library management.
*Synonyms:* the main workflow.
*Distinction:* the core workflow is the part of the product that must work
before a release; everything else is an extension of it.

**Track** — an audio file known to the library, identified by a UUID.
*Synonyms:* song, item.
*Distinction:* the track is the entry in the library index. The file itself
stays where the user keeps it; the track is the pointer, the metadata, and
the analysis state.

