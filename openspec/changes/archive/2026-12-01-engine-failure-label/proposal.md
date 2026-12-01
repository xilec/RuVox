## Why

An entry that failed in TeraTTS showed «ttsd error [synthesis_failed]: Ошибка
синтеза TeraTTS: word count changed during preparation» in the queue card. The
in-process engines report their failures through the same error type as the
Python `ttsd` sidecar, and that type renders a transport label naming the
sidecar. The card therefore blamed a component the run never touched, in front
of the sentence that already said what happened.

## What Changes

- `queue-lifecycle` "Persisted failure reason": the failure reason is the
  message the engine reported. For an in-process engine (`teratts`,
  `silero-native`, `piper`) the `ttsd error [code]:` transport label is not
  attached, because those engines build a user-facing sentence of their own;
  the sidecar's payload is written for the wire and keeps its label. The
  stored text keeps following the existing rule — no parsing or translation.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `queue-lifecycle`: the persisted failure reason drops the sidecar transport
  label for an in-process engine and gains a scenario pinning both shapes.

## Impact

- Affected specs: `queue-lifecycle`.
- Affected code: `src-tauri/src/commands/synthesis.rs` (one helper used where a
  failed engine run becomes `SynthesisError::TtsFailed`), three unit tests.
- User-visible: a TeraTTS / Silero Native / Piper failure reads «Ошибка синтеза
  TeraTTS: …» without the misleading «ttsd error [synthesis_failed]:» prefix; a
  sidecar failure keeps its label and code.

## Non-goals

- Restructuring `TtsError`: the in-process engines keep returning a
  sidecar-shaped variant, because their codes (`piper_*`, `silero_native_*`,
  `bundle_not_installed`) drive install and retry paths that match on the code.
- Translating or shortening engine messages: the stored reason stays the
  engine's own text.
