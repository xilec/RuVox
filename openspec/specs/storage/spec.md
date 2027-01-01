# Storage Specification

## Purpose

Covers the on-disk persistence layer of RuVox (`src-tauri/src/storage/`): the per-user cache directory layout, the `history.json` entry store, the `config.json` application configuration, synthesized audio files (`{uuid}.opus`), word-level timestamp files (`{uuid}.timestamps.json`), the legacy WAV-to-Opus migration, and cache hygiene (orphan sweep and size-based eviction).
## Requirements
### Requirement: Cache Directory Layout

The system SHALL store persistent data under two per-user roots: a **data root**
holding `history.json` and `audio/`, and a **config root** holding `config.json`:

```
<data_root>/
├── history.json                         # Versioned list of TextEntry records
└── audio/
    ├── {uuid}.opus                      # Ogg-Opus audio (32 kbps VOIP, mono)
    └── {uuid}.timestamps.json           # Word-level timestamps for the entry

<config_root>/
└── config.json                          # Application configuration (UIConfig)
```

The roots are platform-dependent:

- **Windows:** both roots coincide with `dirs::data_local_dir()/<bundle identifier>` (`%LOCALAPPDATA%\com.ruvox.app`). They MUST NOT coincide with the NSIS install dir (`%LOCALAPPDATA%\<productName>`) and MUST match the directory the NSIS uninstaller removes via its "Delete the application data" checkbox.
- **Other platforms:** the data root is `dirs::data_local_dir()/ruvox` (e.g. `~/.local/share/ruvox/`) and the config root is `dirs::config_dir()/ruvox` (e.g. `~/.config/ruvox/`).

The storage service SHALL create each root and the `audio/` subdirectory on initialization if they do not exist.

#### Scenario: First launch creates the directory tree
- GIVEN neither the data root nor the config root exists
- WHEN the storage service is initialized
- THEN the data root with its `audio/` subdirectory and the config root exist on disk

#### Scenario: Default cache root location
- GIVEN no custom directories are configured
- WHEN the storage service is constructed with defaults
- THEN the data root is `%LOCALAPPDATA%\com.ruvox.app` on Windows and `~/.local/share/ruvox/` on Linux, and the config root is the same directory as the data root on Windows and `~/.config/ruvox/` on Linux

### Requirement: Playing Status Is Never Persisted

The status `"playing"` SHALL be a runtime-only state. Before writing `history.json`, the storage service SHALL normalize any entry in `"playing"` state to `"ready"`.

#### Scenario: Saving while an entry plays
- GIVEN an entry whose in-memory status is `"playing"`
- WHEN the history is persisted
- THEN the entry is written to `history.json` with status `"ready"`

### Requirement: Status Validation on Load

On load, the storage service SHALL reconcile each entry's status with the files actually present in `audio/` and SHALL persist the history again if any entry was modified:

- An entry with status `"processing"` and no `audio_path` SHALL be reset to `"pending"` (the process that was synthesizing it no longer exists).
- An entry with status `"ready"` and no `audio_path` SHALL be reset to `"pending"`.
- An entry whose `audio_path` file is missing SHALL have its audio metadata (`audio_path`, `timestamps_path`, `duration_sec`, `audio_generated_at`, `generation`) cleared; if its status was `"ready"`, it SHALL be reset to `"pending"`.
- An entry whose `audio_path` file exists but whose status is not `"ready"` SHALL be set to `"ready"`.

#### Scenario: Interrupted synthesis is reset
- GIVEN a persisted entry with status `"processing"` and null `audio_path`
- WHEN the history is loaded
- THEN the entry status becomes `"pending"` and the corrected history is saved

#### Scenario: Ready entry with missing audio file
- GIVEN a persisted entry with status `"ready"` whose `audio_path` file does not exist in `audio/`
- WHEN the history is loaded
- THEN the entry status becomes `"pending"` and its audio metadata fields, including `generation`, are null

#### Scenario: Audio file present but status not ready
- GIVEN a persisted entry with status `"pending"` whose `audio_path` file exists in `audio/`
- WHEN the history is loaded
- THEN the entry status becomes `"ready"`

### Requirement: Corrupted History Recovery

If `history.json` cannot be parsed as JSON, the storage service SHALL rename it to `history.json.bak` and start with an empty history. If `history.json` cannot be read at all, the service SHALL log a warning and start with an empty history. If the persisted `version` is newer than the supported version, the service SHALL log a warning and load the entries anyway.

#### Scenario: Corrupted history file
- GIVEN a `history.json` containing invalid JSON
- WHEN the storage service is initialized
- THEN the service starts with an empty history and a `history.json.bak` backup exists next to the original

#### Scenario: Newer schema version
- GIVEN a `history.json` whose `version` is greater than the supported `1`
- WHEN the storage service is initialized
- THEN the entries are loaded and a warning is logged

### Requirement: Atomic UTF-8 Writes

The storage service SHALL write `history.json`, `config.json`, and timestamp files atomically: write to a sibling `.tmp` file, then rename over the target. All JSON files SHALL be UTF-8 without BOM, with Cyrillic characters written unescaped.

#### Scenario: Atomic history write
- GIVEN any state change that persists history
- WHEN the file is written
- THEN the content first lands in a temporary file and is renamed over `history.json`, so a crash cannot leave a truncated target

#### Scenario: Cyrillic text is stored unescaped
- GIVEN an entry whose `original_text` contains Cyrillic characters
- WHEN the history is persisted
- THEN the JSON file contains the Cyrillic text verbatim (no `\uXXXX` escapes) in UTF-8 without BOM

### Requirement: Word Timestamps File

The system SHALL store word-level timing information per entry as `audio/{uuid}.timestamps.json`, produced by the TTS subprocess and used by the frontend to highlight words during playback:

```typescript
interface Timestamps {
  words: WordTimestamp[];
}

interface WordTimestamp {
  word: string;                    // Normalized word as spoken by the TTS engine
  start: number;                   // Start time in seconds (relative to audio start)
  end: number;                     // End time in seconds
  original_pos: [number, number];  // [start, end] character offsets in original_text
}
```

`original_pos` SHALL map each spoken word to a character range in the pre-normalization `original_text` string, so the UI can highlight the source text while the normalized text is being spoken. Multiple normalized words MAY map to the same `original_pos` range (e.g. `getUserData` → `["гет", "юзер", "дата"]`). `timestamps_path` SHALL store the filename only. Loading timestamps for an entry with no `timestamps_path` or a missing file SHALL return no timestamps.

#### Scenario: Timestamps round-trip
- GIVEN an entry with synthesized audio
- WHEN word timestamps are saved and then loaded for that entry
- THEN each word preserves its `word`, `start`, `end`, and `original_pos` values, with `original_pos` serialized as a 2-element JSON array

#### Scenario: Loading without timestamps
- GIVEN an entry whose `timestamps_path` is null or points at a missing file
- WHEN timestamps are loaded for that entry
- THEN no timestamps are returned and no error is raised

### Requirement: Entry CRUD

The storage service SHALL provide create, read, update, and delete operations over entries:

- Adding an entry SHALL strip a leading UTF-8 BOM from the text, assign a fresh UUID v4, set status `"pending"`, seed `title` from the text (see the title-seeding rule below), set `note` to `null`, and persist the history.
- Updating an entry SHALL replace the stored record and persist the history.
- Listing entries SHALL return them sorted by `created_at`, newest first.
- Deleting an entry SHALL remove its record, its audio file, and its timestamps file, then persist the history.

The title seeded on add SHALL be derived from `original_text` in the shared storage path used by every ingestion path (the UI commands and the tray alike): take the first line that yields something usable after stripping Markdown heading markers (`#`…`######`) and list bullets (`-`, `*`, `+`, `1.`, `1)`), collapse runs of whitespace to single spaces, trim, and cap at 200 Unicode scalar values; when nothing usable remains (empty or markup-only text), store `null`. The stored title SHALL NOT be rewritten later by the derivation — once set, it is the user's title until edited or cleared.

#### Scenario: BOM is stripped on add
- GIVEN text that starts with the UTF-8 BOM character `﻿`
- WHEN the entry is added
- THEN `original_text` is stored without the BOM

#### Scenario: Title is seeded from the first usable line
- GIVEN text that starts with `## Установка` followed by the body
- WHEN the entry is added through the storage service
- THEN `title` is `"Установка"` and `note` is `null`, and the title persists across a reload

#### Scenario: Nothing usable stores no title
- GIVEN text that is whitespace-only or consists only of Markdown marks (`#`, `-`, `1.`)
- WHEN the entry is added
- THEN `title` is `null`

#### Scenario: The title is capped at 200 characters
- GIVEN a first line longer than 200 characters
- WHEN the entry is added
- THEN the stored title has at most 200 characters and no trailing whitespace

#### Scenario: Every ingestion path seeds the title
- GIVEN the tray clipboard path (`add_entry`) and the UI path (`add_text_entry`)
- WHEN either adds an entry
- THEN both go through the shared storage add path and store the derived title

#### Scenario: Entries are listed newest first
- GIVEN two entries created one second apart
- WHEN all entries are listed
- THEN the more recently created entry comes first

#### Scenario: Deleting an entry removes its files
- GIVEN a ready entry with audio and timestamps files on disk
- WHEN the entry is deleted
- THEN the entry is gone from history and both files are removed from `audio/`

### Requirement: Audio-Only Deletion

The system SHALL support deleting only an entry's audio and timestamps files while keeping the text entry: the entry's `audio_path`, `timestamps_path`, `audio_generated_at`, `duration_sec`, and `generation` SHALL be cleared and its status reset to `"pending"`. `generation_count` and `was_regenerated` SHALL be preserved.

#### Scenario: Regeneration frees old audio
- GIVEN a ready entry with audio and timestamps files on disk
- WHEN audio-only deletion runs for that entry
- THEN the entry remains in history with status `"pending"` and null audio fields, `generation` is null, both files are removed

#### Scenario: Generation count survives audio deletion
- GIVEN a ready entry with `generation_count` set to 2
- WHEN audio-only deletion runs for that entry
- THEN the entry still has `generation_count` equal to 2 and `was_regenerated` unchanged

### Requirement: Orphan Sweep

The system SHALL remove files in `audio/` that are referenced by no entry (neither as `audio_path` nor as `timestamps_path`). Files modified within a 60-second grace window SHALL be preserved to avoid racing with in-flight synthesis whose output is on disk but not yet recorded in `history.json`.

#### Scenario: Orphan file is removed
- GIVEN an aged file in `audio/` referenced by no entry
- WHEN the orphan sweep runs
- THEN the file is deleted and the reclaimed bytes are reported

#### Scenario: Recent file survives the sweep
- GIVEN a file in `audio/` modified seconds ago and referenced by no entry
- WHEN the orphan sweep runs
- THEN the file is preserved

### Requirement: Size-Based Eviction

The system SHALL evict entries oldest-first until the cumulative on-disk size of all entries' audio and timestamps files fits a target byte limit. A target of `0` SHALL disable eviction (no-op). Entries currently `"processing"` SHALL be skipped. With `delete_texts = false` only the audio and timestamps files are removed and the entry is reset to `"pending"`; with `delete_texts = true` the entry SHALL be removed from `history.json` entirely.

