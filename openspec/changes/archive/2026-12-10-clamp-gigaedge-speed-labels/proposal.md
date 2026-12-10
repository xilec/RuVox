## Why

GigaEdge's duration model predicts a per-token `speed` prosody label on a
five-level scale. Some normalized technical fragments, especially long code
lists, get an extreme label and are read noticeably faster than their
neighbours; the listener hears an abrupt speed-up inside one paragraph. The
model exposes no user-facing speed control between the two voices, so the
engine has to bound this label itself.

## What Changes

- Clamp the predicted `speed` prosody label to the range `3..=4` before it is
  passed to `full_text.onnx`: extreme fast and slow predictions both collapse
  into the established slower range.
- Keep explicit `force_feature_label_dict` and `question_label_dict` overrides
  authoritative: they are applied after the clamp, so a bundle can still pin a
  specific label.
- Add unit coverage for both clamp boundaries and for a voice without a
  `speed` feature.
- Record the behavior in the `gigaedge-engine` spec and in `CHANGELOG.md`.

## Capabilities

### New Capabilities

<!-- None. This is a bounded adjustment of an existing engine. -->

### Modified Capabilities

- `gigaedge-engine`: the prosody-label derivation requirement gains the
  clamped `speed` range and the override precedence.

## Impact

- `gigaedge/src/acoustic/prosody.rs` and its unit tests.
- No bundle format, ONNX graph, IPC or UI change; the output remains
  deterministic and the same length units apply.
- Slightly slower GigaEdge narration on text whose predicted labels were below
  3, and slightly faster on text whose predicted labels were 5; the latter is
  unreachable in the shipped bundle because labels are 0..4.

## Non-goals

- Acoustic state transfer between paragraphs or sentences.
- A user-facing speed slider or a new bundle setting.
- Re-chunking or re-punctuating code-heavy fragments.
- Changing the `length_scale` input or the fixed `noise_scale` /
  `noise_scale_w` values.
