# IPC Commands and Events Specification

## Purpose

Defines the IPC contract between the React frontend and the Rust backend:
the Tauri commands invoked via `invoke("command_name", args)` (registered in
`src-tauri/src/lib.rs`, implemented in `src-tauri/src/commands/mod.rs`) and the
Tauri events the backend emits to the frontend via `listen("event_name", handler)`.
This covers command signatures, typed error format, shared data types, and event
payloads as currently implemented. The backend-to-Python protocol is specified
separately in `ttsd-protocol`.
## Requirements
### Requirement: Command Error Format

All fallible Tauri commands SHALL return errors as a typed JSON object
(`CommandError` in `src-tauri/src/commands/mod.rs`, serialized with
`#[serde(tag = "type", rename_all = "snake_case")]`), causing the frontend
`invoke()` promise to reject with that object.

```typescript
interface CommandError {
  type: "not_found" | "storage_error" | "synthesis_error"
      | "playback_error" | "config_error" | "internal";
  message: string; // human-readable detail (Russian for user-visible cases)
}
```

#### Scenario: Command failure rejects with typed error
- GIVEN a command such as `get_entry` with a malformed `id`
- WHEN the command handler returns an error
- THEN the `invoke()` promise rejects with `{ "type": "not_found", "message": "..." }`

#### Scenario: Storage error mapping
- GIVEN a storage failure where the entry does not exist
- WHEN any command surfaces that `StorageError::NotFound`
- THEN the error is serialized with `type: "not_found"` and the entry id in the message; all other storage failures serialize as `type: "storage_error"`

### Requirement: Shared IPC Types

Commands and events SHALL exchange `TextEntry`, `WordTimestamp`, and `UIConfig`
using the exact JSON field names of the storage schema
(`src-tauri/src/storage/schema.rs`), serialized as follows:

```typescript
type EntryId = string; // UUID, lowercase hyphenated

type EntryStatus =
  | "pending" | "processing" | "ready" | "playing" | "error"; // lowercase

type TextFormat = "plain" | "markdown" | "html"; // lowercase

type DisplayMode = "rendered" | "plain"; // lowercase

interface TextEntry {
  id: EntryId;
  original_text: string;
  normalized_text: string | null;
  status: EntryStatus;
  format: TextFormat | null;         // immutable source format; null = not recorded (derived at render)
  display_mode: DisplayMode | null;  // viewer display choice; null = default view of the source format (verbatim for a plain source)
  html_source: string | null;        // sanitized HTML for rendering; HTML-ingested entries only
  created_at: string;              // naive datetime, e.g. "2026-02-15T11:46:51.504055"
  audio_path: string | null;       // filename relative to the cache audio dir
  timestamps_path: string | null;
  duration_sec: number | null;
  audio_generated_at: string | null;
  was_regenerated: boolean;
  error_message: string | null;
}

interface WordTimestamp {
  word: string;
  start: number;                   // seconds
  end: number;
  original_pos: [number, number];  // [start, end] char offsets in original_text
}

interface UIConfig {
  speaker: string;                 // Silero speaker, default "aidar"
  sample_rate: number;             // default 24000 (the native engine's own default)
  speech_rate: number;             // playback speed multiplier, default 1.0
  notify_on_ready: boolean;
  notify_on_error: boolean;
  text_format: string;             // "plain" | "markdown" | "html"
  max_cache_size_mb: number;       // default 500
  code_block_mode: string;         // "brief" (default) | "read"
  english_reading: string;         // "auto" (default) | "native" | "narrated"
  reading_width: string;           // "narrow" (default) | "wide"
  reading_scale: number;           // percent, default 100, clamped 80–200
  theme: string;                   // "light" | "dark" | "auto"
  window_geometry: [number, number, number, number] | null;
  preview_dialog_enabled: boolean;
  hide_to_tray_on_close: boolean;  // default false: closing the window quits
  engine: string;                  // "piper" | "silero" | "silero_native" | "teratts" (default) | "gigaedge"
  piper_voice: string;             // default "ruslan"
  teratts_voice: string;           // default "ru_m5"
  gigaedge_voice: string;         // default "voice_2"
  language: string;                // "ru" (default) | "en"
}
```

#### Scenario: TextEntry round-trips through get_entries
- GIVEN an entry persisted in storage with `format`, `display_mode` and `html_source` set
- WHEN the frontend calls `invoke("get_entries")`
- THEN each entry serializes with the field names above, `status`, `format` and `display_mode` as lowercase strings or null, and `html_source` as a string or null

#### Scenario: UIConfig defaults include engine fields
- GIVEN a fresh installation with no `config.json`
- WHEN the frontend calls `invoke("get_config")`
- THEN the response contains `engine: "teratts"`, `piper_voice: "ruslan"`, `teratts_voice: "ru_m5"` and `gigaedge_voice: "voice_2"` alongside the legacy fields

#### Scenario: UIConfig defaults use brief code block mode
- GIVEN a fresh installation with no `config.json`
- WHEN the frontend calls `invoke("get_config")`
- THEN the response contains `code_block_mode: "brief"` and no `read_operators` key

#### Scenario: UIConfig defaults include auto English reading

- GIVEN a fresh installation with no `config.json`, or an existing
  `config.json` written before `english_reading` existed
- WHEN the frontend calls `invoke("get_config")`
- THEN the response contains `english_reading: "auto"`, and the value is
  canonicalized to `"auto"` when `config.json` holds anything else

#### Scenario: UIConfig defaults keep tray-on-close off

- GIVEN a fresh installation with no `config.json`, or an existing
  `config.json` written before `hide_to_tray_on_close` existed
- WHEN the frontend calls `invoke("get_config")`
- THEN the response contains `hide_to_tray_on_close: false`

#### Scenario: UIConfig defaults include reading typography

- GIVEN a fresh installation with no `config.json`, or an existing
  `config.json` written before the reading controls existed
- WHEN the frontend calls `invoke("get_config")`
- THEN the response contains `reading_width: "narrow"` and `reading_scale: 100`,
  with out-of-range persisted values already canonicalized

#### Scenario: Legacy player_hotkeys key is ignored

- GIVEN a `config.json` written before `player_hotkeys` was removed
- WHEN the frontend calls `invoke("get_config")`
- THEN the response has no `player_hotkeys` key and the rest of the config is
  returned normally
- AND the next config save drops the key from the file

### Requirement: Frontend Parameter Casing

The frontend SHALL pass invoke arguments in camelCase (Tauri 2 converts them to
the Rust snake_case parameter names automatically), e.g.
`invoke("seek_to", { positionSec: 2.0 })`.

#### Scenario: camelCase argument reaches snake_case handler
- GIVEN the `seek_to` command declared with parameter `position_sec`
- WHEN the frontend invokes it with `{ positionSec: 2.0 }`
- THEN the Rust handler receives `position_sec = 2.0`

### Requirement: Text Ingestion Commands

The system SHALL provide `add_text_entry` and `add_clipboard_entry` to create a
queue entry and start background synthesis immediately.

`add_text_entry(text, play_when_ready)` is the preferred frontend path (the
frontend reads the clipboard itself via `tauri-plugin-clipboard-manager`).
It SHALL additionally accept optional `format` and `html_source` parameters.
`format` is the immutable source format recorded at ingestion: callers that
already know it — the preview dialog's effective format, the import route,
and the content detection on the dialog-less Add paths — SHALL pass it. When
`html_source` is present, `format` SHALL be `"html"`, `text` is the extracted
plain text and `html_source` carries the sanitized markup for rendering.
When omitted, the entry is persisted with `format: null` and the viewer
derives the source from the content at render time; this is the shape of the
tray path and of entries created by older builds.
`add_clipboard_entry(play_when_ready)` reads the system clipboard in Rust via
`arboard` on a blocking thread and exists for the system tray menu, where no
webview clipboard API is available; it SHALL NOT set `format` and SHALL leave
the entry unclassified (`format: null`). Both share one implementation
(`ingest_text`):
blank/whitespace-only text is rejected with `internal`; no length-based
rejection applies — input of any length is accepted regardless of the active
TTS engine (each engine bounds its own inference by chunking); the entry is
persisted with status `pending`; `entry_updated` is emitted; synthesis runs in a
background task; the command returns the new `EntryId` without waiting for
synthesis.

#### Scenario: add_text_entry creates entry and starts synthesis
- GIVEN the model is loaded
- WHEN the frontend invokes `add_text_entry` with non-blank text
- THEN the promise resolves with the new `EntryId`, an `entry_updated` event with `status: "pending"` is emitted, and background synthesis advances the entry through `processing` to `ready` (each step emitting `entry_updated`)

#### Scenario: add_text_entry with HTML parameters
- GIVEN the model is loaded
- WHEN the frontend invokes `add_text_entry` with extracted text, `format: "html"`, and a sanitized `html_source`
- THEN the entry is persisted with `format: "html"` and the given `html_source`, and synthesis normalizes the extracted text

#### Scenario: add_text_entry with a detected source format
- GIVEN the preview dialog is disabled and the frontend classified the clipboard text as `markdown`
- WHEN the frontend invokes `add_text_entry` with that text and `format: "markdown"`
- THEN the entry is persisted with `format: "markdown"` and a null `html_source`, and the viewer derives its views from that source format

#### Scenario: Format omitted stays unclassified
- GIVEN the system tray triggered `add_clipboard_entry`
- WHEN the entry is persisted
- THEN it carries `format: null`, `html_source: null`, and `display_mode: null`, and the viewer derives the source from the text at render time

#### Scenario: blank text is rejected
- GIVEN any engine state
- WHEN `add_text_entry` is invoked with whitespace-only text
- THEN the command fails with `type: "internal"` and no entry is persisted

#### Scenario: oversized text is rejected before normalization when Piper is active
- GIVEN the active TTS engine is Piper
- WHEN `add_text_entry` or `add_clipboard_entry` is invoked with text longer than 100 000 codepoints
- THEN no length-based rejection happens: the entry is created and synthesized exactly as with shorter text (Piper synthesizes in bounded chunks; the former rejection is removed by this change)

#### Scenario: oversized text is accepted when Silero is active
- GIVEN the active TTS engine is Silero
- WHEN `add_text_entry` or `add_clipboard_entry` is invoked with text longer than 100 000 codepoints
- THEN the entry is created and synthesized exactly as with shorter text

#### Scenario: add_clipboard_entry reads the system clipboard
- GIVEN the tray menu triggered a read-now action
- WHEN `add_clipboard_entry` is invoked and the clipboard contains text
- THEN the entry is created from that text exactly as with `add_text_entry`, with `format: null`; if the clipboard is empty or unavailable the command fails with `type: "internal"`

#### Scenario: auto-play after synthesis
- GIVEN `add_text_entry` was invoked with `play_when_ready: true`
- WHEN background synthesis completes successfully
- THEN the backend loads the audio into the player and starts playback, emitting `playback_started`

