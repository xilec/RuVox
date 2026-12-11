## REMOVED Requirements

### Requirement: Speed prosody label bounding

**Reason**: The `3..=4` clamp is replaced by a fixed `speed` label. The clamp
made the voice skip its slow end on every text; the fixed label keeps the
default pace and still honors the per-voice `embedding_dims`.

**Migration**: No data or API migration. The `gigaedge-engine` capability gains
the `Fixed speed prosody label` requirement below; a voice without a `speed`
feature, an explicit `force_feature_label_dict` value and a
`question_label_dict` value keep their previous behavior.

## ADDED Requirements

### Requirement: Fixed speed prosody label

The engine SHALL set the `speed` prosody label before it is passed to
`full_text.onnx`. When the voice exposes a `speed` feature, every symbol of a
letter token SHALL carry the fixed label `2`, further bounded by that feature's
`embedding_dims` so the value stays a valid label for the voice. Rows that do
not belong to a letter (spaces, punctuation, pauses) are outside this
requirement. The model's predicted label SHALL be ignored for this feature. A
voice without a `speed` feature SHALL be unaffected. An explicit
`force_feature_label_dict` value or a `question_label_dict` value for `speed`
SHALL remain authoritative and MUST be applied after the fixed label. Other
prosody features are not bounded.

#### Scenario: Prediction is ignored

- GIVEN a voice whose `speed` feature has five labels
- AND a token whose `speed` argmax is any label from `0` to `4`
- WHEN the prosody labels are built
- THEN every symbol of that token carries the label `2`

#### Scenario: The fixed label respects embedding_dims

- GIVEN a voice whose `speed` feature has fewer than three labels
- WHEN the prosody labels are built
- THEN the token carries the largest valid label for that feature

#### Scenario: Explicit speed override wins

- GIVEN a voice whose `force_feature_label_dict` sets `speed` to `1`
- WHEN the prosody labels are built from a token whose argmax is `0`
- THEN the token carries the label `1`, not the fixed `2`

#### Scenario: Voice without speed is unchanged

- GIVEN a voice whose `feature_names` do not contain `speed`
- WHEN the prosody labels are built
- THEN the other feature labels keep their predicted values and no fixed
  `speed` label is applied