#### Scenario: Oldest entries are evicted first
- GIVEN three ready entries whose combined file size exceeds the target
- WHEN size-based eviction runs with `delete_texts = false`
- THEN the oldest entries lose their audio files and are reset to `"pending"` until the total fits, while the newest keeps its audio

#### Scenario: Zero target disables eviction
- GIVEN a ready entry with audio on disk
- WHEN eviction runs with target `0`
- THEN nothing is removed

#### Scenario: Processing entries are protected
- GIVEN an entry in `"processing"` status that is the oldest candidate
- WHEN size-based eviction runs
- THEN that entry's audio is not touched

### Requirement: Startup Cache Cleanup

On app startup, after the WAV-to-Opus migration completes, the system SHALL run a cache cleanup consisting of the orphan sweep followed by size-based eviction toward `max_cache_size_mb` (converted to bytes), always with `delete_texts = false` — automatic deletion of texts SHALL NOT happen without an explicit user gesture. Migration SHALL finish before the sweep so freshly-renamed `.opus` files are already linked to their entries.

#### Scenario: Startup cleanup keeps texts
- GIVEN an aged orphan file and entries whose total size exceeds `max_cache_size_mb`
- WHEN startup cleanup runs
- THEN the orphan is removed, the oldest entries' audio is evicted, and every text entry remains in `history.json`

### Requirement: Backwards Compatibility

The on-disk format originated in the earlier PyQt implementation of RuVox, and
existing user files SHALL keep working without migration: fields added later
use serde defaults so older JSON parses cleanly, and fields that no longer
exist in the current schema SHALL be silently ignored on read.

Entries written before `display_mode` existed SHALL load with
`display_mode: null`; no migration SHALL rewrite the stored entries. Their
allowed views and effective display mode follow the source-format
derivation and render-time clamping defined by the text-display spec,
"Display mode switching"; the storage layer only defaults the missing
field to `null`.

#### Scenario: PyQt-era history file loads
- GIVEN a `history.json` written by the pre-Tauri build (including a legacy `.wav` `audio_path` and no `was_regenerated` field)
- WHEN the storage service is initialized
- THEN the entries load successfully with missing fields defaulted

#### Scenario: Unknown config keys are ignored
- GIVEN a `config.json` containing keys not present in the current `UIConfig` schema
- WHEN the configuration is loaded
- THEN it parses successfully and the unknown keys are dropped

### Requirement: Atomic Conditional Update

The storage service SHALL provide a compare-and-set update operation over a
single entry: given an entry id, a predicate, and a mutation, it SHALL acquire
the entry map's write lock, evaluate the predicate against the current entry,
and — only when the predicate returns `true` — apply the mutation and persist,
all under that single lock hold. The predicate check and the mutation SHALL NOT
be separated by a release of the write lock.

The operation SHALL return `true` when the entry existed and the predicate
matched (the mutation was applied). It SHALL return `false` and change nothing
when the entry is absent or the predicate rejected it.

This operation SHALL be the mechanism used by status transitions that decide on
the basis of the entry's current status (entry cancellation, and the
stale-completion guards for synthesis ready/error), so a concurrent
read-decide-write cannot persist a stale entry clone over a transition that
already applied.

This operation SHALL also be the mechanism used for single-field metadata edits (title and note), so saving a title while a synthesis completion lands cannot persist a stale clone that reverts the completion.

#### Scenario: metadata edit does not revert a concurrent completion
- GIVEN an entry being synthesized
- WHEN a title edit applies through the conditional update while the completion transitions the entry to `ready`
- THEN the persisted entry carries both the new title and the completed status/audio fields

#### Scenario: predicate accepts applies the mutation
- GIVEN an entry whose status the predicate accepts
- WHEN the conditional update is invoked with a mutation
- THEN the mutation is applied, the history is persisted, and the operation returns `true`

#### Scenario: predicate rejects changes nothing
- GIVEN an entry whose status the predicate rejects
- WHEN the conditional update is invoked with a mutation
- THEN the entry is unchanged, the history is not modified for this update, and the operation returns `false`

#### Scenario: absent id is a no-op
- GIVEN no entry with the given id
- WHEN the conditional update is invoked
- THEN nothing is written and the operation returns `false`

#### Scenario: concurrent status transition cannot regress a completed entry
- GIVEN an entry mid-transition (e.g. `processing`) and two callers racing: one applies a completion that flips it to `ready`, another cancels it back to `pending`
- WHEN both run the conditional update under the predicate `status in {processing, pending}`
- THEN only one transition is applied, the entry ends in exactly one status, and no stale clone overwrites the applied transition

### Requirement: Legacy Cache Layout Migration

On startup the system SHALL migrate the legacy single-root layout from
`dirs::cache_dir()/ruvox` (Linux) into the two-root layout when the legacy directory
exists. Migration SHALL be per-item over `audio/`, `config.json`, and
`history.json`: an item moves only when its destination does not already exist,
making the migration idempotent and tolerant of partially completed earlier runs.
Items SHALL move in the order audio, then config, then history, so entry validation
on load never observes a moved `history.json` against not-yet-moved audio. Each move
SHALL prefer `rename` and fall back to copy-then-delete-source across filesystems.
After migration the system SHALL remove the legacy directory when it is empty.
Per-item failures SHALL be logged and SHALL NOT prevent startup.

#### Scenario: Legacy layout migrates on first launch
- GIVEN `~/.cache/ruvox/` containing `history.json`, `config.json`, and `audio/`, and no new-layout files
- WHEN the storage service is initialized with default roots
- THEN all three items exist under the new roots, are gone from the legacy directory, and the legacy directory is removed

#### Scenario: Migration is idempotent
- GIVEN the new layout is fully populated and the legacy directory is absent
- WHEN the storage service initializes repeatedly
- THEN no files move and no errors are logged