### Requirement: Normalization Preview Command

The system SHALL provide `preview_normalize(text)` returning
`{ normalized: string, unreadable: null | UnreadableCharacter }` — the output of
the Rust normalization pipeline without persisting any entry or touching
storage. `unreadable` carries `{ engine, character, codepoint, char_index,
source_line, source_column, source_snippet }` when the active engine's text
readability probe names a character its frontend would drop; it is `null` when
the probe answers readable, when the probe answers unknown (the model is busy
or not loaded), or when the engine has no alphabet (Piper, the Python sidecar).
`source_line` and `source_column` are 1-based positions in the input text, found
by mapping the character's character index through the pipeline's character
mapping; `source_snippet` is the source line containing the position, cut to a
bounded window around the column so a very long line stays usable in an issue
URL. A pipeline task panic is reported as `type: "internal"`. No length-based
rejection applies: input of any length is normalized regardless of the active
TTS engine.

#### Scenario: preview returns normalized text without side effects

- GIVEN raw text containing English identifiers
- WHEN the frontend invokes `preview_normalize`
- THEN the response is `{ normalized: "<pipeline output>", unreadable: null }` and no new entry appears in `get_entries`

#### Scenario: oversized preview input is rejected when Piper is active

- GIVEN the active TTS engine is Piper
- WHEN the frontend invokes `preview_normalize` with text longer than 100 000 codepoints
- THEN the response is `{ normalized: "<pipeline output>", unreadable: null }` for the whole input (no length-based rejection; the former gate is removed by this change)

#### Scenario: oversized preview input is normalized when Silero is active

- GIVEN the active TTS engine is Silero
- WHEN the frontend invokes `preview_normalize` with text longer than 100 000 codepoints
- THEN the response is `{ normalized: "<pipeline output>", unreadable: null }` for the whole input

#### Scenario: preview reports an unreadable character

- GIVEN the active engine is warm and its alphabet lacks `|`
- WHEN the frontend invokes `preview_normalize` with a text containing `|`
- THEN the response's `unreadable` is `{ character: "|", codepoint: 124, source_line: <line>, source_column: <column>, ... }` and `normalized` still carries the full pipeline output

### Requirement: Entry Query Commands

The system SHALL provide `get_entries` returning all entries sorted by
`created_at` descending (newest first, empty array when none), and
`get_entry(id)` returning a single `TextEntry` or `null` when not found.

#### Scenario: get_entries ordering
- GIVEN three entries created at different times
- WHEN the frontend invokes `get_entries`
- THEN entries are returned newest-first

#### Scenario: get_entry miss returns null
- GIVEN no entry with the requested id
- WHEN the frontend invokes `get_entry`
- THEN the promise resolves with `null` (not an error)

#### Scenario: malformed id is an error
- GIVEN an id that is not a valid UUID
- WHEN `get_entry` is invoked
- THEN the command fails with `type: "not_found"`

### Requirement: Entry Deletion Commands

The system SHALL provide `delete_entry(id)` — removing the entry together with
its audio and timestamps files — and `delete_audio(id)` — removing only the
audio and timestamps files while keeping the entry, whose status is reset to
`pending`. If the deleted entry is currently playing, playback SHALL be stopped
first (emitting `playback_stopped`). After `delete_audio` the backend SHALL
emit `entry_updated` with the reset entry. A missing entry fails with
`not_found`.

#### Scenario: delete_entry stops playback of the playing entry
- GIVEN entry X is currently playing
- WHEN `delete_entry` is invoked for X
- THEN playback stops (`playback_stopped` emitted) and the entry plus its files are removed

#### Scenario: delete_audio resets the entry
- GIVEN an entry with status `ready`
- WHEN `delete_audio` is invoked
- THEN audio and timestamps files are deleted, status becomes `pending`, and `entry_updated` is emitted

### Requirement: Entry Regeneration Command

The system SHALL provide `regenerate_entry(id, play_when_ready)` which re-runs
background synthesis for the stored `original_text` with the current config
(speaker/voice, sample rate) while preserving the entry's existing audio and
timestamps until the fresh synthesis succeeds. The command SHALL set
`was_regenerated: true` and `error_message: null`, move the entry to
`pending` (from there the lifecycle runs `processing` → `ready` as for a new
entry), emit `entry_updated`, and start the background synthesis. Nothing
SHALL delete the current audio, timestamps or generation snapshot up front,
and the fresh audio SHALL be published atomically: engines write a staged
`<id>.next.wav`, the Opus encoder writes `<id>.opus.part` and renames it over
`<id>.opus` only after a complete encode, and the WAV fallback renames the
staged file over `<id>.wav`. A crash, a full disk, an aborted task or an
encode failure therefore leaves the entry's previous recording intact under
the name it references. The word timestamps SHALL be saved only after the
audio is published, so a failed publish cannot pair new timings with old
audio.

When the fresh synthesis succeeds the entry becomes `ready` with the new
audio, timestamps, `duration_sec` and generation snapshot, replacing the
previous artifacts in place. When it fails, the entry's previous recording
SHALL remain: an entry that still has a stored recording (`audio_path` set)
SHALL return to `ready` with `error_message` carrying the failure and a
`tts_error` event emitted for that failure — including failure classes other
than an engine error (`EmptyText`, `PipelinePanic`, `StoreFailed`), since a
restored `ready` entry otherwise looks indistinguishable from a successful
regeneration; an entry without a recording SHALL fail to
`error` as usual. When `play_when_ready` is `true` and regeneration succeeds,
the fresh audio SHALL start playing (the same autoplay rule as the initial
synthesis); when it is `false`, the regenerated audio is only cached. If the
entry is playing, playback SHALL be stopped first. Regeneration of an entry
with status `processing` SHALL be rejected with `synthesis_error` to avoid
racing the in-flight task.

#### Scenario: regenerate a ready entry

- GIVEN a `ready` entry and a changed `speaker` in the config
- WHEN `regenerate_entry` is invoked with `play_when_ready: false`
- THEN the entry keeps its audio and timestamps while the new synthesis runs,
  `entry_updated` is emitted with `was_regenerated: true`, and the fresh
  synthesis replaces the artifacts and advances the entry to `ready`

#### Scenario: failed regeneration keeps the previous audio

- GIVEN a `ready` entry with stored audio and an engine that rejects the text
- WHEN `regenerate_entry` is invoked
- THEN the audio and timestamps files are still on disk, the entry status is
  `ready` again, `error_message` carries the engine message, and a
  `tts_error` event is emitted

#### Scenario: failed first synthesis still errors

- GIVEN an entry that was never synthesized successfully (no stored recording)
- WHEN its synthesis fails
- THEN the entry status becomes `error`, since there is no previous audio to
  fall back to

#### Scenario: failed publish keeps the previous audio

- GIVEN a `ready` entry with a stored recording whose regeneration synthesized
  audio but could not publish it (encode rejected the WAV, full disk, an
  interrupted task)
- WHEN the task unwinds
- THEN the previous audio and timestamps are untouched, the entry returns to
  `ready` with `error_message`, and a `tts_error` event is emitted; a staged
  `<id>.next.wav` or `<id>.opus.part` left by the run is removed

#### Scenario: a WAV fallback recording is never overwritten in place

- GIVEN a `ready` entry whose stored recording is the WAV codec fallback
- WHEN its regeneration starts
- THEN the engine writes a staged WAV and the stored `<id>.wav` keeps its
  content until the fresh audio is renamed over it, so a failed or interrupted
  run leaves the previous recording intact

#### Scenario: failure before the TTS stage is reported

- GIVEN a `ready` entry with stored audio whose text normalizes to an empty
  string
- WHEN `regenerate_entry` runs
- THEN the entry returns to `ready` with its audio untouched, `error_message`
  carries the normalization failure, and a `tts_error` event is emitted

#### Scenario: a cancelled run's leftovers go with their timestamps

- GIVEN a regeneration that published a fresh `<id>.opus` and rewrote
  `<id>.timestamps.json` while the entry had already been cancelled and restored
  to its previous `<id>.wav`
- WHEN the late result is discarded
- THEN the fresh audio and the timestamps it wrote are both removed, so the
  restored recording never plays with word timings from another take

#### Scenario: publishing retires the recording it replaced

- GIVEN a `ready` entry whose stored recording is the WAV fallback
- WHEN a regeneration succeeds and publishes Opus
- THEN the entry points at the new `<id>.opus` and the now-unreferenced
  `<id>.wav` is removed (best-effort, so a failure to remove it is only logged)

#### Scenario: regenerate with play-when-ready autoplays

- GIVEN a `ready` entry
- WHEN `regenerate_entry` is invoked with `play_when_ready: true`
- THEN after the fresh audio reaches `ready` it starts playing without
  further user action

#### Scenario: regenerate during synthesis is rejected

- GIVEN an entry with status `processing`
- WHEN `regenerate_entry` is invoked
- THEN the command fails with `type: "synthesis_error"` and the in-flight
  synthesis continues

#### Scenario: regenerate a cancelled entry

- GIVEN a `cancelled` entry
- WHEN `regenerate_entry` is invoked
- THEN synthesis restarts from `pending` and the entry reaches `ready` with
  fresh audio

### Requirement: Synthesis Cancellation Command

The system SHALL provide `cancel_synthesis(id)` which actually stops the
entry's synthesis work and sets the entry status to `cancelled`, emitting
`entry_updated` — except when the entry still holds a playable recording from
before a regeneration, in which case the status SHALL return to `ready`: the
recording was never removed, and `cancelled` is terminal for playback, so it
would orphan the entry's audio. Cancellation SHALL abort the entry's spawned
synthesis task via a per-entry abort registry. If the cancelled entry had
already entered the TTS stage, the system SHALL additionally terminate the
active engine's in-flight work — the ttsd subprocess for the Silero sidecar,
the synthesis cancellation flag for the in-process engines — so nothing keeps
synthesizing a cancelled request; recovery then follows the ttsd-protocol
auto-restart procedure, and requests belonging to other entries are retried
transparently. If the active engine was switched while the cancelled entry's
synthesis was in flight, cancellation SHALL also terminate the previous
engine's in-flight work — the engine that is actually running the entry's
request — so the orphaned process does not keep consuming CPU. A late
completion or failure belonging to a cancelled entry SHALL be discarded: the
entry MUST NOT flip to `ready` or `error`, any audio/timestamp files written
by the late completion SHALL be removed unless the entry still references that
file (regeneration keeps the canonical per-entry file names, so a restored
recording and a late result can share a name), no further `entry_updated` for
that completion is emitted, and no autoplay starts. A missing entry fails with
`not_found`. Cancelling a `pending` entry SHALL succeed (the entry is queued or
idle; a just-added entry may already have its synthesis task registered while
still in `pending`, and cancellation must abort it). An entry whose status is
`ready`, `playing`, `error`, or `cancelled` SHALL be rejected with
`synthesis_error` without changing its status or touching the synthesis
registries. A `cancelled` entry can return to the pipeline only through
`regenerate_entry`, which restarts synthesis from scratch.

