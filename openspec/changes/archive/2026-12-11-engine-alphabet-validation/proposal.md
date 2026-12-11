## Why

The pipeline can still emit a character the active engine's text frontend does
not know. Every engine then drops it silently: the neighbours glue together and
a symbol the user can see in the source disappears from the audio. The slash fix
in `fix-normalization-readings` removed one source of such characters, but the
class of bug stays: a stray `|`, an exotic dash, a symbol no dictionary entry or
operator covers reaches the engine and vanishes without a trace.

The preview dialog is the last place where the user sees the normalized text
before synthesis, and it shows that text unvalidated. A user who hears the
glued words has no artifact to report: the source, the engine and the exact
character are gone. This change makes the dialog ask the active engine whether
it can read the result: the dialog names the offending character and its place
in the source instead of showing the text, blocks synthesis, and offers a
one-click bug report.

## What Changes

- **Engine text-readability probe** — an engine with a model alphabet answers
  whether its frontend can read a string and names the first character it would
  drop. The answer comes from the engine's own table (Silero Native's bundle
  `frontend.json`, TeraTTS's indexer, GigaEdge's voice
  `supported_characters`), never from a copy in the app. Piper (eSpeak) and
  the Python sidecar answer "unknown": the app has no alphabet for them.
- **`preview_normalize` result** — the response gains
  `unreadable: { character, codepoint, char_index, source_line,
  source_column, source_snippet } | null` next to `normalized`. The normalized
  text is still returned, so an edit that removes the character returns the
  dialog to the text state.
- **Preview dialog** — when the result is unreadable the right pane shows an
  error card (character, code point, 1-based source line and column, snippet)
  and "Синтезировать" stays disabled.
- **Report actions** — the card offers «Скопировать промпт ошибки» (dumps the
  source verbatim to a report file and copies an English bug prompt with the
  engine, character, position and the file path) and «Сообщить об ошибке»
  (opens the upstream new-issue form prefilled with the same facts).
- **`save_preview_source` command** — writes the source text verbatim into
  `<app data>/bug-reports/<timestamp>.txt` and returns the absolute path; it
  never creates an entry or touches history.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `preview-dialog`: the normalized pane gains the unreadable-character state,
  the synthesize button is blocked in that state (regeneration keeps its
  confirm enabled — the stored text cannot be edited there), and the error card
  offers the two report actions.
- `tts-engine`: the engine contract gains the text-readability probe.
- `ipc-commands`: `preview_normalize` gains the `unreadable` field, drops the
  former Piper-only 100 000-codepoint rejection (input of any length is
  normalized for every engine), and the new
  `save_preview_source` command appears.

## Impact

- Crates: `teratts`, `silero-native`, `gigaedge` (expose the probe from their
  own table), `src-tauri` (the app-level trait method, switcher delegation,
  `preview_normalize` shape, the report file command).
- Frontend: `PreviewDialog.tsx`, `src/lib/tauri.ts`, `src/i18n/{ru,en}.ts`,
  tests.
- Docs: `CHANGELOG.md`, `docs/user-guide.md` (a new dialog state and two menu
  actions).
- Not in scope: a guard inside the synthesis path itself — an entry queued
  without the dialog is normalized and synthesized exactly as today; extending
  the Python sidecar protocol with its alphabet; highlighting the offending
  character in the left pane (the card names the position, the user finds it).
