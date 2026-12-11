## MODIFIED Requirements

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

#### Scenario: oversized preview input is normalized when Piper is active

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

## ADDED Requirements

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