#### Scenario: cancel a queued synthesis

- GIVEN a newly added entry with status `processing` whose request has not yet
  reached ttsd
- WHEN `cancel_synthesis` is invoked
- THEN the synthesis task is aborted, the entry status becomes `cancelled`,
  `entry_updated` is emitted, and the ttsd subprocess keeps running (no
  restart)

#### Scenario: cancel an in-flight synthesis

- GIVEN an entry with status `processing` whose request is being synthesized
  by ttsd
- WHEN `cancel_synthesis` is invoked
- THEN the synthesis task is aborted, the ttsd subprocess is terminated, the
  supervisor restarts it per the auto-restart procedure, and the entry
  status becomes `cancelled`

#### Scenario: cancel an in-flight synthesis on an in-process engine

- GIVEN an entry with status `processing` whose request is being synthesized
  by the in-process Piper engine
- WHEN `cancel_synthesis` is invoked
- THEN the chunked synthesis loop stops before the next chunk, any partial
  audio at the output path is removed, and the entry status becomes
  `cancelled`

#### Scenario: cancel after an engine switch

- GIVEN an entry with status `processing` whose request is being synthesized
  by ttsd on the Silero engine
- WHEN the active engine is switched to Piper and `cancel_synthesis` is then
  invoked for that entry
- THEN the synthesis task is aborted, the entry status becomes `cancelled`,
  and the swapped-out Silero engine's ttsd subprocess is terminated

#### Scenario: cancel a regeneration restores the previous audio

- GIVEN a `ready` entry with stored audio whose regeneration is in flight
- WHEN `cancel_synthesis` is invoked
- THEN the synthesis task is aborted, the audio and timestamps files are
  untouched, and the entry status returns to `ready`

#### Scenario: late completion is discarded

- GIVEN an entry that was cancelled while its request was in flight
- WHEN the orphaned request completes
- THEN the entry remains `cancelled` (or `ready` with its previous audio when
  it was a cancelled regeneration), files the entry still references are
  kept, files it does not reference are removed, no further `entry_updated` is
  emitted for the late completion, and no autoplay starts

#### Scenario: cancel a missing entry

- GIVEN no entry with the given id
- WHEN `cancel_synthesis` is invoked
- THEN the command fails with `not_found`

#### Scenario: cancel an idle entry

- GIVEN an entry with status `pending` and no synthesis in flight
- WHEN `cancel_synthesis` is invoked
- THEN the command succeeds, the entry becomes `cancelled`, and
  `entry_updated` is emitted

#### Scenario: cancel a terminal entry

- GIVEN an entry with status `ready`, `playing`, `error`, or `cancelled`
- WHEN `cancel_synthesis` is invoked
- THEN the command fails with `synthesis_error`, the entry status is left
  unchanged, and no `entry_updated` is emitted

### Requirement: Playback Control Commands

The system SHALL provide `play_entry(id)`, `pause_playback()`, `resume_playback()`,
`stop_playback()`, and `seek_to(position_sec)` driving the mpv-backed player.

`play_entry` SHALL fail with `not_found` for a missing entry, with
`playback_error` when the entry status is not `ready`, and with `playback_error`
when the audio file is missing. `seek_to` forwards an absolute seek (seconds)
to mpv and immediately emits a `playback_position` event with the target.
Player failures surface as `playback_error`.

#### Scenario: play a ready entry
- GIVEN an entry with status `ready` and an existing audio file
- WHEN `play_entry` is invoked
- THEN playback starts and `playback_started` is emitted with the entry id and cached duration

#### Scenario: play a non-ready entry is rejected
- GIVEN an entry with status `pending`
- WHEN `play_entry` is invoked
- THEN the command fails with `type: "playback_error"`

#### Scenario: seek emits immediate position sync
- GIVEN an entry is playing
- WHEN `seek_to` is invoked with `position_sec: 2.0`
- THEN mpv receives an absolute seek and a `playback_position` event with `position_sec: 2.0` is emitted immediately

### Requirement: Playback Parameter Commands

The system SHALL provide `set_speed(speed)` and `set_volume(volume)` with
inclusive range validation: `speed` in `[0.5, 3.0]`, `volume` in `[0.0, 1.0]`.
Out-of-range values SHALL be rejected with `config_error` (not clamped).
`set_speed` SHALL persist the value to `UIConfig.speech_rate`; `set_volume`
SHALL NOT persist anything. Pitch-correct speed scaling uses mpv's
`scaletempo2` audio filter.

#### Scenario: valid speed is applied and persisted

- **GIVEN** playback is active
- **WHEN** `set_speed` is invoked with `2.7`
- **THEN** mpv speed is set to 2.7 and `speech_rate: 2.7` is written to the config

#### Scenario: out-of-range values are rejected

- **GIVEN** any playback state
- **WHEN** `set_speed` is invoked with `3.5` or `set_volume` with `1.2`
- **THEN** the command fails with `type: "config_error"` naming the allowed range

### Requirement: Configuration Commands

The system SHALL provide `get_config()` returning the current `UIConfig`, and
`update_config(patch)` merging a partial `UIConfigPatch` (any subset of the
`UIConfig` fields; omitted fields keep their values) into the current config.
Before persisting, `update_config` SHALL apply the requested TTS engine through
the engine switcher; if the engine cannot be activated (e.g. Silero stack not
spawnable) the command SHALL fail with `config_error` and the previous config
MUST remain on disk.

When the patch changes `code_block_mode` or `english_reading`,
`update_config` SHALL apply the new text-shaping values to the shared
normalization pipeline immediately after persisting: subsequent synthesis and
preview normalization requests SHALL use the new values without an app
restart. A synthesis already in flight when the settings change MAY finish on
the previous values.

When the patch carries `reading_width` or `reading_scale`, `update_config`
SHALL persist them canonically and `get_config()` SHALL return the persisted
values; the canonicalization rules are defined once in the storage capability
(`Config File Schema`).

#### Scenario: partial patch updates only named fields
- GIVEN a stored config with `theme: "auto"`
- WHEN `update_config` is invoked with `{ theme: "dark" }`
- THEN only `theme` changes, all other fields keep their values, and the config is persisted

#### Scenario: engine switch failure preserves the old config
- GIVEN the Silero engine is unavailable on the system
- WHEN `update_config` is invoked with `{ engine: "silero" }`
- THEN the command fails with `type: "config_error"` and the on-disk config still has the previous engine

#### Scenario: English reading change applies without restart

- GIVEN the pipeline narrates Latin prose
- WHEN `update_config` is invoked with `{ english_reading: "native" }`
- THEN the shared pipeline holds the new preference for the next synthesis,
  and a subsequent `preview_normalize` call resolves Latin prose against it
  without restarting the app

#### Scenario: code block mode change applies without restart
- GIVEN the pipeline is narrating code blocks in brief mode
- WHEN `update_config` is invoked with `{ code_block_mode: "read" }`
- THEN a subsequent `preview_normalize` call reads fenced code blocks in full mode, without restarting the app

#### Scenario: reading typography persists through a patch
- GIVEN a stored config with the default reading typography
- WHEN `update_config` is invoked with `{ reading_width: "wide", reading_scale: 125 }`
- THEN a following `get_config` returns `reading_width: "wide"` and `reading_scale: 125`

### Requirement: Engine Availability Command

The system SHALL provide `get_available_engines()` returning per-engine
availability (`AvailableEngines`):

```typescript
interface LocalizedText {
  code: string;        // machine-readable reason id, e.g. "silero.uv_missing"
  params?: string[];   // positional interpolation values
  message?: string;    // optional raw diagnostic detail
}
interface EngineAvailability {
  available: boolean;
  reason: LocalizedText | null; // Some only when available == false
  reads_latin_natively: boolean; // the profile's TextProfile.reads_latin_natively
}
interface AvailableEngines {
  piper: EngineAvailability;
  silero: EngineAvailability;
  silero_native: EngineAvailability;
  teratts: EngineAvailability;
  gigaedge: EngineAvailability;
}
```

Piper (in-process) SHALL always report `available: true`. Silero SHALL report
availability based on a cheap probe: presence of `pyproject.toml` in the ttsd
directory and a successful `uv --version` exec; a `uv` binary that cannot be
spawned at all (not installed — the normal case on Windows, where ttsd is
not shipped) SHALL be treated as an unsuccessful probe, not an error.
Silero Native SHALL report availability based on presence and manifest
validity of the downloaded model bundle in the app data dir. TeraTTS SHALL
report availability based on a stat-only probe of its bundle: the manifest
parses, its `format_version` is supported, and every listed file exists with
the recorded size (no hashing). GigaEdge SHALL report availability from the
same stat-only probe of its bundle: the manifest parses, its `format_version`
is supported, and every listed file exists with the recorded size (no
hashing). When unavailable, `reason` SHALL carry a
machine-readable code (translated by the frontend like command errors), not
user-facing prose.

`reads_latin_natively` SHALL be stamped from the engine's `TextProfile` in the
same probe, not from a second per-engine table, so the UI reads one source of
truth for whether an engine can read English prose in English.

#### Scenario: probe on a system without ttsd
- **GIVEN** no `pyproject.toml` in the resolved ttsd directory
- **WHEN** `get_available_engines` is invoked
- **THEN** `silero.available` is `false` with `reason.code` `"silero.ttsd_missing"`, and `piper.available` is `true`

#### Scenario: probe when uv cannot be spawned
- **GIVEN** a `pyproject.toml` exists in the resolved ttsd directory but the
  `uv` binary is not installed (spawn fails)
- **WHEN** `get_available_engines` is invoked
- **THEN** `silero.available` is `false` with `reason.code` `"silero.uv_missing"`, the command
  succeeds, and `piper.available` is `true`

#### Scenario: native engine unavailable before bundle download
- **GIVEN** no model bundle in the app data dir
- **WHEN** `get_available_engines` is invoked
- **THEN** `silero_native.available` is `false` with `reason.code`
  `"native.bundle_missing"` indicating that the model bundle must be downloaded

#### Scenario: TeraTTS unavailable before bundle download
- **GIVEN** no TeraTTS bundle in the app data dir
- **WHEN** `get_available_engines` is invoked
- **THEN** `teratts.available` is `false` with `reason.code`
  `"teratts.bundle_missing"` indicating that the model bundle must be downloaded

#### Scenario: TeraTTS unavailable with an incompatible bundle
- **GIVEN** a TeraTTS bundle whose manifest declares an unsupported
  `format_version`
