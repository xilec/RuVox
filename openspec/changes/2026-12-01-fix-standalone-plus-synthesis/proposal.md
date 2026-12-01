## Why

A text that contains a literal `+` between words — a diff notation, a math
expression, a version range — could not be narrated at all: TeraTTS failed the
whole generation with «word count changed during preparation: 20 -> 21».

TeraTTS reads a `+` as the stress mark its own frontend writes before a stressed
vowel, so the character is part of the model alphabet and the pipeline never
reads it aloud. The engine also strips every `+` from a word when it aligns its
timestamps, which is why a standalone `+` left the prepared text one word longer
than the source and the guard rejected the chunk.

Two defects came out of that incident: the pipeline lets a punctuation `+`
reach an engine at all, and the engine turns a highlight-alignment problem into
a lost recording — a run that already synthesized minutes of audio fails at the
last step because one word had no counterpart.

## What Changes

- `text-pipeline` "Operators and special symbols": the leftover-symbol phase
  reads a `+` that survived every earlier phase as «плюс» (one reading per sign,
  so `++` reads «плюс плюс»), keeping only the explicit stress mark of a
  dictionary reading (`М+осква`) — resolved by looking the token up in the
  dictionary, because an expression (`а+а`) has exactly the same shape. The
  invariant grows: a narration text reaches an engine without a stray `+`.
- `teratts-engine` "Approximate word timestamps": a prepared token made only of
  `+` is dropped before the word counts are compared (it is a stress mark that
  belongs to no word), and a count mismatch that no filter explains costs that
  chunk its word timestamps instead of failing the whole synthesis.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `text-pipeline`: the operator phase reads a lone `+`, keeps the dictionary
  stress mark, and the no-stray-delimiters invariant covers `+`.
- `teratts-engine`: the timestamp estimator tolerates a standalone stress mark
  and degrades a remaining mismatch to "this chunk has no highlights".

## Impact

- Affected specs: `text-pipeline`, `teratts-engine`.
- Affected code: `tts-normalize/src/pipeline/mod.rs` (the leftover-symbol pass,
  formerly `read_leftover_markup`), `tts-normalize/src/dictionary/mod.rs` (the
  stress-vowel predicate becomes crate-visible), `teratts/src/timestamps.rs`
  (prepared-word filter and the degraded path).
- User-visible: texts with `+` narrate instead of failing and the plus is spoken;
  a text that still trips the alignment keeps its audio and loses only the
  highlights of the affected sentence, with a log line naming the counts.

## Non-goals

- Reading `=` aloud in prose: it stays excluded, because a single `=` usually
  belongs to a mathematical formula, and the alphabet-gated engines already drop
  it without breaking the timestamp alignment.
- Teaching the timestamp estimator a partial alignment: a chunk either has a
  timeline for every word or none, so a degraded chunk highlights nothing rather
  than highlighting the wrong words.
- Any change to how a dictionary entry's `+` mark is stored or validated.
