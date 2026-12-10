## ADDED Requirements

### Requirement: Speed prosody label bounding

The engine SHALL bound the predicted `speed` prosody label before it is passed
to `full_text.onnx`. When the voice exposes a `speed` feature, the predicted
label SHALL be clamped to the inclusive range `3..=4`, further bounded by that
feature's `embedding_dims` so the value stays a valid label for the voice. A
voice without a `speed` feature SHALL be unaffected. The clamp SHALL apply only
to the model prediction: an explicit `force_feature_label_dict` value or a
`question_label_dict` value for `speed` SHALL remain authoritative and MUST be
applied after the clamp. Other prosody features are not bounded.

#### Scenario: Fast prediction is raised to the lower bound

- GIVEN a voice whose `speed` feature has five labels
- AND a token whose `speed` argmax is `0`, `1` or `2`
- WHEN the prosody labels are built
- THEN every marked symbol of that token carries the label `3`

#### Scenario: Labels inside the bound are preserved

- GIVEN a voice whose `speed` feature has five labels
- AND a token whose `speed` argmax is `3` or `4`
- WHEN the prosody labels are built
- THEN the token keeps its predicted label

#### Scenario: Explicit speed override wins

- GIVEN a voice whose `force_feature_label_dict` sets `speed` to `1`
- WHEN the prosody labels are built from a token whose argmax is `0`
- THEN the token carries the label `1`, not the clamped `3`

#### Scenario: Voice without speed is unchanged

- GIVEN a voice whose `feature_names` do not contain `speed`
- WHEN the prosody labels are built
- THEN the other feature labels keep their predicted values and no clamp is
  applied
