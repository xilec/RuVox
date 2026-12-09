# Design

## Why a band and not equality

A conformance rule can only assert what is observable through the public trait.
Equality with "the samples the sink would have received" would need the engine
to synthesize the same text twice with an identical result; that is a
determinism requirement no guarantee states, and GigaEdge's duration predictor
(`noise_scale_w` drawn inside `full_text.onnx`) intentionally does not satisfy
it.

The rule keeps the parts that catch real collector bugs: the sink path must
produce audio, the collector must return its own non-empty, finite, in-range
samples, and its length stays within 25% of the streaming call. A truncated or
duplicated buffer is far outside that band; per-call duration noise is a few
percent.

## Why not seed the model

Seeding or averaging the duration noise inside the engine would change the
audio the model is specified to produce and would make the engine's output
depend on an internal knob the bundle does not describe. Determinism is not a
contract property, so the rule adapts instead of the engine.