#### Scenario: Partial migration completes on next launch
- GIVEN a previous run moved `history.json` but left `audio/` and `config.json` in the legacy directory
- WHEN the storage service initializes
- THEN the remaining items move to their new roots and previously migrated items stay untouched

#### Scenario: Migration failure does not prevent startup
- GIVEN a legacy item that cannot be moved (e.g. permission denied)
- WHEN the storage service initializes
- THEN the failure is logged, the unmoved item stays in the legacy directory, and the app starts normally with whatever reached the new roots

### Requirement: Corrupted Config Recovery

If `config.json` cannot be parsed as JSON, the storage service SHALL rename it to
`config.json.bak` and return the default configuration. If `config.json` cannot be
read at all, the service SHALL log a warning and return the default configuration.

#### Scenario: Corrupted config falls back to defaults with backup
- GIVEN a `config.json` containing invalid JSON
- WHEN the configuration is loaded
- THEN the default configuration is returned, the original file is preserved as `config.json.bak`, and no `config.json` remains at its original path until the next save

#### Scenario: Unreadable config returns defaults
- GIVEN a `config.json` that fails to read at the IO level
- WHEN the configuration is loaded
- THEN the default configuration is returned and a warning is logged

### Requirement: Graceful Startup Failure

When the storage service cannot be opened at startup (per-user directories
unresolvable, permissions denied, I/O error), the application SHALL NOT panic or
abort. It SHALL log a structured error entry with the underlying cause to the
application log, show the user a native error dialog with an actionable
Russian-language message (including the log directory location), and exit the
process cleanly with a non-zero exit code.

#### Scenario: Storage open failure is graceful
- GIVEN the storage service cannot be opened during startup (e.g. the per-user data directory cannot be created)
- WHEN the application starts
- THEN no panic message is produced, an error entry with the cause is written to the application log, a native error dialog in Russian names the problem and points to the log directory, and after it is dismissed the process exits with a non-zero exit code

### Requirement: Entry source annotation and asset folder

A `TextEntry` SHALL carry optional immutable fields `source_path`, `asset_mode`
(`hardlink` | `copy` | `absolute`) and `asset_dir`, plus a non-negative
`asset_fallback_count`. For file imports the backend SHALL create
`data/sources/<entry-id>/` with a snapshot of the source text and a
`manifest.json` mapping each authored image URL to a stored file, its method
(`hardlink` / `copy`) and a fallback flag; the entry records the folder name
and the number of fallback resources. All fields default to null/zero when
absent in `history.json`, so older files round-trip without a version bump.
Deleting an entry SHALL remove its asset folder.

#### Scenario: Hardlink import records its manifest

- GIVEN a file imported with hardlink mode and one referenced PNG
- WHEN ingestion prepares assets
- THEN the entry has `asset_mode: "hardlink"`, an asset folder with a manifest
  entry for that URL, and a fallback count of 0 when linking succeeded

#### Scenario: Legacy entry loads without asset fields

- GIVEN a `history.json` whose entries lack all new keys
- WHEN the application loads the history
- THEN the entries deserialize with null asset fields and a zero fallback count

### Requirement: Import mode configuration

`UIConfig` SHALL carry `import_asset_mode` with values `hardlink` (default),
`copy` and `absolute`; unknown values SHALL canonicalize to `hardlink` on load
and on patch. The value applies to new file imports only and SHALL NOT rewrite
assets of existing entries.

#### Scenario: Default mode is hardlink

- GIVEN a fresh configuration and an imported Markdown file
- WHEN no mode was ever chosen
- THEN the entry records `hardlink` mode

### Requirement: Legacy Piper values remain readable
The config and history schemas SHALL keep accepting `piper` as a legacy engine id for stored entries and their audio references. New synthesis SHALL NOT select Piper, and `piper_voice` SHALL be ignored on load. No user data file SHALL be rewritten by this change.

#### Scenario: old entry stays playable
- **GIVEN** a history entry whose engine id is `piper` and whose audio file exists
- **WHEN** the application loads history and plays the entry
- **THEN** the entry is displayed and its audio plays, while new synthesis uses a remaining engine

### Requirement: History File Schema (Piper retired)
The system SHALL persist the text entry queue to `history.json` as a versioned JSON document with schema version `1`:

