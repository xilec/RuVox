## REMOVED Requirements

### Requirement: Shared IPC Types
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Text Ingestion Commands
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Normalization Preview Command
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Synthesis Cancellation Command
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Engine Availability Command
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Piper Voice Download Command
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Voice Download Events
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Synthesis voice follows the active engine
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Piper voice auto-download on synthesis
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Generation Parameters Snapshot
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: User Dictionary Commands
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Pronunciation Preview Command
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

### Requirement: Available engines exclude Piper
The availability response SHALL NOT expose a `piper` entry, and the config response SHALL NOT carry `piper_voice` as a selectable field. Legacy `piper` values in stored data SHALL remain deserializable.

#### Scenario: availability probe omits Piper
- **WHEN** the application probes available engines
- **THEN** the response contains only Silero, Silero Native, TeraTTSv2 and GigaEdge entries

### Requirement: Shared IPC Types (Piper retired)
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
  teratts_voice: string;           // default "ru_m5"
  gigaedge_voice: string;         // default "voice_2"
  language: string;                // "ru" (default) | "en"
}
```

#### Scenario: TextEntry round-trips through get_entries
- GIVEN an entry persisted in storage with `format`, `display_mode` and `html_source` set
- WHEN the frontend calls `invoke("get_entries")`
- THEN each entry serializes with the field names above, `status`, `format` and `display_mode` as lowercase strings or null, and `html_source` as a string or null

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

### Requirement: Text Ingestion Commands (Piper retired)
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

### Requirement: Normalization Preview Command (Piper retired)
The system SHALL provide `preview_normalize(text)` returning
`{ normalized: string }` — the output of the Rust normalization pipeline
(char-mapping discarded) without persisting any entry or touching storage.
A pipeline task panic is reported as `type: "internal"`. No length-based
rejection applies: input of any length is normalized regardless of the active
TTS engine.

#### Scenario: preview returns normalized text without side effects
- GIVEN raw text containing English identifiers
- WHEN the frontend invokes `preview_normalize`
- THEN the response is `{ normalized: "<pipeline output>" }` and no new entry appears in `get_entries`

#### Scenario: oversized preview input is normalized when Silero is active
- GIVEN the active TTS engine is Silero
- WHEN the frontend invokes `preview_normalize` with text longer than 100 000 codepoints
- THEN the response is `{ normalized: "<pipeline output>" }` for the whole input

### Requirement: Synthesis Cancellation Command (Piper retired)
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

### Requirement: Engine Availability Command (Piper retired)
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
  silero: EngineAvailability;
  silero_native: EngineAvailability;
  teratts: EngineAvailability;
  gigaedge: EngineAvailability;
}
```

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

### Requirement: Piper Voice Download Command (Piper retired)
The requirement SHALL apply to the remaining selectable engines only; legacy `piper` values are read-only and never selectable.

#### Scenario: no Piper path remains
- **WHEN** this capability is used after Piper removal
- **THEN** only the remaining engines are selectable and legacy `piper` values are read-only

### Requirement: Voice Download Events (Piper retired)
The requirement SHALL apply to the remaining selectable engines only; legacy `piper` values are read-only and never selectable.

#### Scenario: no Piper path remains
- **WHEN** this capability is used after Piper removal
- **THEN** only the remaining engines are selectable and legacy `piper` values are read-only

### Requirement: Synthesis voice follows the active engine (Piper retired)
The voice passed to the TTS engine during synthesis SHALL be selected by the
engine **active at synthesis time** (`EngineSwitcher.kind()`), not by the
Silero Native → `UIConfig.speaker`. This matters whenever the startup
fallback serves a different engine than the config names (e.g.
session): the fallback engine SHALL receive its own voice id.

#### Scenario: no Piper path remains
- **WHEN** this capability is used after Piper removal
- **THEN** only the remaining engines are selectable and legacy `piper` values are read-only

### Requirement: Piper voice auto-download on synthesis (Piper retired)
voice catalog and retry the synthesis once. The auto-download SHALL emit the
`voice_download_*` events so the user sees a progress notification instead
of a silent stall; only a failed download (or a failed retry) surfaces an
fallback session (persisted config naming a Silero engine) is covered too.
Auto-download does not apply to the Silero engines — their voices ship with
the engine.

#### Scenario: no Piper path remains
- **WHEN** this capability is used after Piper removal
- **THEN** only the remaining engines are selectable and legacy `piper` values are read-only

### Requirement: Generation Parameters Snapshot (Piper retired)
On every successful synthesis the system SHALL record a `generation` snapshot on the entry describing the parameters that produced the current audio, and SHALL increment the entry's `generation_count` by one. The snapshot SHALL contain:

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

### Requirement: User Dictionary Commands (Piper retired)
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

### Requirement: Pronunciation Preview Command (Piper retired)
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
