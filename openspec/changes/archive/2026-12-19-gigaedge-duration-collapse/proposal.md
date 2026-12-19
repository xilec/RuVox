## Why

The GigaEdge engine read the CTC paragraph reported by the user at about
15 vowels/s instead of the usual 5.9: every acoustic symbol got one frame, so
the speech became unintelligible. The duration predictor inside
`full_text.onnx` collapsed because its global BERT conditioning vector became
large for that chunk (the final BERT GRU state sits at the tanh saturation
limit and changes sign with punctuation). The same chunk's normal variants read
at 2.5–2.8 frames per position, while the collapsed one averaged 1.0–1.5.

The paragraph chunker currently allows up to 700 characters per acoustic start,
whereas the upstream sentence mode used a 180-character measure; a long chunk
makes the unstable conditioning easier to hit. A shorter piece can still
collapse, so lowering the limit or reverting to sentence chunking would not
remove the class.

## What Changes

- After `full_text`, the engine SHALL check the duration output of a
  multi-symbol chunk; a chunk of at least 16 symbols averaging below 2.0
  frames per position SHALL be treated as a collapsed prediction.
- For a collapsed chunk the engine SHALL retry `full_text` with `bert_emb`
  scaled by the first scale in a fixed descending sequence (`0.9` down to
  `0.0`) that produces a non-collapsed duration output. `text_emb` from
  `text_qf0` stays unchanged; only the global BERT conditioning in
  `full_text` is adjusted.
- If no scale recovers, the engine SHALL keep the attempt with the largest
  average and log a warning; a failed recovery SHALL NOT fail a valid text.
- Normal chunks SHALL keep the unchanged `full_text` call (scale `1.0`), so
  existing synthesis output and determinism stay as they are.
- Regression coverage: a bundle-gated tempo test with the reported paragraph
  and a fixture, plus unit tests for the collapse predicate.

## Capabilities

### New Capabilities

### Modified Capabilities

- `gigaedge-engine`: acoustic duration prediction detects and recovers from
  the one-frame collapse before the length regulator runs.

## Non-goals

- Changing the model bundle, its graphs, or its weights.
- Changing the paragraph chunker limits or reverting paragraph mode.
- Altering output for chunks whose duration prediction is normal.
- Restoring the upstream sentence chunking mode.

## Impact

- `gigaedge/src/acoustic/model.rs`: duration collapse check and scaled-BERT
  retry.
- `gigaedge/tests/tempo.rs` and `gigaedge/tests/fixtures/tempo/collapsed-duration.md`:
  regression test for the reported paragraph.
- `openspec/specs/gigaedge-engine/spec.md`: new requirement.
- `CHANGELOG.md`: `[Unreleased]` note.