- **WHEN** `get_available_engines` is invoked
- **THEN** `teratts.available` is `false` with `reason.code`
  `"teratts.bundle_incompatible"`

#### Scenario: Latin capability follows the engine profile

- GIVEN any system state
- WHEN `get_available_engines` is invoked
- THEN `teratts.reads_latin_natively` is `true` and `piper`, `silero`,
  `silero_native` and `gigaedge` report `false`, matching the profiles
  regardless of whether each engine is currently available

#### Scenario: TeraTTS available with a complete bundle
- **GIVEN** a TeraTTS bundle whose manifest parses and whose files match the
  recorded sizes
- **WHEN** `get_available_engines` is invoked
- **THEN** `teratts.available` is `true` and no file is hashed

#### Scenario: GigaEdge unavailable before bundle download
- **GIVEN** no GigaEdge bundle in the app data dir
- **WHEN** `get_available_engines` is invoked
- **THEN** `gigaedge.available` is `false` with `reason.code`
  `"gigaedge.bundle_missing"` indicating that the model bundle must be downloaded

#### Scenario: GigaEdge unavailable with an incompatible bundle
- **GIVEN** a GigaEdge bundle whose manifest declares an unsupported
  `format_version`
- **WHEN** `get_available_engines` is invoked
- **THEN** `gigaedge.available` is `false` with `reason.code`
  `"gigaedge.bundle_incompatible"`

#### Scenario: GigaEdge available with a complete bundle
- **GIVEN** a GigaEdge bundle whose manifest parses and whose files match the
  recorded sizes
- **WHEN** `get_available_engines` is invoked
- **THEN** `gigaedge.available` is `true` and no file is hashed

### Requirement: Piper Voice Download Command

The system SHALL provide `download_piper_voice(voice_id)` which downloads the
voice files on demand, skipping files already present on disk (idempotent).
Progress is reported via the `voice_download_*` events; the command result
reports only the final outcome. An unknown voice id fails with
`synthesis_error` (`voice_unknown`).

#### Scenario: download an installed voice is a no-op
- GIVEN the voice files already exist on disk
- WHEN `download_piper_voice` is invoked for that voice
- THEN the command succeeds and progress events report the files as skipped

### Requirement: Silero Native Bundle Download Command

The system SHALL provide `download_silero_native_bundle()` which downloads the
model bundle files from the project's GitHub Releases into the app data dir,
verifying each file's sha256 against the bundle manifest, skipping files
already present and valid (idempotent). A failed checksum MUST abort the
download with a typed error and leave the engine unavailable; partial files
MUST NOT be treated as installed on the next run.

#### Scenario: fresh download succeeds

- GIVEN no bundle in the data dir and network access to GitHub Releases
- WHEN `download_silero_native_bundle` is invoked
- THEN all bundle files land in the data dir, checksums verify, and a
  subsequent `get_available_engines` reports `silero_native.available: true`

#### Scenario: checksum failure aborts

- GIVEN a download where one file's sha256 does not match the manifest
- WHEN the verification step runs
- THEN the command fails with a typed error, the invalid file is removed or
  quarantined, and `silero_native.available` stays `false`

### Requirement: Timestamp Query Command

The system SHALL provide `get_timestamps(id)` returning the `WordTimestamp`
array for an entry (empty array when the entry has no timestamps file). A
missing entry fails with `not_found`; an unreadable timestamps file fails with
`storage_error`.

#### Scenario: entry without timestamps
- GIVEN a `pending` entry that was never synthesized
- WHEN `get_timestamps` is invoked
- THEN the promise resolves with an empty array

### Requirement: Cache Management Commands

The system SHALL provide `clear_cache(args)`, `get_cache_stats()`, and
`get_cache_dir()`.

`clear_cache` takes `{ mode, delete_texts }` where `mode` is
`{ mode: "size_limit", target_mb }` or `{ mode: "all" }` and `delete_texts`
defaults to `false`. It SHALL always sweep orphan files in the audio directory,
then evict entries per the mode. With `delete_texts: false` evicted entries keep
their history records with `audio_path: null` and status reset to `pending`
(emitting `entry_updated` per entry); with `delete_texts: true` they are removed
from history (emitting `entry_removed` with `{ id }` per entry). Entries with
status `processing` SHALL be skipped. The command returns
`{ deleted_files, deleted_entries, freed_bytes }`.

`get_cache_stats` SHALL return `{ total_bytes, audio_file_count }`.
`get_cache_dir` SHALL return the absolute path of the per-user **data directory**
resolved at startup — the root holding `history.json` and `audio/`.

#### Scenario: size-limit eviction keeps texts
- GIVEN a cache exceeding `target_mb` and `delete_texts: false`
- WHEN `clear_cache` is invoked
- THEN oldest entries are evicted until the cache fits, each evicted entry emits `entry_updated` with status `pending`, and the result reports the counts and freed bytes

#### Scenario: full eviction removes texts
- GIVEN `mode: "all"` and `delete_texts: true`
- WHEN `clear_cache` is invoked
- THEN all audio is dropped, entries are removed from history, and `entry_removed` is emitted per removed entry

### Requirement: Entry Lifecycle Events

The backend SHALL emit `entry_updated` with payload `{ entry: TextEntry }`
whenever an entry is created or any of its fields change: on ingestion
(`pending`), when synthesis starts (`processing`, `normalized_text` set), when
synthesis completes (`ready`, audio/timestamps paths and `duration_sec` set),
when synthesis fails (`error`, `error_message` set), after `delete_audio`,
`regenerate_entry`, `cancel_synthesis`, and after `clear_cache` for each reset
entry. A discarded late completion (after cancellation) SHALL NOT emit
`entry_updated` with `ready` or `error`. The backend SHALL emit
`entry_removed` with payload `{ id }` when an entry is removed from history
by a bulk operation; the frontend MUST drop the entry from local state
without expecting any `entry_updated` follow-up.

#### Scenario: synthesis progress is reflected via entry_updated

- GIVEN a newly ingested entry
- WHEN background synthesis runs to completion
- THEN the frontend receives `entry_updated` with `pending`, then
  `processing`, then `ready` carrying the audio path and duration

#### Scenario: no ready event after cancellation

- GIVEN an entry cancelled back to `pending`
- WHEN its orphaned synthesis completes
- THEN no `entry_updated` carrying `ready` is emitted for that completion

#### Scenario: bulk removal notification

- GIVEN `clear_cache` removed an entry from history
- WHEN the `entry_removed` event arrives
- THEN the payload is `{ id: "<uuid>" }` and no `entry_updated` follows for
  that entry

### Requirement: Synthesis Failure Event

When background synthesis fails at the TTS stage, the backend SHALL first emit
`entry_updated` with status `error` and then emit `tts_error` with payload
`{ entry_id, message }` for the frontend toast.

#### Scenario: TTS failure emits both events
- GIVEN an entry whose synthesis fails inside the TTS engine
- WHEN the error is handled
- THEN `entry_updated` (status `error`) arrives before `tts_error` with the entry id and message

### Requirement: Playback Events

The backend SHALL emit playback events with the following payloads:

- `playback_started` — `{ entry_id, duration_sec }` (`duration_sec` may be null until mpv reports it) on play and resume
- `playback_position` — `{ position_sec, entry_id, duration_sec }` every 100 ms while playing, plus an immediate emit after each `seek_to`
- `playback_paused` — `{ entry_id, position_sec }`
- `playback_stopped` — `{}` on manual stop, on natural end, on deletion of the playing entry, and when the mpv instance is re-initialized
- `playback_finished` — `{ entry_id }` when the track reaches its natural end (position within 0.2 s of duration or mpv unloads the file), immediately followed by `playback_stopped`

Position ticks within 300 ms after a seek SHALL be suppressed so stale mpv
`time-pos` values do not snap the UI back to the pre-seek position (EOF
detection still runs during the suppression window).

#### Scenario: periodic position updates
- GIVEN an entry is playing
- WHEN 500 ms elapse
- THEN approximately five `playback_position` events arrive with monotonically increasing `position_sec`

#### Scenario: natural end of track
- GIVEN an entry playing near its end
- WHEN the position reaches the duration
- THEN `playback_finished` with the entry id is emitted, followed by `playback_stopped`

#### Scenario: seek suppression window
- GIVEN a seek to 2.0 s just happened
- WHEN the next 100 ms tick fires within 300 ms of the seek
- THEN no stale `playback_position` with the pre-seek position is emitted

### Requirement: Model Lifecycle Events

The backend SHALL emit `model_loading` (`{}`) when the active TTS engine starts
loading its model, `model_loaded` (`{}`) when the model is ready, and
`model_error` (`{ message }`) when loading fails. The same lifecycle SHALL be
re-emitted after every successful ttsd respawn (Silero engine). When the ttsd
supervisor detects a dead subprocess it SHALL emit `ttsd_restarting` (`{}`)
before respawn attempts, and `tts_fatal` (`{ message }`) after all respawn
attempts are exhausted.

#### Scenario: startup warmup lifecycle
- GIVEN the application just started
- WHEN the engine warms up in the background
- THEN the frontend receives `model_loading` followed by `model_loaded` (or `model_error` on failure)

#### Scenario: ttsd crash lifecycle
- GIVEN the ttsd subprocess died unexpectedly
- WHEN the supervisor begins respawning
- THEN `ttsd_restarting` is emitted, and after a successful respawn `model_loading` → `model_loaded` replays; after three failed attempts `tts_fatal` is emitted with the spawn error message

### Requirement: Voice Download Events

During `download_piper_voice` the backend SHALL emit:

- `voice_download_started` — `{ engine, voice }`
- `voice_download_progress` — `{ engine, voice, file_kind, file_idx, total_files, downloaded_bytes, total_bytes }`, throttled to roughly one event per 256 KB, plus `skipped: true` for files already present
- `voice_download_finished` — `{ engine, voice, ok: true }` on success or `{ engine, voice, ok: false, message }` on failure

#### Scenario: download progress reporting
- GIVEN a voice that is not installed
- WHEN `download_piper_voice` runs
- THEN `voice_download_started` fires first, `voice_download_progress` events carry cumulative byte counts per file, and a terminal `voice_download_finished` with `ok: true` completes the sequence

### Requirement: Bundle Download Events

During `download_silero_native_bundle`, `download_teratts_bundle` or
`download_gigaedge_bundle` the backend SHALL emit:

- `bundle_download_started` — `{ engine: "silero_native" | "teratts" | "gigaedge" }`
- `bundle_download_progress` — `{ engine, file, file_idx, total_files, downloaded_bytes, total_bytes }`, throttled to roughly one event per 256 KB, plus `skipped: true` for files already present and valid
- `bundle_download_finished` — `{ engine, ok: true }` on success or `{ engine, ok: false, message }` on failure

