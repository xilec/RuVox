## Why

GigaEdge's duration model predicts a per-token `speed` prosody label on a
five-level scale, and the model's prediction drifts with the text. Bounding the
prediction to `3..=4` (the previous change) kept a code-heavy line from running
away, but it also made the whole voice read slowly by default: the listener has
to raise the player speed for ordinary prose. The label is a synthesis input,
not content, so the engine should pin it instead of following the prediction.

## What Changes

- Set the `speed` prosody label to the fixed value `2` for every token of a
  voice that exposes the feature, bounded by `embedding_dims` so the value stays
  a valid label for the voice.
- Keep explicit `force_feature_label_dict` and `question_label_dict` overrides
  authoritative: they are applied after the fixed value, so a bundle can still
  pin a specific label.
- Add unit coverage for the fixed value, the `embedding_dims` bound, the forced
  override and a voice without a `speed` feature.
- Record the behavior in the `gigaedge-engine` spec and in `CHANGELOG.md`.

## Capabilities

### New Capabilities

<!-- None. This is a bounded adjustment of an existing engine. -->

### Modified Capabilities

- `gigaedge-engine`: the speed prosody-label requirement changes from a
  predicted-label clamp to a fixed default label.

## Impact

- `gigaedge/src/acoustic/prosody.rs` and its unit tests.
- No bundle format, ONNX graph, IPC or UI change; the output remains
  deterministic and the same length units apply.
- The whole narration gets faster than with the `3..=4` clamp; the speed no
  longer varies with the model's prediction.

## Non-goals

- A user-facing speed slider or a new bundle setting.
- Re-chunking or re-punctuating code-heavy fragments.
- Changing the `length_scale` input or the fixed `noise_scale` /
  `noise_scale_w` values.