```typescript
interface HistoryFile {
  version: number;          // Schema version. Starts at 1.
  entries: TextEntry[];
}

type EntryId = string;      // UUID v4, e.g. "550e8400-e29b-41d4-a716-446655440000"

type EntryStatus =
  | "pending"     // Waiting for TTS synthesis
  | "processing"  // TTS synthesis is running
  | "ready"       // Audio is synthesized and playable
  | "playing"     // Runtime-only: entry is currently playing. NEVER persisted.
  | "error";      // Synthesis failed

type TextFormat =
  | "plain"
  | "markdown"
  | "html";

type DisplayMode =
  | "rendered"    // Render the entry's source format in the viewer
  | "plain";      // Show the original text verbatim, markup included

type EntrySource =
  | "clipboard"
  | "file"
  | "url";

interface TextEntry {
  id: EntryId;
  original_text: string;
  normalized_text: string | null;       // Output of the Rust TTS pipeline
  status: EntryStatus;
  format: TextFormat | null;            // Immutable source format recorded at ingestion; null = not recorded
  display_mode: DisplayMode | null;     // Viewer display choice; null = never chosen (default view of the source format, verbatim for a plain source)
  html_source: string | null;           // Sanitized HTML for rendering; set only for HTML-ingested entries
  source: EntrySource | null;           // Where the text came from; null for legacy entries
  title: string | null;                 // Display title seeded at ingestion; null = derive from original_text (legacy / cleared)
  note: string | null;                  // Free-form user note; never part of the TTS input
  created_at: string;                   // Naive UTC timestamp, e.g. "2026-02-15T11:46:51.504055" (no TZ suffix)
  audio_generated_at: string | null;    // Naive UTC timestamp when audio file was written
  audio_path: string | null;            // Filename relative to audio/, e.g. "{uuid}.opus"
  timestamps_path: string | null;       // Filename relative to audio/, e.g. "{uuid}.timestamps.json"
  duration_sec: number | null;          // Audio duration in seconds
  was_regenerated: boolean;             // True if audio was re-synthesized at least once
  generation_count: number;             // Times audio was successfully baked (default 0); survives audio deletion
  generation: GenerationParams | null;  // Snapshot of the parameters that produced the current audio
  error_message: string | null;         // Human-readable error if status == "error"
}

interface GenerationParams {
  voice: string;                         // Engine-specific voice id actually used ("xenia", "ruslan", ...)
  sample_rate: number | null;            // Actual output sample rate of the rendered audio; null when unknown
  model: ModelParams | null;             // Model identity; null when the engine cannot report it cheaply
  app_version: string;                   // Application version at generation time
  code_block_mode: string | null;        // Code block narration mode actually applied: "brief" | "read"
  image_mode: string | null;             // Image narration mode actually applied: "skip" | "describe" | "describe_link"
  normalized_text_sha256: string | null; // sha256 of the normalized text used for this audio
  audio_codec: string | null;            // Codec of the stored file ("Ogg Opus" | "WAV")
  audio_bytes: number | null;            // Size of the stored audio file in bytes
}

interface ModelParams {
  sha256: string | null;             // Checksum where cheaply available (silero-native bundle manifest)
  bundle_version?: string | null;    // Bundle release version, when the engine reports one
  model_id?: string | null;          // Manifest model id, when the engine reports one
  upstream_revision?: string | null; // Upstream weights revision, when the engine reports one
}
```

Status, format and display-mode values SHALL serialize as lowercase strings. `format` SHALL be written once at ingestion and SHALL NOT be rewritten afterwards; the viewer's display choice lives in `display_mode`. `created_at` and `audio_generated_at` SHALL be stored as naive timestamps without a timezone suffix; both SHALL be generated from the UTC clock (`Utc::now().naive_utc()`), and readers treat the values as UTC. `audio_path` and `timestamps_path` SHALL store the filename only; the full path resolves as `<cache_root>/audio/{filename}`. All optional `TextEntry` fields SHALL default when absent from the JSON, so entries written by older builds keep parsing; a missing `format` SHALL default to `null`, meaning the viewer derives the source format from the content, and a missing `display_mode` SHALL default to `null`, meaning the viewer shows the default view of the source format (verbatim for a plain source); a missing `html_source` SHALL default to `null`, a missing `generation` SHALL default to `null`, a missing `generation_count` SHALL default to `0`, a missing `source` SHALL default to `null`, and missing `title` / `note` SHALL default to `null` (the viewer then derives the title from `original_text`, so legacy entries need no migration). `title` is seeded on add (see "Entry CRUD") and is never required; `note` is user metadata only and SHALL NOT be concatenated into `original_text` or fed to the synthesis pipeline. Snapshots written by earlier builds may carry a `read_operators` field; readers MUST ignore it, and re-saving the entry drops it. For HTML-ingested entries, `original_text` SHALL hold the extracted plain text (the TTS pipeline input) and `html_source` SHALL hold the sanitized markup.

#### Scenario: New entry is persisted
- GIVEN an empty history
- WHEN a new entry is added through the storage service without a source format
- THEN `history.json` contains a `version: 1` wrapper and the entry with status `"pending"`, a UUID v4 `id`, null audio fields, `format: null`, `display_mode: null`, `generation: null`, and `generation_count: 0`

#### Scenario: Entry written with UTC timestamp
- GIVEN a newly ingested entry
- WHEN the entry is persisted to `history.json`
- THEN its `created_at` is the current UTC time in naive form (no timezone suffix), independent of the machine's local timezone

#### Scenario: History round-trips through disk
- GIVEN an entry with `normalized_text` set, `format` set to `"html"`, `display_mode` set to `"plain"`, `html_source` set, and status `"ready"`
- WHEN the storage service is re-initialized against the same cache directory
- THEN the loaded entry has the same `normalized_text`, `format`, `display_mode`, `html_source`, and field values as before the restart

#### Scenario: Display mode is stored separately from the source format
- GIVEN an entry persisted with `format: "markdown"` and `display_mode: "plain"`
- WHEN the storage service is re-initialized against the same cache directory
- THEN the loaded entry keeps `format: "markdown"` and `display_mode: "plain"`

#### Scenario: Older entries without optional fields parse
- GIVEN a `history.json` entry that lacks `format`, `display_mode`, `html_source`, `normalized_text`, `audio_path`, `was_regenerated`, `generation`, `generation_count`, `source`, `title`, `note`, and other optional fields
- WHEN the history is loaded
- THEN the entry parses successfully with the missing fields defaulted (null / false / 0), including `display_mode`, `title` and `note` as `null`

#### Scenario: Generation snapshot round-trips
- GIVEN a persisted entry whose `generation` snapshot is set
- WHEN the storage service is re-initialized against the same cache directory
- THEN the loaded entry has the same snapshot values, including engine, voice, sample rate, model identity, and audio facts

#### Scenario: Legacy snapshot with read_operators parses
- GIVEN a `history.json` written by an earlier build whose `generation` snapshot contains `read_operators: true`
- WHEN the history is loaded
- THEN the entry parses successfully, the snapshot keeps its `code_block_mode` and other fields, and `read_operators` is not surfaced; re-saving the entry persists the snapshot without `read_operators`