#### Scenario: download progress reporting
- GIVEN a bundle that is not installed
- WHEN `download_silero_native_bundle` runs
- THEN `bundle_download_started` fires first, progress events carry cumulative
  byte counts per file, and a terminal `bundle_download_finished` completes
  the sequence

#### Scenario: TeraTTS events carry the engine id
- GIVEN a TeraTTS bundle that is not installed
- WHEN `download_teratts_bundle` runs
- THEN every `bundle_download_*` event carries `engine: "teratts"`

#### Scenario: GigaEdge events carry the engine id
- GIVEN a GigaEdge bundle that is not installed
- WHEN `download_gigaedge_bundle` runs
- THEN every `bundle_download_*` event carries `engine: "gigaedge"`

### Requirement: Synthesis voice follows the active engine

The voice passed to the TTS engine during synthesis SHALL be selected by the
engine **active at synthesis time** (`EngineSwitcher.kind()`), not by the
persisted `UIConfig.engine`: Piper → `UIConfig.piper_voice`, Silero and
Silero Native → `UIConfig.speaker`. This matters whenever the startup
fallback serves a different engine than the config names (e.g.
`engine = "silero_native"` with no model bundle on disk runs Piper for that
session): the fallback engine SHALL receive its own voice id.

#### Scenario: fallback engine receives its own voice

- GIVEN the persisted config has `engine = "silero_native"` and
  `piper_voice = "ruslan"`, and the Silero Native bundle is not downloaded,
  so the active engine is Piper
- WHEN a synthesis runs
- THEN the Piper engine is invoked with voice `ruslan`, not the Silero
  speaker id

#### Scenario: no reverse coercion

- GIVEN the persisted config has `engine = "piper"` and
  `speaker = "aidar"`, and the active engine is Silero Native
- WHEN a synthesis runs
- THEN the engine is invoked with voice `aidar`, not the Piper voice id

### Requirement: Piper voice auto-download on synthesis

When a synthesis on the **active** Piper engine fails with
`voice_not_installed`, the system SHALL download the voice via the Piper
voice catalog and retry the synthesis once. The auto-download SHALL emit the
`voice_download_*` events so the user sees a progress notification instead
of a silent stall; only a failed download (or a failed retry) surfaces an
error to the entry. The gate SHALL key on the active engine kind, so a Piper
fallback session (persisted config naming a Silero engine) is covered too.
Auto-download does not apply to the Silero engines — their voices ship with
the engine.

#### Scenario: missing Piper voice is fetched transparently

- GIVEN the active engine is Piper and the configured Piper voice is not on
  disk
- WHEN a synthesis runs
- THEN a `voice_download_started` event fires, the voice files are
  downloaded, and the synthesis is retried once with the same parameters

#### Scenario: failed download surfaces the error

- GIVEN the active engine is Piper and the configured voice is not in the
  catalog (or the download fails)
- WHEN a synthesis runs
- THEN `voice_download_finished` carries `ok: false` with the message, and
  the entry transitions to `error`

#### Scenario: fallback session covered

- GIVEN the persisted config has `engine = "silero_native"`, the bundle is
  missing, and the active engine is Piper
- WHEN a synthesis hits `voice_not_installed`
- THEN the auto-download and retry run exactly as if Piper were the
  persisted engine

### Requirement: Log directory command

The system SHALL provide `get_log_dir()`, which returns the absolute
per-user log directory path (the same directory `tauri-plugin-log` writes
its rotated files into). The command SHALL create the directory if it does
not yet exist, so the frontend can reveal a real path even before any log
line is flushed. The frontend reveals this path in the OS file manager via
a "Открыть папку" button in Settings.

#### Scenario: log dir is created and returned

- GIVEN the app running on any supported OS
- WHEN `get_log_dir` is invoked
- THEN it returns the absolute per-app log directory path and that directory
  exists on disk

### Requirement: Entry Source Annotation

The `add_text_entry` command SHALL accept an optional `source` parameter (`"clipboard"` | `"file"` | `"url"`) recording where the entry's text came from, and SHALL persist it in `TextEntry.source`. The `add_clipboard_entry` command (tray path) SHALL annotate its entries as `"clipboard"`. Older entries without the annotation carry `source: null`; the commands MUST NOT fail when it is absent.

#### Scenario: Imported entry carries its source
- GIVEN the frontend ingests text fetched from a URL
- WHEN it invokes `add_text_entry` with `source: "url"`
- THEN the persisted entry has `source: "url"` and the annotation survives restarts

#### Scenario: Tray clipboard entries are annotated
- GIVEN the user adds text from the tray menu
- WHEN `add_clipboard_entry` runs
- THEN the persisted entry has `source: "clipboard"`

### Requirement: Generation Parameters Snapshot

On every successful synthesis the system SHALL record a `generation` snapshot on the entry describing the parameters that produced the current audio, and SHALL increment the entry's `generation_count` by one. The snapshot SHALL contain:

- the engine that actually served the request (`silero_native` | `piper` | `silero` | `teratts` | `gigaedge`) — the engine resolved at synthesis time, not the persisted config preference;
- the resolved engine-specific voice id actually passed to synthesis (Piper uses `piper_voice`, both Silero engines use `speaker`, TeraTTS uses `teratts_voice`, GigaEdge uses `gigaedge_voice`);
- the actual output sample rate of the rendered audio (for Piper this is the rate fixed by the voice model; for TeraTTS it is 44100 Hz; for GigaEdge it is 24000 Hz);
- the model identity where the engine can report it cheaply — silero-native: the bundle manifest `model_id` with the `tts_main.onnx` sha256; TeraTTS: the manifest `model_id` with the `bundle_version` and the manifest sha256; GigaEdge: the manifest `model_id` with the `bundle_version`; Piper: the voice model file name from the catalog; ttsd: no model identity yet, the field stays null;
- the application version at generation time;
- the code block narration mode actually applied to this synthesis (`code_block_mode`: `"brief"` | `"read"`);
- the sha256 of the normalized text used;
- the stored audio file's codec (from the final file: Ogg Opus, or WAV fallback) and size in bytes;
- the measured cost of the run as `timings: { synthesis_ms, saving_ms, total_ms }`, in whole milliseconds. `synthesis_ms` SHALL cover the engine call, `saving_ms` SHALL be present only when the command performed a separate save pass (a WAV → Opus encode after the engine returned) and SHALL be absent when the engine encoded while it synthesized or no encode ran, and `total_ms` SHALL equal the sum of the two.

Regenerating an entry SHALL overwrite the snapshot and increment `generation_count`. Clearing an entry's audio (audio-only deletion, or load-time validation when the audio file is missing) SHALL clear the snapshot together with the other audio metadata. Entries synthesized by older builds have no snapshot; payloads carry `generation: null` and the commands MUST NOT fail. Snapshots written by earlier builds may carry a `read_operators` field; readers MUST ignore it. Snapshots written before `timings` existed SHALL parse with no `timings` value, the field SHALL be omitted from payloads rather than written as `null`, and a run that produced no measurement SHALL NOT write estimated or zero values.

The snapshot SHALL flow to the frontend as part of entry payloads (`get_entries`, `get_entry`, `entry_updated` events).

#### Scenario: Snapshot recorded on first synthesis
- GIVEN an entry is synthesized successfully on the silero-native engine with speaker `xenia`
- WHEN the synthesis completes
- THEN the entry has `generation_count` equal to 1 and a snapshot with engine `silero_native`, voice `xenia`, a non-null sample rate, the app version, and non-null audio codec and size

#### Scenario: Regeneration refreshes the snapshot
- GIVEN a ready entry with `generation_count` equal to 1 and a snapshot
- WHEN the entry is regenerated successfully with a different voice selected
- THEN the snapshot's voice equals the new voice and `generation_count` equals 2

#### Scenario: Snapshot records the code block mode in effect
- GIVEN the config has `code_block_mode: "brief"` and an entry with a fenced code block is synthesized
- WHEN the synthesis completes
- THEN the snapshot's `code_block_mode` is `"brief"`

#### Scenario: Snapshot records the measured stage costs
- GIVEN an engine that returns a staged WAV for the command to encode
- WHEN the synthesis completes successfully
- THEN the snapshot carries `timings.synthesis_ms`, a non-null `timings.saving_ms`, and `timings.total_ms` equal to their sum

#### Scenario: Engine-side encoding leaves the save measurement absent
- GIVEN the TeraTTS engine, which encodes Opus while it synthesizes
- WHEN the synthesis completes successfully
- THEN the snapshot carries `timings.synthesis_ms` and `timings.total_ms` equal to it, and `saving_ms` is absent

#### Scenario: Snapshot without timings stays readable
- GIVEN a `history.json` whose newest snapshot has no `timings` field
- WHEN the entry is returned to the frontend
- THEN `generation.timings` is absent and the payload is otherwise unchanged

#### Scenario: Snapshot survives while text stays, cleared with audio
- GIVEN a ready entry with a snapshot
- WHEN audio-only deletion runs for the entry
- THEN the entry's `generation` is null while `generation_count` keeps its value

#### Scenario: Legacy entries carry no snapshot
- GIVEN a `history.json` written by a build older than this feature, containing a ready entry with audio
- WHEN the frontend invokes `get_entries`
- THEN the entry is returned with `generation: null` and `generation_count: 0`, and no error is raised

#### Scenario: Legacy snapshot with read_operators parses
- GIVEN a `history.json` whose ready entry carries a snapshot with a `read_operators` field
- WHEN the frontend invokes `get_entries`
- THEN the entry is returned with its snapshot intact minus `read_operators`, and no error is raised

#### Scenario: TeraTTS snapshot records its model identity
- GIVEN an entry synthesized on the TeraTTS engine with `teratts_voice: "ru_m5"`
- WHEN the synthesis completes
- THEN the snapshot has engine `"teratts"`, voice `"ru_m5"`, sample rate `44100`, and a model identity naming the bundle `model_id` and `bundle_version`

#### Scenario: GigaEdge snapshot records its model identity
- GIVEN an entry synthesized on the GigaEdge engine with `gigaedge_voice: "voice_2"`
- WHEN the synthesis completes
- THEN the snapshot has engine `"gigaedge"`, voice `"voice_2"`, sample rate `24000`, and a model identity naming the bundle `model_id` and `bundle_version`

### Requirement: Audio Export Commands

The system SHALL expose two Tauri commands for per-entry audio export
(issue #225), following the #224 rfd-backend pattern (no dialog/fs plugin,
no capability changes):

