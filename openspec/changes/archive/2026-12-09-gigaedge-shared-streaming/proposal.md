# Adopt the shared streaming contract in GigaEdge

## Why

Stage 3 of epic #415 makes the GigaEdge engine implement
`tts_engine::StreamingEngine` — the same first engine to adopt the contract
merged in stage 1 — and makes its synthesis genuinely incremental: the engine
currently decodes every sentence into one buffer before the caller sees any
audio, so a long entry starts playing only when the whole text is done. The
`tts-engine` conformance suite already exists; this change proves it against a
real bundle and removes one rule assumption that a stochastic duration
predictor cannot satisfy.

## What Changes

- `gigaedge::Engine` implements `StreamingEngine`: `engine_id`
  `gigaedge-tts`, the manifest sample rate, the manifest voices with language
  `ru`, `gigaedge::profile::PROFILE`, and the 500 ms paragraph pause declared in
  `gigaedge::profile::CHUNK`.
- `synthesize` validates the voice, then the text, then the cancellation token,
  and emits every decoded acoustic window through the sink as soon as the model
  returns it; inter-sentence silences are emitted as zero samples. Spans are
  ignored: the Russian-only frontend reads no markup and renders no language
  segments.
- `gigaedge/tests/conformance.rs` runs the twelve contract rules against a real
  bundle (`GIGAEDGE_BUNDLE`), skipping without it like the other engine suites.
- The G9 collector rule no longer compares two separate calls for sample-count
  equality: GigaEdge's `full_text` draws duration noise, so two calls return
  different lengths, and determinism is not part of the contract. The rule
  still checks that the collector produces valid audio from its own call and
  adds no failure mode.

The inherent `synthesize` API and the application adapter are unchanged, so the
app keeps using the buffered path until its own migration.
