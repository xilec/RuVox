## Context

`gigaedge::acoustic::prosody::make_labels` fills the `q_labels` tensor that
`full_text.onnx` consumes. One of its five columns is `speed`: `text_qf0`
predicts one of five labels per wordpiece, and the argmax is copied to every
marked symbol of that token. The duration model reads that label, so an
outlier near the fast end of the scale shortens a whole code-heavy line.

The shipped `voice.json` fixes only `loudness`. `speed` is free to take every
label, which produced a measured 7.18 vowel-groups/s on a long parity-test line
against 5.5-6.4 on the surrounding lines. Forcing a single label was rejected:
`speed=3` slowed that line to 6.01 but simultaneously sped the neighbouring
`cargo fmt` line from 5.04 to 5.46. Clamping to `[3,4]` lowered the long line
to 5.90 and kept the `cargo fmt` line at 4.89, without touching any other
engine input.

## Goals / Non-Goals

**Goals:**

- Bound the predicted `speed` label to `3..=4` before `full_text.onnx` sees it.
- Preserve the existing explicit overrides: `force_feature_label_dict` and
  `question_label_dict` still win after the clamp.
- Make the behavior unit-testable without an ONNX bundle.

**Non-Goals:**

- No new `voice.json` field, `EngineParams` field or UI control.
- No change to `length_scale`, `noise_scale`, `noise_scale_w`, chunking or the
  pause model.
- No changing other prosody features (`loudness`, `mean_f0`, `left_slope`,
  `right_slope`).
- No attempt to restore per-token emphasis that the clamp removes; slower and
  more even delivery is the accepted trade-off.

## Decisions

### Clamp after the argmax, before explicit overrides

`make_labels` currently writes the argmax for every feature first, then applies
`force_feature_label_dict`, then `question_label_dict`. The clamp is inserted
between the argmax loop and the forced-label loop. This makes it a bound on the
model's *prediction*, while a bundle or a question rule that explicitly names
`speed` still has the last word. Applying the clamp after the overrides would
silently rewrite intentional configuration; applying it only in the Rust
duration path would leave the same labels in the graph input.

### Range `3..=4`, with the upper bound derived from the embedding size

The constants are `MIN_SPEED_LABEL = 3` and `MAX_SPEED_LABEL = 4`. Both are
clamped to `embedding_dims[speed] - 1` so a voice with fewer speed classes
cannot receive an out-of-range label. A missing `speed` feature disables the
clamp entirely, which keeps the change inert for a voice that does not expose
that prosody dimension.

### Alternatives rejected

- **Fixed `speed=3`**: measured +8.3% speech rate on the adjacent `cargo fmt`
  line, because tokens that were already slow (label 3/4) got faster.
- **Fixed `speed=4`**: flattened the whole fragment, +25% duration on the
  fragment and +36% on the full message, and removed all fast/slow contrast.
- **Clamp `[2,3]`**: kept the fast line too fast (6.01 vowel-groups/s in the
  measured fragment) and did not address the outlier.
- **State transfer between chunks**: only changes the waveform; duration and
  word timings stay identical because the duration predictor runs before the
  flow/decoder state.
- **Re-chunking code-heavy paragraphs**: a separate behavior with its own
  text-planning risks; not needed once the label bound removes the outlier.

## Risks / Trade-offs

- **Flatter prosody** → accepted; the engine already targets fast narration
  over expressive delivery, and the bound keeps two of five levels rather than
  one.
- **A future voice with a different label scale** → the clamp is bounded by
  `embedding_dims`, and the constants are local to the GigaEdge acoustic
  module, so the behavior does not leak into other engines.
- **Tests can drift from the ONNX graph** → unit tests pin label values, while
  the bundle-gated engine suite still checks end-to-end synthesis; the change
  touches only the tensor fed to the graph, not the graph contract.
- **Slightly longer audio** → the measured trade-off is +12% on the whole
  measured chunk (26.3 s → 29.5 s); the fast line itself slows more (7.18 →
  5.90 vowel-groups/s), while its neighbour stays close to baseline (5.04 →
  4.89). The changelog calls the behavior out.

## Migration Plan

No migration. The change ships with the engine binary; existing bundles keep
their format and hashes. Rollback is a code revert; no stored data or cache key
depends on the label range.

## Open Questions

None.