`pick_export_audio_path(entry_id)` SHALL open the xdg-desktop-portal save
dialog (Linux) pre-filled with the extensionless name `ruvox-<entry_id>` (the portal
does not sync the name with the combo, and a stale pre-filled extension
would trip the overwrite confirmation) and a
«Формат» choice combo — `WAV` selected by default, `Ogg Opus` as the
alternative — and SHALL NOT gate it on file-type filters (the combo, not a
filter switch, decides the format). The portal response SHALL report the
combo's selected value, and the returned path SHALL be normalized to that
format: a matching extension (case-insensitive) SHALL be kept as typed, a
mismatched or foreign extension SHALL be replaced, and a missing one
appended, so the file name always matches the exported bytes. If the
response carries no usable choice, the stored format's extension SHALL be
used as the fallback. Cancelling the dialog SHALL return `None`. A missing entry SHALL fail with
`entry.not_found`; an entry without a stored `audio_path` SHALL fail with
`export.no_audio`.

`export_audio(entry_id, path)` SHALL resolve the entry's stored audio file
under the storage lock (`audio/<audio_path>` inside the data dir) and, on
the blocking thread, produce the file at `path` (issue #252): a `.wav`
target for an `.opus`-stored file SHALL be produced by decoding the Opus
stream to a mono 16-bit PCM WAV at 48 kHz, honoring the stream's pre-skip
and end trim; every other combination SHALL be a byte-for-byte copy. The
cached original MUST NOT be modified in either case. A missing entry SHALL
fail with `entry.not_found`; a missing source file SHALL fail with
`export.no_audio`; a failed conversion SHALL fail with
`export.convert_failed` carrying the underlying error as a message param;
an I/O failure of the copy SHALL fail with `export.copy_failed` carrying the
underlying error as a message param. A panicked blocking task SHALL fail
with `export.dialog_panicked` (pick) or `export.task_panicked` (export).
The commands MUST NOT create history or queue side effects — no
`entry_updated` emission, no status change.

The frontend wrappers SHALL be `commands.pickExportAudioPath(entryId)` and
`commands.exportAudio(entryId, path)`.

#### Scenario: Returned path is normalized to the stored format

- GIVEN an `.opus`-stored entry and a dialog result of `/tmp/audio.mp3` (or
  an extensionless `/tmp/audio`)
- WHEN the command normalizes the returned path
- THEN the path is `/tmp/audio.opus` — a foreign extension is replaced and a
  missing one appended with the stored format's extension, while a
  recognized `opus`/`wav` extension (any case) is kept as typed

#### Scenario: Export dialog carries a format choice with WAV default

- GIVEN an entry with stored audio
- WHEN `pick_export_audio_path` is invoked
- THEN the dialog opens pre-filled with the extensionless name `ruvox-<id>`
  and a «Формат» combo reporting `WAV` by default with `Ogg Opus` as the
  alternative

#### Scenario: The chosen format decides the export

- GIVEN a dialog result of `/tmp/audio.wav` while the «Формат» combo
  reports `Ogg Opus`
- WHEN the command normalizes the returned path
- THEN the path is `/tmp/audio.opus` — the chosen format's extension is
  enforced (matching extensions in any case are kept as typed), and the
  subsequent `export_audio` copy/convert decision follows it

#### Scenario: A response without a usable choice falls back to the stored format

- GIVEN a portal response that carries no «Формат» value
- WHEN `pick_export_audio_path` is invoked for an `.opus`-stored entry
- THEN the returned path is normalized to the stored format's extension

#### Scenario: Cancelled dialog resolves to null

- GIVEN the save dialog is open for an entry
- WHEN the user cancels the dialog
- THEN the command resolves to `null` and no file is written

#### Scenario: Export copies the stored file

- GIVEN an entry with a stored audio file and a chosen target path whose
  extension does not request a conversion (e.g. `.opus` for an `.opus`
  source)
- WHEN `export_audio` is invoked
- THEN the cached file is copied byte-for-byte to the target path, the cache
  file remains in place, and no `entry_updated` is emitted

#### Scenario: Export to a `.wav` target converts the audio

- GIVEN an entry whose stored audio file is `audio/<id>.opus` and a chosen
  target path ending in `.wav`
- WHEN `export_audio` is invoked
- THEN a mono 16-bit PCM WAV at 48 kHz is written to the target path
  (decodable, with pre-skip discarded and end trim applied), and the cached
  `.opus` file remains in place

#### Scenario: Conversion failure fails with `export.convert_failed`

- GIVEN an entry whose stored `.opus` file cannot be decoded (e.g. corrupt
  data) and a chosen target path ending in `.wav`
- WHEN `export_audio` is invoked
- THEN the command rejects with `export.convert_failed` and the localized
  error is shown by the frontend; the target file is not left behind

#### Scenario: Export without audio fails

- GIVEN an entry whose `audio_path` is `None` or whose cached audio file has
  been evicted
- WHEN `export_audio` is invoked
- THEN the command rejects with `export.no_audio` and no file is written

#### Scenario: Export to an unwritable target fails

- GIVEN a chosen target path whose copy fails at the OS level (e.g. a
  read-only directory)
- WHEN `export_audio` is invoked
- THEN the command rejects with `export.copy_failed` and the localized error
  is shown by the frontend

### Requirement: User Dictionary Commands

The system SHALL expose four collection-aware commands for the user
dictionary. All follow the shared command error format and the
camelCase→snake_case argument casing convention.

- `get_dictionaries()` SHALL return a list of collections. Each collection
  carries `scope` (`global` or an engine id), `name`, and `entries`; each
  entry carries `from` (as typed), `to`, `forms`, and an
  `overrides_builtin` flag. Entries are sorted by the lowercased `from`
  inside their collection. The global collection is always present.
- `save_dictionary(scope, entries)` SHALL validate every entry and atomically
  replace the selected collection (all-or-nothing: any invalid entry rejects
  the save and leaves the file unchanged); a successful save refreshes the
  active normalization pipeline immediately. An empty engine collection is
  removed from the file; the global collection is kept.
- `import_dictionary(path, mode, scope)` SHALL read and validate a TOML file
  and apply it to the selected collection in `merge` mode (imported entries
  win on key collisions, invalid entries are skipped) or `replace` mode
  (validated entries fully replace the collection); it SHALL return counts of
  added, updated, and skipped entries. An unreadable or unparsable file SHALL
  reject with a typed error and change nothing.
- `export_dictionary(path, scope)` SHALL write the selected collection as
  valid dictionary TOML in the historical version 1 shape and reject with a
  typed error if the write fails.

#### Scenario: get returns collections with flags

- GIVEN the global dictionary contains `nginx → энджинкс` and
  `docker → докер` (docker exists in `IT_TERMS`), and the Piper collection
  contains one entry
- WHEN `get_dictionaries` is called
- THEN the global list is ordered "docker", "nginx", only the docker entry
  carries `overrides_builtin: true`, and the Piper collection is returned
  separately

#### Scenario: get returns sorted entries with flags

- GIVEN the dictionary contains `nginx → энджинкс` and `docker → докер`
  (docker exists in `IT_TERMS`)
- WHEN `get_dictionaries` is called
- THEN the global list is ordered "docker", "nginx" and only the docker entry
  carries `overrides_builtin: true`

#### Scenario: save refreshes normalization without restart

- GIVEN a save adds `kubectl → куб контрол`
- WHEN `preview_normalize` is called afterwards with "команда kubectl_apply"
- THEN the normalized text reads "куб контрол"

#### Scenario: import merge reports counts

- GIVEN the imported file has two new entries, one colliding entry, and one
  invalid entry
- WHEN `import_dictionary` is called with mode "merge"
- THEN the command succeeds and returns added: 2, updated: 1, skipped: 1

#### Scenario: import of a missing file is a typed error

- GIVEN the path points to a nonexistent file
- WHEN `import_dictionary` is called
- THEN the command rejects with a typed error and the dictionary is unchanged

#### Scenario: save rejects an invalid entry atomically

- GIVEN the selected collection is valid and a save is requested with one
  valid and one invalid entry (a multi-word `from`)
- WHEN `save_dictionary` is called
- THEN the command rejects with a validation error and the dictionary file
  is unchanged

#### Scenario: save accepts a Russian word

- GIVEN a save is requested with `замок → зам+ок` in the global scope
- WHEN `save_dictionary` is called
- THEN the command succeeds and `get_dictionaries` returns the entry with
  the mark preserved

#### Scenario: save targets one collection

- GIVEN the global collection has an entry and the Piper collection is empty
- WHEN `save_dictionary("piper", [docker → докка])` is called
- THEN the Piper collection contains the entry, the global collection is
  unchanged, and the merged map for Piper uses the Piper entry

#### Scenario: import and export use the selected scope

- GIVEN the Piper collection has two entries
- WHEN `export_dictionary(path, "piper")` then
  `import_dictionary(path, "replace", "piper")` are called
- THEN the Piper collection is unchanged and the global collection is not
  touched

### Requirement: TeraTTS bundle download command

The system SHALL provide `download_teratts_bundle()` which downloads the
TeraTTSv2 model bundle from the project's `teratts-models-v1` GitHub Release
into the app data dir, following the bundle `manifest.json`: for every entry it
downloads the `asset` URL into the bundle-relative `path`, verifies the size
and sha256 while streaming to a `.partial` file, and renames the file into
place only after verification. Files already present with a matching size and
sha256 SHALL be skipped (idempotent re-runs), and an interrupted `.partial`
file SHALL be resumed rather than restarted. A checksum mismatch or any I/O
failure MUST abort the download with a typed error, remove the invalid
`.partial` file, and leave the engine unavailable; a partial file MUST NOT be
treated as installed. The command SHALL emit the `bundle_download_*` events
with `engine: "teratts"`.

#### Scenario: Fresh download succeeds

- GIVEN no bundle in the data dir and network access to GitHub Releases
- WHEN `download_teratts_bundle` is invoked
- THEN every manifest file lands at its `path`, the checksums verify, and a
  subsequent `get_available_engines` reports `teratts.available: true`

#### Scenario: Re-run skips valid files

- GIVEN a fully downloaded bundle
- WHEN `download_teratts_bundle` is invoked again
- THEN every file is reported as skipped and no bytes are downloaded

#### Scenario: Interrupted download resumes

- GIVEN a download interrupted after a `.partial` file was written
- WHEN the command runs again
- THEN it continues from the partial file's length and verifies the final
  checksum

#### Scenario: Checksum failure aborts

- GIVEN a download where one file's sha256 does not match the manifest
- WHEN verification runs
- THEN the command fails with a typed error, the invalid file is removed, and
  `teratts.available` stays `false`

### Requirement: TeraTTS Voice Catalogue Command

The system SHALL provide `get_teratts_voices()` returning the voice ids from the installed TeraTTS bundle manifest (`voices[].id`), preserving manifest order. The command SHALL read only `manifest.json` through the bundle parser: it MUST NOT hash bundle files, walk the bundle directory, or consult the update channel. When the manifest is missing, unreadable, or declares an unsupported `format_version`, the command SHALL succeed with an empty list instead of failing, because `get_available_engines()` already reports the coded reason the engine is unusable.

#### Scenario: Installed bundle reports every voice
- **GIVEN** a TeraTTS bundle whose manifest lists `ru_m5`, `ru_f1`, `eng_f3` and `eng_f5`, in that order
- **WHEN** `get_teratts_voices` is invoked
- **THEN** the result is `["ru_m5", "ru_f1", "eng_f3", "eng_f5"]`

#### Scenario: Missing bundle reports an empty catalogue
- **GIVEN** no TeraTTS bundle in the app data dir
- **WHEN** `get_teratts_voices` is invoked
- **THEN** the command succeeds with an empty list

#### Scenario: Incompatible manifest reports an empty catalogue
- **GIVEN** a TeraTTS bundle whose manifest declares an unsupported `format_version`
- **WHEN** `get_teratts_voices` is invoked
- **THEN** the command succeeds with an empty list

### Requirement: Entry Display Mode Command

`set_entry_display_mode(id, display_mode)` SHALL persist the viewer display
choice of an entry and notify the UI. The command SHALL accept a
`DisplayMode` value (`"rendered"` or `"plain"`), store it in the entry's
`display_mode`, and emit `entry_updated` with the updated entry. The command
SHALL NOT touch the entry's source `format`, `normalized_text`, audio, or
timestamps — switching the view is display-only and never triggers
re-synthesis or changes the source format. An unknown entry id SHALL be
rejected with a typed `not_found`-style `CommandError` and emit no event.

#### Scenario: display mode is persisted and broadcast
- GIVEN a stored markdown entry with `format: "markdown"` and `display_mode: null`
- WHEN the frontend calls `invoke("set_entry_display_mode", { id, displayMode: "plain" })`
- THEN the entry in storage has `display_mode: "plain"` and `format: "markdown"`, and an `entry_updated` event with the updated entry is emitted

#### Scenario: switch preserves the source format and audio artifacts
- GIVEN a ready entry with synthesized audio and timestamps
- WHEN `set_entry_display_mode` changes its display mode
- THEN `format`, `normalized_text`, `audio_path`, and `timestamps_path` are unchanged and no synthesis is started

#### Scenario: unknown entry is rejected
- GIVEN no entry with the given id
- WHEN `set_entry_display_mode` is called
- THEN the command rejects with a typed error and emits no event

### Requirement: Entry Metadata Commands

The backend SHALL expose two commands that persist the entry's editable
metadata:

- `set_entry_title(id, title: Option<String>)` — the display title;
- `set_entry_note(id, note: Option<String>)` — the free-form note.

Two commands are required instead of one patch command because a Tauri
`Option<String>` argument cannot distinguish "leave unchanged" from "clear":
`null` and an absent value both deserialize to `None`. A single metadata patch
would therefore make clearing a field ambiguous.

Both commands SHALL normalize their input before storing it: trim leading and
trailing whitespace; treat an empty or whitespace-only value as absent
(`None`); cap the title at 200 characters and the note at 2000 characters
(counted in Unicode scalar values, never splitting a character), re-trimming
the end after the cap. The stored value SHALL NOT otherwise be rewritten
(no whitespace collapsing, no Markdown processing).

The write SHALL be applied atomically through the storage layer's conditional
update (`StorageService::update_entry_if`) so a concurrent synthesis completion
that lands between the command's read and write cannot be rolled back, and the
entry SHALL be persisted. After a successful write the backend SHALL emit
`entry_updated` with the updated entry. The command SHALL NOT touch
`original_text`, `normalized_text`, the source `format`, or any audio and
timestamp fields: notes and titles are metadata and never feed the TTS
pipeline.

An unknown entry id SHALL be rejected with a typed `not_found`-style
`CommandError` and SHALL emit no event. A malformed id SHALL be rejected like
the other entry commands. The commands SHALL be registered in the Tauri
handler and wrapped in `src/lib/tauri.ts`.

#### Scenario: Title is trimmed and persisted

- **GIVEN** a stored entry
- **WHEN** the frontend calls `invoke("set_entry_title", { id, title: "  Новое имя  " })`
- **THEN** `entry.title` is `"Новое имя"`, `entry_updated` carries the updated
  entry, and a reload from `history.json` keeps the value

#### Scenario: Empty title clears the stored value

- **GIVEN** an entry whose `title` is `"Старое имя"`
- **WHEN** the frontend calls `set_entry_title` with `""`, `"   "` or `null`
- **THEN** `entry.title` is `null` and the UI falls back to the title derived
  from `original_text`

#### Scenario: Limits are enforced in characters

- **GIVEN** an entry and a 250-character title and a 2100-character note
- **WHEN** `set_entry_title` and `set_entry_note` are called
- **THEN** the stored title has at most 200 characters, the stored note at most
  2000, and neither was truncated mid-character

#### Scenario: Note editing never touches synthesis data

- **GIVEN** a ready entry with `normalized_text` set and audio on disk
- **WHEN** `set_entry_note` changes the note
- **THEN** `normalized_text`, `status`, `audio_path` and `timestamps_path` are
  unchanged and no synthesis is started

#### Scenario: Unknown entry is rejected

- **GIVEN** no entry with the given id
- **WHEN** `set_entry_title` or `set_entry_note` is called
- **THEN** the command rejects with a typed error and emits no `entry_updated`

#### Scenario: Concurrent completion is not rolled back

- **GIVEN** an entry that finishes synthesis while the user saves a title
- **WHEN** the title command applies its mutation
- **THEN** the persisted entry carries both the new title and the completed
  status/audio fields; neither write reverts the other

### Requirement: Pronunciation Preview Command

The system SHALL provide `preview_pronunciation(text, mode)` returning
`{ spoken_text, wav_base64, duration_sec }` — a one-word audio preview for the
dictionary editor. `mode` SHALL be `"normalize"` or `"spoken"`; any other value
SHALL be rejected with a typed error.

With `mode = "normalize"` the command SHALL run the same Rust pipeline pass as
`preview_normalize` under the active engine's text profile (saved dictionary
applied, no entry being added) and SHALL speak the resulting text as-is. With
`mode = "spoken"` the command SHALL validate the text with
`tts_normalize::dictionary::spoken_form` and SHALL keep the `+` mark only when
the active engine's text profile has `stress != Stress::None`, using the
stripped form otherwise; a malformed mark SHALL be rejected with a typed error.
Text that resolves to an empty spoken form SHALL be rejected with a typed
error.