#### Scenario: Ingestion source annotation round-trips
- GIVEN an entry ingested from a file, persisted with `source: "file"`
- WHEN the storage service is re-initialized against the same cache directory
- THEN the loaded entry still has `source: "file"`

#### Scenario: Title and note round-trip
- GIVEN an entry with `title: "Установка"` and `note: "вернуться к бенчмаркам"`
- WHEN the entry is saved and the storage service is re-initialized
- THEN the loaded entry keeps both values and `note` is not folded into `original_text` or `normalized_text`

#### Scenario: Legacy entry without title and note
- GIVEN a `history.json` entry written before #353 that has neither `title` nor `note`
- WHEN the history is loaded
- THEN both fields default to `null` and the entry remains usable; the viewer derives its title from `original_text`

#### Scenario: Snapshot records the image narration mode
- **GIVEN** a persisted entry whose `generation` snapshot carries `image_mode: "describe_link"`
- **WHEN** the storage service is re-initialized against the same cache directory
- **THEN** the loaded snapshot keeps `image_mode: "describe_link"`

#### Scenario: Older snapshot without image_mode parses
- **GIVEN** a `history.json` snapshot written before `image_mode` existed
- **WHEN** the history is loaded
- **THEN** the entry parses successfully and the snapshot `image_mode` is null

### Requirement: Audio File Storage (Piper retired)
The system SHALL store synthesized audio per entry as `audio/{uuid}.opus`, where `{uuid}` is the entry's `EntryId`. The file SHALL be an Ogg-Opus stream:

| Property | Value |
|----------|-------|
| Container | Ogg |
| Codec | Opus (RFC 6716, RFC 7845) |
| Channels | 1 (mono) |
| Bitrate | 32 000 bps (VOIP application) |
| Frame size | 20 ms |
| Pre-skip | Queried from the encoder's lookahead, scaled to 48 kHz output ticks |

#### Scenario: Saving audio returns the relative filename
- GIVEN an entry with id `550e8400-e29b-41d4-a716-446655440000`
- WHEN audio bytes are saved for the entry
- THEN the file `audio/550e8400-e29b-41d4-a716-446655440000.opus` exists and the returned filename is `550e8400-e29b-41d4-a716-446655440000.opus`

#### Scenario: Transcode failure keeps the WAV fallback
- GIVEN a synthesized `.wav` that fails Opus encoding
- WHEN the transcode step runs
- THEN the source `.wav` remains on disk so playback can still use it

#### Scenario: Silero Native 16-bit int WAV transcodes to Opus
- GIVEN a synthesis produced by the Silero Native engine (mono 16-bit int PCM at 24000 Hz)
- WHEN the Rust side transcodes it to Opus
- THEN the entry is stored as `.opus` (the source `.wav` is removed), `OpusHead` records 24000 Hz, and no "unsupported wav format" error is logged

#### Scenario: Native sample rate passes through without resampling
- GIVEN a synthesized mono WAV at a native rate (e.g. 48000 Hz)
- WHEN the Rust side transcodes it to Opus
- THEN the entry is stored as `.opus` and `OpusHead` records 48000 Hz, with no resampling step

#### Scenario: Other integer widths are still rejected
- GIVEN a synthesized mono WAV in a format outside the accepted set (e.g. 32-bit int PCM)
- WHEN the Rust side transcodes it to Opus
- THEN the transcode fails with an "unsupported wav format" error and the source `.wav` remains on disk

### Requirement: Legacy WAV to Opus Migration (Piper retired)
The requirement SHALL apply to the remaining selectable engines only; legacy `piper` values are read-only and never selectable.

#### Scenario: Legacy entry is migrated
- GIVEN an entry whose `audio_path` points at an existing `{uuid}.wav`
- WHEN the migration sweep runs
- THEN the entry's `audio_path` ends in `.opus`, the `.opus` file exists, and the source `.wav` is removed

#### Scenario: Legacy off-list-rate WAV is migrated
- GIVEN an entry whose `audio_path` points at an existing `{uuid}.wav` at an off-list rate (e.g. 22050 Hz)
- WHEN the migration sweep runs
- THEN the entry is migrated to `.opus` (resampled to the nearest native rate) and the source `.wav` is removed

#### Scenario: Migration is idempotent
- GIVEN all entries already reference `.opus` files
- WHEN the migration sweep runs
- THEN no entries are considered and no files are touched

#### Scenario: Missing source file does not abort the sweep
- GIVEN one entry referencing a missing `.wav` and another referencing an existing `.wav`
- WHEN the migration sweep runs
- THEN the missing one is skipped with a warning and the existing one is migrated

### Requirement: Config File Schema (Piper retired)
The `UIConfig` field table SHALL gain:

| Field | Type | Default | Meaning |
|-------|------|---------|---------|
| `language` | string | `"ru"` | UI language: `"ru"` / `"en"` |
| `teratts_voice` | string | `"ru_m5"` | TeraTTS voice id from the installed bundle manifest (`voices[].id`); `ru_m5` is the default |
| `gigaedge_voice` | string | `"voice_2"` | GigaEdge voice id from the installed bundle manifest (`voices[].id`); `voice_2` is the default |
| `english_reading` | string | `"auto"` | How Latin prose is read: `"auto"` / `"native"` / `"narrated"` |
| `reading_width` | string | `"narrow"` | Reading column width: `"narrow"` / `"wide"` |
| `reading_scale` | number | `100` | Reading text scale in percent, clamped to 80–200 |

Every existing defaulting/unknown-key/partial-update rule SHALL apply to the
new fields unchanged.

The `gigaedge_voice` field SHALL default to `"voice_2"` for a fresh config and
for a config that has no `gigaedge_voice` key; a persisted value SHALL be kept
on load and on save.

