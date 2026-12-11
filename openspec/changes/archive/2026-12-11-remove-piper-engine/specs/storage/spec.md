## REMOVED Requirements

### Requirement: History File Schema
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Audio File Storage
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Legacy WAV to Opus Migration
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Config File Schema
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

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