The command SHALL reject input longer than 200 Unicode code points with
`preview.text_too_long` before running the pipeline or the engine.

Synthesis SHALL go through the active engine's `synthesize` with the voice
resolved by the shared per-engine voice rule and the sample rate from the
config, writing into a unique temporary file under the application cache
directory, reading its bytes, deleting the file, and returning the bytes as
base64 together with the spoken text and the duration. A failed read of the
temporary file SHALL be rejected with `preview.audio_read_failed`.

The command SHALL NOT call the queue synthesis path: it SHALL NOT create or
modify an entry, its status, timestamps, queue state, synthesis events or the
generation snapshot, and SHALL NOT transcode the WAV.

The command and the queue's engine stage SHALL share one engine serialization:
the queue SHALL hold it around its `synthesize` call, and the command SHALL
acquire it without waiting and SHALL reject with the typed error
`preview.engine_busy` instead of synthesizing while it is held. A preview
therefore never queues behind a narration; in the other direction the queue MAY
wait for at most one short preview. Concurrent previews SHALL be serialized by
the same mechanism.

Failures SHALL be typed `CommandError` objects. The command's own validation
and I/O failures SHALL serialize as `type = "internal"` with `code` one of
`preview.empty_text`, `preview.invalid_mode`, `preview.invalid_stress`,
`preview.text_too_long`, `preview.engine_busy`, `preview.dir_create_failed`,
`preview.audio_read_failed`. An engine failure SHALL serialize as
`type = "synthesis_error"` and SHALL keep the engine's site code in `code`
(`voice_not_installed`, `bundle_not_installed`, `model_not_loaded`,
`teratts_cancelled`, `native.*`), falling back to `preview.synthesis_failed`
when the engine reports no site code.

#### Scenario: normalize mode returns the pipeline reading

- GIVEN the saved dictionary maps "kubectl" to "куб контрол" and the frontend
  invokes `preview_pronunciation("kubectl", "normalize")`
- WHEN the command returns
- THEN `spoken_text` is the pipeline output "куб контрол", `wav_base64`
  decodes to a WAV file and `duration_sec` is positive

#### Scenario: spoken mode keeps the mark for a stress-capable engine

- GIVEN the active engine's text profile accepts an explicit stress mark
  (`Stress::Auto` for Silero Native, `Stress::Manual` for TeraTTS)
- WHEN `preview_pronunciation("айпи ви ш+есть", "spoken")` is invoked
- THEN `spoken_text` is "айпи ви ш+есть" with the mark preserved

#### Scenario: spoken mode strips the mark for a stress-less engine

- GIVEN the active engine's text profile has `Stress::None` (Piper or Silero
  through ttsd)
- WHEN `preview_pronunciation("айпи ви ш+есть", "spoken")` is invoked
- THEN `spoken_text` is "айпи ви шесть"

#### Scenario: malformed mark is rejected

- GIVEN the text "Моск+ва" carries a mark that is not immediately before a
  vowel
- WHEN `preview_pronunciation("Моск+ва", "spoken")` is invoked
- THEN the command rejects with `code = "preview.invalid_stress"` and no
  synthesis runs

#### Scenario: input over the limit is rejected

- GIVEN a text of 201 Unicode code points
- WHEN `preview_pronunciation(text, "normalize")` is invoked
- THEN the command rejects with `type = "internal"` and
  `code = "preview.text_too_long"`, and neither the pipeline nor the engine
  runs

#### Scenario: preview leaves no trace

- GIVEN a successful preview of "IPv6"
- WHEN `get_entries` is called afterwards
- THEN no new entry, timestamp file or queue state exists, no `entry_updated`
  or synthesis event was emitted, and the temporary audio file was deleted

#### Scenario: preview is refused while the queue synthesizes

- GIVEN a queue entry is inside the engine's `synthesize` call
- WHEN `preview_pronunciation("IPv6", "normalize")` is invoked
- THEN the command rejects with `preview.engine_busy` without waiting, and the
  engine is not called a second time

#### Scenario: the queue waits for a preview

- GIVEN a preview is inside the engine's `synthesize` call
- WHEN a queue entry reaches its engine stage
- THEN the queue waits for the preview to finish and only then calls the
  engine, so one engine never serves two callers at once

#### Scenario: a failed WAV read is reported

- GIVEN the engine succeeded but the temporary WAV cannot be read
- WHEN `preview_pronunciation("IPv6", "normalize")` returns
- THEN the command rejects with `type = "internal"` and
  `code = "preview.audio_read_failed"`, and the temporary file is removed