The `engine` field SHALL default to `"teratts"` for a fresh config and for a
config that has no `engine` key. A config that already carries an `engine`
value SHALL keep it on load and on save: storage never migrates a persisted
engine to the new default, so existing users stay on the engine they chose.

The `code_block_mode` field SHALL accept the values `"brief"` and `"read"`,
with `"brief"` as the default for fresh and partial configs. The legacy value
`"skip"` SHALL be accepted on load as an alias for `"brief"`; any other value
SHALL fall back to `"brief"`. The `read_operators` field SHALL NOT be part of
`UIConfig`; config files written by earlier builds that contain it MUST still
parse (the unknown key is ignored and dropped on the next save).

The `image_mode` field SHALL accept the values `"skip"`, `"describe"` and
`"describe_link"`, with `"describe"` as the default for fresh and partial
configs; any other value SHALL fall back to `"describe"` on load and when
applied through a `UIConfigPatch`.

The `english_reading` field SHALL accept the values `"auto"`, `"native"` and
`"narrated"`, with `"auto"` as the default for fresh and partial configs; any
other value SHALL fall back to `"auto"` on load and when applied through a
`UIConfigPatch`, so a config written by a newer build cannot put the pipeline
in an undefined state.

The `reading_width` field SHALL accept the values `"narrow"` and `"wide"`, with
`"narrow"` as the default for fresh and partial configs; any other value SHALL
fall back to `"narrow"` on load and when applied through a `UIConfigPatch`.

The `reading_scale` field SHALL be a percentage clamped to the inclusive range
80–200 both on load and when applied through a `UIConfigPatch`: values below 80
resolve to 80 and values above 200 resolve to 200. Values inside the range SHALL
be stored unchanged — storage does not snap them to the UI ladder
(80/100/125/150/175/200).

#### Scenario: Older config without language key
- **GIVEN** a `config.json` written by a pre-localization build (no `language` key)
- **WHEN** the configuration is loaded
- **THEN** it parses successfully with `language` defaulted to `"ru"`

#### Scenario: Language round-trips
- **GIVEN** a configuration with `language` set to `"en"`
- **WHEN** the configuration is saved and loaded again
- **THEN** the loaded value is `"en"`

#### Scenario: Persisted engine is not migrated
- **GIVEN** a `config.json` with `engine` set to `"silero_native"`
- **WHEN** the configuration is loaded and saved again
- **THEN** both the loaded and the saved value stay `"silero_native"` (no migration to the new `"teratts"` default)

#### Scenario: Config round-trips
- **GIVEN** a configuration with `speaker` `"xenia"` and `sample_rate` `48000`
- **WHEN** the configuration is saved and loaded again
- **THEN** the loaded values match the saved ones

#### Scenario: Older config without code_block_mode key
- **GIVEN** a `config.json` written by an earlier build with no `code_block_mode` key
- **WHEN** the configuration is loaded
- **THEN** it parses successfully with `code_block_mode` defaulted to `"brief"`

#### Scenario: Persisted read value stays read
- **GIVEN** a `config.json` with `code_block_mode: "read"`
- **WHEN** the configuration is loaded and saved again
- **THEN** the value stays `"read"` (no migration or coercion)

#### Scenario: Legacy skip value is aliased to brief
- **GIVEN** a `config.json` with `code_block_mode: "skip"`
- **WHEN** the configuration is loaded
- **THEN** `code_block_mode` resolves to `"brief"`

#### Scenario: Unknown code_block_mode value falls back to brief
- **GIVEN** a `config.json` with `code_block_mode: "loud"`
- **WHEN** the configuration is loaded
- **THEN** `code_block_mode` resolves to `"brief"`

#### Scenario: Older config without english_reading key
- **GIVEN** a `config.json` written by a build before this setting existed
- **WHEN** the configuration is loaded
- **THEN** it parses successfully with `english_reading` defaulted to `"auto"`

#### Scenario: Persisted english_reading round-trips
- **GIVEN** a `config.json` with `english_reading: "narrated"`
- **WHEN** the configuration is loaded and saved again
- **THEN** the value stays `"narrated"` (the capability of the active engine is
  not consulted by the storage layer and never rewrites it)

#### Scenario: Unknown english_reading value falls back to auto
- **GIVEN** a `config.json` with `english_reading: "bilingual"`
- **WHEN** the configuration is loaded
- **THEN** `english_reading` resolves to `"auto"`
- **AND** a `UIConfigPatch` carrying `"bilingual"` stores `"auto"` as well

#### Scenario: Config with read_operators parses
- **GIVEN** a `config.json` written by an earlier build containing `read_operators: false`
- **WHEN** the configuration is loaded
- **THEN** it parses successfully, all other fields keep their values, and saving drops the `read_operators` key

#### Scenario: Older config without teratts_voice key
- **GIVEN** a `config.json` written by a build before the TeraTTS engine existed
- **WHEN** the configuration is loaded
- **THEN** it parses successfully with `teratts_voice` defaulted to `"ru_m5"`

#### Scenario: TeraTTS voice round-trips
- **GIVEN** a configuration with `teratts_voice` set to `"eng_f5"`
- **WHEN** the configuration is saved and loaded again
- **THEN** the loaded value is `"eng_f5"` (the field accepts every id the bundle manifest ships, not a fixed set)

#### Scenario: Older config without gigaedge_voice key
- **GIVEN** a `config.json` written by a build before the GigaEdge engine existed
- **WHEN** the configuration is loaded
- **THEN** it parses successfully with `gigaedge_voice` defaulted to `"voice_2"`

#### Scenario: GigaEdge voice round-trips
- **GIVEN** a configuration with `gigaedge_voice` set to `"voice_1"`
- **WHEN** the configuration is saved and loaded again
- **THEN** the loaded value is `"voice_1"`

