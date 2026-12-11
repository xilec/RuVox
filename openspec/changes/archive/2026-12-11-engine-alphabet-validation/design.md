## Context

The pipeline ends with a `TextProfile` that only describes the engine's policy
(`Charset::Any` / `Charset::ModelAlphabet`), not its characters. The real
alphabet is instance data that differs per engine:

| Engine | Alphabet | Available | Shape |
|--------|----------|-----------|-------|
| Silero Native | bundle `frontend.json`, `symbols[3:]` plus `^` | after load | char set |
| TeraTTS | `unicode_indexer.json`, 65 536 entries | after load | indexer table |
| GigaEdge | voice `supported_characters` | after load | string |
| Piper | eSpeak frontend | statically | none |
| ttsd (Python) | model symbols | only inside Python | none in Rust |

The preview dialog is the last checkpoint before synthesis and has the source
text plus the pipeline's char mapping, so it can name both the character and its
place in the source.

## Decision 1: the engine answers, the app only maps

The check must not live in the pipeline: the pipeline knows the `TextProfile`,
not the loaded model, and hardcoding a copy of each alphabet in the app would
drift on the next bundle update.

The shared `StreamingEngine` contract (`tts-engine`) gains a method, next to
`text_profile`:

```rust
fn text_readability(&self, text: &str) -> TextReadability;
```

with `TextReadability { Readable, Unreadable { character, char_index }, Unknown }`
defined in `tts-contract` and a default `Unknown`, so Piper keeps the default and
the conformance suite compiles unchanged. Silero Native, TeraTTS and GigaEdge
override it from their own frontend data.

The app-level `TtsEngine` trait gains the same method for the command layer; each
adapter answers `Unknown` before the model is loaded and delegates otherwise,
and `EngineSwitcher` delegates to the live engine, the same pattern as
`model_info`.

Per-engine probe, derived from the frontend's own data:

- Silero Native: the frontend already walks the text char by char against
  `symbols_tail`; the probe reuses that walk and returns the first dropped char
  instead of only counting it.
- TeraTTS: `Indexer::supports` over the NFKD-normalized, lowercase text, with
  whitespace exempted (the frontend maps it to a space).
- GigaEdge: the parsed `Alphabet` (the voice's `supported_characters`), with
  separators treated the way the marked-text stage treats them.

`TextReadability::Unknown` when the model is not loaded. The probe never starts
a load: the preview must stay instant, and the engine being warm is the normal
case because the switcher spawns the initial warmup at startup.

## Decision 2: structured result, not a `CommandError`

`CommandError` carries a stable `code` and positional `params` for i18n. The
character position, code point and source snippet are data the dialog renders
and copies into a bug report; squeezing them into `params` would force the
dialog to re-derive structure. `preview_normalize` therefore returns
`PreviewNormalizeResult { normalized, unreadable }`, where `unreadable` is either
`null` or an object with `character`, `codepoint`, `char_index`, `source_line`,
`source_column` and `source_snippet`.

## Decision 3: position from the char mapping

`preview_normalization` already receives the `CharMapping` and currently
discards it. The unreadable character's index in the normalized string is a
character index; the mapping entry covering it gives the original character
range; the first character of that range is turned into a 1-based line and
column by counting characters in the source, and the snippet is a bounded window
of that source line (cut around the column, so a very long line cannot inflate
the issue URL). No new mapping logic: the same `CharMappingEntry` list that
positions the history highlight.

## Decision 4: whitespace is never reported

Every frontend normalizes whitespace itself and paragraph breaks belong to the
chunker; reporting `\n` would flag every multi-paragraph text. The engine probes
therefore skip whitespace before testing. `^`-marked and stress-marked
dictionary words stay the engine's own business — the probes mirror their
frontend's marking rules so a correctly marked word is readable.

## Decision 5: the report file lives under the app data directory

`save_preview_source` writes the text verbatim to
`<app data>/bug-reports/<timestamp>.txt` and returns the absolute path. It
never creates an entry: the preview has no storage side effects, and the file
is only an attachment for a bug report. The prompt and the prefilled issue body
carry the path, the engine id, the character with its code point, and the
position; the user attaches the file by hand because a URL cannot upload it.

## Risks

- **False positives block synthesis.** A probe that reports a character the
  engine actually reads is worse than no probe. Each engine's probe mirrors its
  frontend (lowercase, NFKD, whitespace, stress marks) and is pinned by a test
  with both readable and unreadable samples.
- **Cold start.** Before the model is warm the dialog allows synthesis exactly
  as today; the state is visible in the probe result (`Unknown`) and documented
  in the spec.
- **ttsd gap.** The Python sidecar gets no probe in this change; a sidecar user
  only sees the silent drop. Extending the protocol is a follow-up issue.
