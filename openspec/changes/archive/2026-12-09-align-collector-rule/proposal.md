# Align the collector scenario with stochastic engines

## Why

The G9 collector check compared the length of a buffered call with a separate
streaming call, which silently required deterministic audio length. GigaEdge's
`full_text` graph draws `noise_scale_w` duration noise, so the same text returns
a slightly different number of samples on every call; the check failed on a
correct engine in stage 3 of #415.

## What Changes

- The G9 collector rule still runs a streaming call and the collector, but the
  comparison is now a length band (within 25%) instead of exact equality; it
  also checks that the collector's own samples are non-empty, finite and inside
  `-1.0..=1.0`.
- The `tts-engine` collector scenario says "the samples of its own synthesis …
  within the length variation the engine's duration model allows" instead of
  "exactly the samples the sink would have received", which could not be
  observed for such an engine.
- Determinism stays out of the contract: no guarantee promises that two calls
  return the same audio.

The rationale is also recorded in the rule comment and in the archived
`gigaedge-shared-streaming` design.