#### Scenario: Older config without reading typography keys
- **GIVEN** a `config.json` written by a build before the reading controls existed
- **WHEN** the configuration is loaded
- **THEN** it parses successfully with `reading_width` defaulted to `"narrow"` and `reading_scale` defaulted to `100`

#### Scenario: Unknown reading_width value falls back to narrow
- **GIVEN** a `config.json` with `reading_width: "huge"`
- **WHEN** the configuration is loaded
- **THEN** `reading_width` resolves to `"narrow"`
- **AND** a `UIConfigPatch` carrying `"huge"` stores `"narrow"` as well

#### Scenario: reading_scale clamps on load
- **GIVEN** a `config.json` with `reading_scale: 50`
- **WHEN** the configuration is loaded
- **THEN** `reading_scale` resolves to `80`
- **AND** a `config.json` with `reading_scale: 500` resolves to `200`

#### Scenario: reading_scale clamps through a patch
- **GIVEN** a stored configuration with `reading_scale: 100`
- **WHEN** a `UIConfigPatch` carrying `reading_scale: 25` is applied
- **THEN** the stored value is `80`
- **AND** a patch carrying `reading_scale: 900` stores `200`

#### Scenario: Reading typography round-trips
- **GIVEN** a configuration with `reading_width: "wide"` and `reading_scale: 150`
- **WHEN** the configuration is saved and loaded again
- **THEN** both values stay `"wide"` and `150`

#### Scenario: Older config without image_mode key
- **GIVEN** a `config.json` written by an earlier build with no `image_mode` key
- **WHEN** the configuration is loaded
- **THEN** it parses successfully with `image_mode` defaulted to `"describe"`

#### Scenario: Persisted image_mode round-trips
- **GIVEN** a `config.json` with `image_mode: "describe_link"`
- **WHEN** the configuration is loaded and saved again
- **THEN** the value stays `"describe_link"` (no migration or coercion)

#### Scenario: Unknown image_mode value falls back to describe
- **GIVEN** a `config.json` with `image_mode: "silent"`
- **WHEN** the configuration is loaded
- **THEN** `image_mode` resolves to `"describe"`
- **AND** a `UIConfigPatch` carrying `"silent"` stores `"describe"` as well

### Requirement: Serialized Config Updates

The storage service SHALL provide a config update operation that takes a
mutation closure over the current `UIConfig` and performs the whole
read-modify-write cycle - load `config.json`, apply the mutation, persist
atomically - under a single config write lock. The load and the persist of one
update SHALL NOT be separated by a release of that lock.

Two concurrent updates SHALL be serialized: the second one SHALL start from the
state the first one persisted, and neither SHALL write a file image built
before the other's update. The operation SHALL return the configuration it
persisted, including fields a concurrent writer already changed.

A whole-config save SHALL take the same lock, so it cannot interleave with an
update cycle. Callers that derive the new config from the stored one (the
`update_config` IPC command with its patch, `set_speed` with `speech_rate`)
SHALL use this operation instead of a `load_config` + `save_config` pair.

#### Scenario: concurrent patches of distinct fields both persist

- GIVEN a stored config and two writers patching different fields
- WHEN both updates run concurrently
- THEN both patches are present in `config.json` after both return, and the file carries no snapshot older than the last completed update

#### Scenario: a later update starts from an earlier in-flight update

- GIVEN a writer inside its update cycle, its mutation applied but not yet persisted
- WHEN a second update for another field runs meanwhile
- THEN the second update runs after the first persisted, its mutation sees the first writer's change, and the returned config carries both fields

#### Scenario: a bare save does not interleave with an update cycle

- GIVEN a writer inside its update cycle
- WHEN a whole-config save runs meanwhile
- THEN the save completes either before or after the cycle, never between its load and its persist

#### Scenario: an update that cannot persist surfaces the error

- GIVEN a config path that cannot be written
- WHEN an update runs
- THEN the operation returns an error and no partial file replaces the previous `config.json`

### Requirement: Persisted media keys setting

`UIConfig` SHALL persist `media_keys_enabled: bool`. Configs written before the
field existed SHALL deserialize with the value `true`. Persisting a config
without an explicit value SHALL write the field so the user's choice survives
the next launch.

#### Scenario: Legacy config adopts the enabled default

- GIVEN `config.json` contains no `media_keys_enabled` key
- WHEN the configuration is loaded
- THEN `media_keys_enabled` is `true`

#### Scenario: Disabled value survives a config round-trip

- GIVEN a config with `media_keys_enabled: false`
- WHEN it is saved and loaded again
- THEN `media_keys_enabled` is still `false`

### Requirement: Persisted important flag

`TextEntry` SHALL persist `important: bool`, defaulting to `false` when the key
is absent, so histories written before the flag existed keep parsing. The value
SHALL survive a save/load round-trip and SHALL NOT be rewritten by status
changes or regeneration.

`UIConfig` SHALL persist `important_entries_on_top: bool`, defaulting to `true`
for a fresh config and for a config that has no such key. The value SHALL
survive a config round-trip.

#### Scenario: Entry missing the flag defaults to false

- GIVEN a `history.json` entry without the `important` key
- WHEN the history is loaded
- THEN the entry parses with `important: false`

#### Scenario: Important flag survives a round-trip

- GIVEN an entry with `important: true`
- WHEN the history is saved and loaded again
- THEN the loaded entry still has `important: true`

#### Scenario: Legacy config adopts the enabled default

- GIVEN `config.json` contains no `important_entries_on_top` key
- WHEN the configuration is loaded
- THEN `important_entries_on_top` is `true`

#### Scenario: Disabled value survives a config round-trip

- GIVEN a config with `important_entries_on_top: false`
- WHEN it is saved and loaded again
- THEN `important_entries_on_top` is still `false`