#### Scenario: engine failures keep their site code

- GIVEN the engine rejects the request with `voice_not_installed`
- WHEN `preview_pronunciation("IPv6", "normalize")` returns
- THEN the command rejects with `type = "synthesis_error"` and
  `code = "voice_not_installed"`

### Requirement: Preview Playback Commands

The system SHALL provide `preview_play(wav_base64)` and `preview_stop()` for the
dictionary editor's pronunciation preview, beside the synthesis contract of
"Pronunciation Preview Command".

`preview_play` SHALL decode the WAV and write it to a unique file under the
application cache preview directory, then start playback in a dedicated
audio-only mpv instance whose plugin window label is `preview`. The command
SHALL return after playback has started and SHALL NOT load anything into the
narration player or emit `playback_*` events. A malformed base64 payload SHALL
be rejected with `preview.invalid_audio`, a decoded payload larger than 8 MiB
with `preview.audio_too_large`, and a player failure with `preview.play_failed`
carrying the underlying message. Starting a new preview while one plays SHALL
first stop the previous clip and delete its file; the mpv process itself SHALL
be reused. A start that fails because the plugin's IPC socket is stale SHALL be
retried once after the socket file is removed, and only a second failure is
reported.

`preview_stop` SHALL stop playback and delete the temporary WAV. It SHALL
succeed when no preview is playing. The preview instance SHALL stay alive and
idle for the next preview; a failure to reach it SHALL be reported as
`preview.stop_failed` and SHALL NOT block the file cleanup.

The preview instance SHALL be destroyed on application exit. The startup sweep
of stale preview files SHALL remain the backstop for a crash that leaves a WAV
behind.

#### Scenario: play starts a dedicated player

- GIVEN the frontend invokes `preview_play` with a valid WAV
- WHEN the command returns
- THEN the preview mpv instance is playing the WAV and the narration player has
  received no command

#### Scenario: stop halts playback and deletes the file

- GIVEN `preview_play` started a preview
- WHEN the frontend invokes `preview_stop`
- THEN playback stops, its temporary WAV is deleted, the instance stays alive
  for the next preview, and no playback event is emitted

#### Scenario: stop is idempotent

- GIVEN no preview is playing
- WHEN the frontend invokes `preview_stop`
- THEN the command succeeds

#### Scenario: malformed payload is rejected

- GIVEN `preview_play` receives a string that is not valid base64
- WHEN the command runs
- THEN it returns `preview.invalid_audio` and no player instance is created

#### Scenario: oversized payload is rejected

- GIVEN `preview_play` receives a WAV larger than 8 MiB
- WHEN the command runs
- THEN it returns `preview.audio_too_large` before writing any file

#### Scenario: replacing a preview stops the previous clip

- GIVEN a preview is playing
- WHEN the frontend invokes `preview_play` again
- THEN the previous clip is stopped and its file deleted before the new playback
  starts, without recreating the mpv process

#### Scenario: a stale IPC socket does not break the next preview

- GIVEN a previous mpv process was killed and left its IPC socket file behind
- WHEN the frontend invokes `preview_play`
- THEN the command removes the stale socket, retries the start once, and plays
  the WAV through a fresh instance

### Requirement: Local image read command

The backend SHALL expose `read_local_image(id, url)`, taking an entry id and
the authored image URL — never a filesystem path from the webview. In
`hardlink`/`copy` mode the command SHALL read the image from the entry's asset
folder via its manifest; in `absolute` mode it SHALL resolve the URL against
the canonical directory of the stored source path, rejecting absolute,
`..` and prefix path components, symlink escapes and targets outside that
directory. Every mode SHALL sniff PNG/JPEG/GIF/WebP bytes, enforce a 20 MiB
cap and return a `data:<mime>;base64,<bytes>` URI. Failures SHALL use coded
`image.*` errors.

#### Scenario: Read from a manifest

- GIVEN an entry with an asset folder whose manifest maps `maps/map.png` to a stored PNG
- WHEN `read_local_image` is invoked with that entry id and URL
- THEN it returns a `data:image/png;base64,` URI with the stored file's bytes

#### Scenario: Absolute mode rejects traversal

- GIVEN an absolute-mode entry and URLs `../secret.png` and `/etc/passwd`
- WHEN each is passed to the command
- THEN each call fails with a coded `image.*` error and no bytes are returned

### Requirement: Entry creation accepts a source path

`add_text_entry` SHALL accept an optional `source_path` argument; the backend
SHALL use it with the configured import mode to prepare entry assets before
the entry is announced to the UI. Clipboard and URL callers SHALL pass null.

#### Scenario: Add an entry from a file path

- GIVEN an imported file path and decoded text
- WHEN the frontend invokes `add_text_entry` with that path
- THEN assets are prepared and the stored entry records the mode and source path

### Requirement: Synthesis Progress Events

While an entry is `processing`, the backend SHALL emit `synthesis_progress`
with payload `{ entry_id, stage, done, total, eta_sec }`. `stage` SHALL be one
of `synthesizing` (the engine is producing audio) or `saving` (the command is
encoding the staged WAV to Opus). `done` and `total` SHALL count the units of
the current stage: synthesized chunks for `synthesizing`, WAV frames for
`saving`. `eta_sec` SHALL be the backend's remaining-time estimate in whole
seconds, or `null` while the stage has no measurement yet. An engine that cannot
report chunk progress SHALL simply not emit a `synthesizing` event; its run then
starts at the `saving` stage.

Events SHALL be throttled to at most about one per second per entry, and the
throttle MUST NOT drop a stage change or the report that completes a stage
(`done == total`). The estimate SHALL be derived from the measured rate over the
recent reports of the stage, not from the whole run, measured from the stage's
first report so engine start-up time is not charged to the first unit, and SHALL
be `0` once the stage completes. No event SHALL be emitted after the entry leaves
`processing` — not even by a blocking encode thread that outlives its aborted
task — and the terminal status still arrives through `entry_updated`.

#### Scenario: Stage change reaches the frontend immediately

- GIVEN an entry whose chunks are still being synthesized
- WHEN the last chunk finishes and the command starts the Opus encode
- THEN a `saving` event is emitted without waiting for the throttle interval,
  with `done: 0` and `total` equal to the WAV header's frame count

#### Scenario: The first report of a stage carries no estimate

- GIVEN a stage that has not completed a single unit
- WHEN its first `synthesis_progress` event is emitted
- THEN `eta_sec` is `null`

#### Scenario: The estimate shrinks as the stage completes

- GIVEN a stage reporting every finished unit at a stable rate
- WHEN `done` grows from one unit to `total`
- THEN each event's `eta_sec` shrinks and the completing report carries `0`

#### Scenario: Reports are throttled to about one per second

- GIVEN a stage that reports more often than once per second
- WHEN several units finish within one second
- THEN at most one event leaves in that second, and the report that completes
  the stage is still emitted

### Requirement: GigaEdge bundle download command

The system SHALL provide `download_gigaedge_bundle()` which downloads the
GigaEdge model bundle from the project's `gigaedge-models-v1` GitHub Release
into the app data dir, following the bundle `manifest.json`: for every entry it
downloads the `asset` URL into the bundle-relative `path`, verifies the size
and sha256 while streaming to a `.partial` file, and renames the file into
place only after verification. Files already present with a matching size and
sha256 SHALL be skipped (idempotent re-runs), and an interrupted `.partial`
file SHALL be resumed rather than restarted. A checksum mismatch or any I/O
failure MUST abort the download with a typed error, remove the invalid
`.partial` file, and leave the engine unavailable; a partial file MUST NOT be
treated as installed. The command SHALL emit the `bundle_download_*` events
with `engine: "gigaedge"`.

#### Scenario: Fresh download succeeds

- GIVEN no bundle in the data dir and network access to GitHub Releases
- WHEN `download_gigaedge_bundle` is invoked
- THEN every manifest file lands at its `path`, the checksums verify, and a
  subsequent `get_available_engines` reports `gigaedge.available: true`

#### Scenario: Re-run skips valid files

- GIVEN a fully downloaded bundle
- WHEN `download_gigaedge_bundle` is invoked again
- THEN every file is reported as skipped and no bytes are downloaded

#### Scenario: Interrupted download resumes

- GIVEN a download interrupted after a `.partial` file was written
- WHEN the command runs again
- THEN it continues from the partial file's length and verifies the final
  checksum

#### Scenario: Checksum failure aborts

- GIVEN a download where one file's sha256 does not match the manifest
- WHEN verification runs
- THEN the command fails with a typed error, the invalid file is removed, and
  `gigaedge.available` stays `false`

### Requirement: GigaEdge Voice Catalogue Command

The system SHALL provide `get_gigaedge_voices()` returning the voice ids from the installed GigaEdge bundle manifest (`voices[].id`), preserving manifest order. The command SHALL read only `manifest.json` through the bundle parser: it MUST NOT hash bundle files, walk the bundle directory, or consult the update channel. When the manifest is missing, unreadable, or declares an unsupported `format_version`, the command SHALL succeed with an empty list instead of failing, because `get_available_engines()` already reports the coded reason the engine is unusable.

#### Scenario: Installed bundle reports every voice
- **GIVEN** a GigaEdge bundle whose manifest lists `voice_1` and `voice_2`, in that order
- **WHEN** `get_gigaedge_voices` is invoked
- **THEN** the result is `["voice_1", "voice_2"]`

#### Scenario: Missing bundle reports an empty catalogue
- **GIVEN** no GigaEdge bundle in the app data dir
- **WHEN** `get_gigaedge_voices` is invoked
- **THEN** the command succeeds with an empty list

#### Scenario: Incompatible manifest reports an empty catalogue
- **GIVEN** a GigaEdge bundle whose manifest declares an unsupported `format_version`
- **WHEN** `get_gigaedge_voices` is invoked
- **THEN** the command succeeds with an empty list

### Requirement: Report Source Dump Command

The system SHALL provide `save_preview_source(text)` writing `text` verbatim as
UTF-8 to `<app data>/bug-reports/<YYYY-MM-DDTHH-MM-SS>[-N].txt` (UTC, file-safe
timestamp; `-N` numbers a second dump in the same second instead of
overwriting the first), creating the directory when missing, and returning the
absolute file
path as a string. The command SHALL NOT create a `TextEntry`, touch history or
audio, or modify the clipboard. An I/O failure SHALL be reported as
`type: "storage"` with code `report.save_failed`.

#### Scenario: Source is dumped for a bug report

- GIVEN a preview text containing an unreadable character
- WHEN the frontend invokes `save_preview_source` with that text
- THEN the file exists under `<app data>/bug-reports/`, its content equals the text verbatim, the returned path is absolute, and `get_entries` still returns the same entries

